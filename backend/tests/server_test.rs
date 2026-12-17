//! 无端口内存集成测试（使用 tower::ServiceExt::oneshot）

use axum::{
    body::Body,
    http::{header, Request, StatusCode},
};
use http_body_util::BodyExt;
use tempfile::tempdir;
use tower::ServiceExt;
use ymtv_server_lib::{config::AppConfig, create_app, db, seed, AppState};

async fn build_test_app() -> (axum::Router, tempfile::TempDir) {
    let dir = tempdir().expect("create temp dir");
    let db_path = dir.path().join("ymtv.sqlite");
    let uploads_dir = dir.path().join("userdata");
    std::fs::create_dir_all(&uploads_dir).expect("create uploads dir");

    let pools = db::connect(&db_path).await.expect("connect sqlite");
    seed::ensure_seed(&pools.write).await.expect("seed db");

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
    let (app, _dir) = build_test_app().await;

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
    let (app, _dir) = build_test_app().await;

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
    let (app, _dir) = build_test_app().await;

    let res = app
        .oneshot(Request::builder().uri("/").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = res.into_body().collect().await.unwrap().to_bytes();
    let text = String::from_utf8_lossy(&body);
    assert!(text.contains("YMTV API Ready"));
}
