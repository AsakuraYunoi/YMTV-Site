//! 无端口内存集成测试（使用 tower::ServiceExt::oneshot）

use axum::{
    body::Body,
    http::{header, Request, StatusCode},
};
use http_body_util::BodyExt;
use tempfile::tempdir;
use tower::ServiceExt;
use ymtv_server_lib::{config::AppConfig, create_app, db, seed, AppState};

fn build_test_app() -> (axum::Router, tempfile::TempDir) {
    let dir = tempdir().expect("create temp dir");
    let db_path = dir.path().join("ymtv.sqlite");
    let uploads_dir = dir.path().join("userdata");
    std::fs::create_dir_all(&uploads_dir).expect("create uploads dir");

    let pools = db::connect(&db_path).expect("connect sqlite");
    seed::ensure_seed(&pools.write).expect("seed db");

    let mut cfg = AppConfig::default();
    cfg.server.data_dir = dir.path().to_string_lossy().to_string();
    cfg.server.database_path = db_path.to_string_lossy().to_string();
    cfg.server.public_url = "https://ymtv.yunoi.online".to_string();
    cfg.cors.allowed_origins = vec!["http://localhost:8192".to_string()];

    let dist_path = dir.path().join("missing-dist");
    let state = AppState::new(pools.write, pools.read, dist_path.clone(), uploads_dir, cfg);
    (create_app(state, &dist_path), dir)
}

#[tokio::test]
async fn health_check_and_security_headers() {
    let (app, _dir) = build_test_app();

    let res = app
        .oneshot(
            Request::builder()
                .uri("/api/health")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(
        res.headers()
            .get(header::X_CONTENT_TYPE_OPTIONS)
            .and_then(|v| v.to_str().ok()),
        Some("nosniff")
    );
    assert_eq!(
        res.headers()
            .get(header::X_FRAME_OPTIONS)
            .and_then(|v| v.to_str().ok()),
        Some("DENY")
    );

    let body = res.into_body().collect().await.unwrap().to_bytes();
    let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json["ok"], true);
}

#[tokio::test]
async fn cors_whitelist_enforced() {
    let (app, _dir) = build_test_app();

    let allowed = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/health")
                .header(header::ORIGIN, "https://ymtv.yunoi.online")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(
        allowed
            .headers()
            .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
            .and_then(|v| v.to_str().ok()),
        Some("https://ymtv.yunoi.online")
    );

    let blocked = app
        .oneshot(
            Request::builder()
                .uri("/api/health")
                .header(header::ORIGIN, "https://evil.example.com")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert!(blocked
        .headers()
        .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
        .is_none());
}

#[tokio::test]
async fn standalone_fallback_when_dist_missing() {
    let (app, _dir) = build_test_app();

    let res = app
        .oneshot(Request::builder().uri("/").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = res.into_body().collect().await.unwrap().to_bytes();
    let text = String::from_utf8_lossy(&body);
    assert!(text.contains("YMTV API Ready"));
}

#[tokio::test]
async fn public_note_comments_hidden_for_unauthenticated_visitors() {
    let dir = tempdir().expect("create temp dir");
    let db_path = dir.path().join("ymtv.sqlite");
    let uploads_dir = dir.path().join("userdata");
    std::fs::create_dir_all(&uploads_dir).expect("create uploads dir");

    let pools = db::connect(&db_path).expect("connect sqlite");
    seed::ensure_seed(&pools.write).expect("seed db");

    {
        let conn = pools.write.lock();
        let now = "2026-12-22T00:00:00Z";
        conn.execute(
            "INSERT INTO members (id, student_id, name, nickname, cohort, direction, role, is_registered, approval_status, bio, equipment_model_ids, created_at)
             VALUES ('guest-1', 'guest_1', '测试游客', '游客昵称', 0, '', 'guest', 1, 'approved', '', '[]', ?)",
            rusqlite::params![now],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO notes (id, title, excerpt, content, board, category, media_type, media_url, media_urls, poster_url, author_id, published_at, last_reply_at, is_public)
             VALUES ('note-pub-1', '公开测试帖', '摘要', '正文内容', '成片展映', '摄影', 'text', '', '[]', '', 'm23', ?, ?, 1)",
            rusqlite::params![now, now],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO note_comments (id, note_id, author_id, content, created_at)
             VALUES ('comment-1', 'note-pub-1', 'm23', '仅注册后可见的评论内容', ?)",
            rusqlite::params![now],
        )
        .unwrap();
    }

    let (session_token, _csrf) = ymtv_server_lib::auth::create_session(&pools.write, "guest-1").unwrap();

    let mut cfg = AppConfig::default();
    cfg.server.data_dir = dir.path().to_string_lossy().to_string();
    cfg.server.database_path = db_path.to_string_lossy().to_string();
    cfg.server.public_url = "https://ymtv.yunoi.online".to_string();
    cfg.cors.allowed_origins = vec!["http://localhost:8192".to_string()];

    let dist_path = dir.path().join("missing-dist");
    let state = AppState::new(pools.write, pools.read, dist_path.clone(), uploads_dir, cfg);
    let app = create_app(state, &dist_path);

    // 1. 未登录访问公开帖：可见帖子与评论数，但不返回评论列表
    let anon_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/notes/note-pub-1")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(anon_res.status(), StatusCode::OK);
    let anon_body = anon_res.into_body().collect().await.unwrap().to_bytes();
    let anon_json: serde_json::Value = serde_json::from_slice(&anon_body).unwrap();
    assert_eq!(anon_json["commentCount"], 1);
    assert_eq!(anon_json["comments"].as_array().unwrap().len(), 0);

    // 2. 未登录尝试评论：返回 401
    let anon_comment_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/notes/note-pub-1/comments")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"content":"未登录评论"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(anon_comment_res.status(), StatusCode::UNAUTHORIZED);

    // 3. 已注册并登录（guest）访问公开帖：可见评论列表与内容
    let guest_res = app
        .oneshot(
            Request::builder()
                .uri("/api/notes/note-pub-1")
                .header(header::COOKIE, format!("ymtv_session={session_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(guest_res.status(), StatusCode::OK);
    let guest_body = guest_res.into_body().collect().await.unwrap().to_bytes();
    let guest_json: serde_json::Value = serde_json::from_slice(&guest_body).unwrap();
    assert_eq!(guest_json["commentCount"], 1);
    let comments = guest_json["comments"].as_array().unwrap();
    assert_eq!(comments.len(), 1);
    assert_eq!(comments[0]["content"], "仅注册后可见的评论内容");
}
