use std::collections::{HashMap, HashSet};

use axum::{
    extract::{FromRequest, Multipart, Path as AxumPath, Query, Request, State},
    http::{header, HeaderMap, HeaderValue},
    response::{IntoResponse, Redirect, Response},
    routing::{delete, get, patch, post, put},
    Json, Router,
};
use chrono::{NaiveDate, Utc};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    auth::{
        clear_cookie_headers, clear_login_failures, create_session, current_auth, delete_session,
        has_permission, hash_password, login_is_limited, random_hex, record_login_failure,
        require_auth, require_csrf, require_permission, session_cookie_headers, verify_password,
    },
    db::{
        cleanup_all_orphan_media, load_bootstrap, load_forum_taxonomy, load_note_detail,
        load_notes_page, load_notifications, load_public_member_profile,
        load_registration_settings, remove_media_if_unreferenced,
    },
    error::{ApiError, ApiResult},
    models::*,
    seed,
    state::AppState,
    storage::R2Storage,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/health", get(health))
        .route("/bootstrap", get(bootstrap))
        .route("/auth/register", post(register))
        .route("/auth/login", post(login))
        .route("/auth/yunopass/exchange", post(yunopass_exchange))
        .route("/auth/yunopass/sync-email", post(yunopass_sync_email))
        .route("/auth/logout", post(logout))
        .route("/profile", patch(update_profile))
        .route("/profile/password", post(change_password))
        .route("/profile/equipment", put(update_profile_equipment))
        .route("/profile/pinned-note", put(set_profile_pinned_note))
        .route("/members/{id}", get(get_member_profile))
        .route("/notes", get(list_notes).post(create_note))
        .route(
            "/notes/{id}",
            get(get_note).patch(update_note).delete(delete_note),
        )
        .route("/notes/{id}/like", post(toggle_like))
        .route("/notes/{id}/bookmark", post(toggle_bookmark))
        .route("/notes/{id}/subscribe", post(toggle_subscribe))
        .route("/notes/{id}/comments", post(add_comment))
        .route(
            "/notes/{id}/comments/{comment_id}",
            delete(delete_comment),
        )
        .route(
            "/notes/{id}/comments/{comment_id}/like",
            post(toggle_comment_like),
        )
        .route("/activities", post(create_activity))
        .route(
            "/activities/{id}",
            patch(update_activity).delete(delete_activity),
        )
        .route("/activities/{id}/signup", post(toggle_activity_signup))
        .route(
            "/activities/{id}/members/{member_id}/copy-status",
            patch(update_member_copy_status),
        )
        .route("/storage-cards", post(create_card))
        .route(
            "/storage-cards/{id}",
            patch(update_card).delete(delete_card),
        )
        .route("/gear-loans", post(create_gear_loan))
        .route("/gear-loans/{id}/return", post(return_gear_loan))
        .route("/admin/station-gear", post(create_station_gear))
        .route(
            "/admin/station-gear/{id}",
            patch(update_station_gear).delete(delete_station_gear),
        )
        .route("/carousel/order", put(reorder_carousel))
        .route("/carousel/{id}", patch(update_carousel))
        .route("/admin/members/assign-admin", post(assign_admin_by_student_id))
        .route("/admin/members/{id}/role", patch(update_member_role))
        .route("/admin/members/{id}/approval", patch(update_member_approval))
        .route(
            "/admin/members/{id}/reset-password",
            post(reset_member_password),
        )
        .route(
            "/admin/members/{id}",
            patch(update_member_profile_admin).delete(delete_member),
        )
        .route("/admin/yunopass/status", get(admin_yunopass_status))
        .route(
            "/admin/yunopass/users",
            get(admin_yunopass_list_users).post(admin_yunopass_create_user),
        )
        .route(
            "/admin/yunopass/users/{id}",
            get(admin_yunopass_get_user)
                .patch(admin_yunopass_update_user)
                .delete(admin_yunopass_delete_user),
        )
        .route(
            "/admin/roles/{role}/permissions",
            put(update_role_permissions),
        )
        .route("/admin/equipment-catalog", put(update_equipment_catalog))
        .route(
            "/admin/registration-settings",
            put(update_registration_settings),
        )
        .route("/admin/cleanup-uploads", post(cleanup_uploads))
        .route("/admin/forum-taxonomy", put(update_forum_taxonomy))
        .route("/notifications", get(list_notifications))
        .route("/notifications/unread-count", get(unread_notification_count))
        .route("/notifications/{id}/read", patch(mark_notification_read))
        .route("/notifications/read-all", post(mark_all_notifications))
        .route("/uploads", post(upload_file))
        .route("/uploads/presign", post(presign_upload))
        .route("/uploads/confirm", post(confirm_upload))
        .route("/media/{*key}", get(get_media))
        .route("/media-info", get(get_media_info))
        .route("/site-resource/{*key}", get(get_site_resource))
}

async fn health() -> Json<Value> {
    Json(json!({ "ok": true }))
}

fn yunopass_config_dto(state: &AppState) -> YunoPassConfigDto {
    let cfg = &state.config.yunopass;
    YunoPassConfigDto {
        base_url: cfg.base_url.trim_end_matches('/').to_string(),
        client_id: cfg.client_id.clone(),
        pool_id: cfg.pool_id.clone(),
        turnstile_site_key: cfg.turnstile_site_key.clone(),
    }
}

async fn bootstrap(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<BootstrapDto>> {
    let auth = current_auth(&state.read_pool, &headers).await?;
    Ok(Json(
        load_bootstrap(&state.read_pool, auth.as_ref(), yunopass_config_dto(&state)).await?,
    ))
}

#[derive(Debug, serde::Deserialize)]
struct YunoPassApiEnvelope<T> {
    code: i64,
    #[serde(default)]
    message: String,
    data: Option<T>,
}

#[derive(Debug, serde::Deserialize)]
struct YunoPassProfile {
    id: String,
    uid: i64,
    #[serde(default)]
    username: Option<String>,
    #[serde(default)]
    email: Option<String>,
    #[serde(default)]
    email_verified: bool,
    #[serde(default)]
    nickname: Option<String>,
    #[serde(default)]
    avatar_url: Option<String>,
    #[serde(default)]
    banner_url: Option<String>,
    #[serde(default)]
    user_pool_id: Option<String>,
}

fn shared_http_client() -> ApiResult<&'static reqwest::Client> {
    static CLIENT: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
    if let Some(client) = CLIENT.get() {
        return Ok(client);
    }
    let built = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .map_err(|e| ApiError::Internal(format!("初始化 HTTP 客户端失败：{e}")))?;
    Ok(CLIENT.get_or_init(|| built))
}

async fn fetch_yunopass_profile(state: &AppState, token: &str) -> ApiResult<YunoPassProfile> {
    let token = token.trim();
    if token.is_empty() {
        return Err(ApiError::UnauthorizedMessage("缺少 YunoPass 令牌。".into()));
    }
    let url = format!(
        "{}/api/user/profile",
        state.config.yunopass.base_url.trim_end_matches('/')
    );
    let client = shared_http_client()?;

    let resp = client
        .get(&url)
        .bearer_auth(token)
        .send()
        .await
        .map_err(|e| ApiError::BadRequest(format!("无法连接 YunoPass 校验身份：{e}")))?;

    if resp.status() == reqwest::StatusCode::UNAUTHORIZED {
        return Err(ApiError::UnauthorizedMessage("YunoPass 登录态已过期，请重新登录。".into()));
    }
    if !resp.status().is_success() {
        return Err(ApiError::BadRequest(format!(
            "YunoPass 身份校验失败（HTTP {}）。",
            resp.status().as_u16()
        )));
    }

    let envelope: YunoPassApiEnvelope<YunoPassProfile> = resp
        .json()
        .await
        .map_err(|e| ApiError::Internal(format!("解析 YunoPass 响应失败：{e}")))?;

    if envelope.code != 0 && envelope.code != 200 {
        return Err(ApiError::UnauthorizedMessage(if envelope.message.is_empty() {
            "YunoPass 令牌无效。".into()
        } else {
            envelope.message
        }));
    }

    let profile = envelope
        .data
        .ok_or_else(|| ApiError::UnauthorizedMessage("YunoPass 未返回用户信息。".into()))?;

    let expected_pool = state.config.yunopass.pool_id.trim();
    if !expected_pool.is_empty() {
        match profile.user_pool_id.as_deref().map(str::trim) {
            Some(actual_pool) if actual_pool.eq_ignore_ascii_case(expected_pool) => {}
            _ => return Err(ApiError::Forbidden),
        }
    }

    Ok(profile)
}

async fn yunopass_exchange(
    State(state): State<AppState>,
    Json(input): Json<YunoPassExchangeInput>,
) -> ApiResult<Response> {
    let profile = fetch_yunopass_profile(&state, &input.token).await?;
    let email_verified_int = i64::from(profile.email_verified);
    let clean_email = profile
        .email
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    // 1. 优先按 yunopass_id 查找已绑定账号；其次按纯数字学籍号（username）匹配旧账号
    let existing: Option<(String, String, Option<String>)> = sqlx::query_as(
        "SELECT id, approval_status, yunopass_id FROM members WHERE yunopass_id = ? LIMIT 1",
    )
    .bind(&profile.id)
    .fetch_optional(&state.pool)
    .await?;

    let existing = if existing.is_some() {
        existing
    } else if let Some(username) = profile.username.as_deref().map(str::trim) {
        if username.len() == 7 && username.chars().all(|c| c.is_ascii_digit()) {
            sqlx::query_as(
                "SELECT id, approval_status, yunopass_id FROM members WHERE student_id = ? LIMIT 1",
            )
            .bind(username)
            .fetch_optional(&state.pool)
            .await?
        } else {
            None
        }
    } else {
        None
    };

    if let Some((member_id, approval_status, existing_yunopass_id)) = existing {
        if let Some(bound_id) = existing_yunopass_id.as_deref() {
            if bound_id != profile.id {
                return Err(ApiError::Conflict("该学籍号已绑定其他 YunoPass 账号。".into()));
            }
        }
        if approval_status == "pending" {
            return Err(ApiError::Forbidden);
        }
        if approval_status == "rejected" {
            return Err(ApiError::UnauthorizedMessage(
                "该注册申请未通过审核，请联系管理员。".into(),
            ));
        }

        sqlx::query(
            "UPDATE members
             SET yunopass_id = ?,
                 yunopass_uid = ?,
                 email = COALESCE(?, email),
                 email_verified = ?,
                 avatar_url = COALESCE(?, avatar_url),
                 banner_url = COALESCE(?, banner_url)
             WHERE id = ?",
        )
        .bind(&profile.id)
        .bind(profile.uid)
        .bind(&clean_email)
        .bind(email_verified_int)
        .bind(&profile.avatar_url)
        .bind(&profile.banner_url)
        .bind(&member_id)
        .execute(&state.pool)
        .await?;

        let (session_token, _csrf) = create_session(&state.pool, &member_id).await?;
        let needs_email_bind = !profile.email_verified
            || clean_email
                .as_deref()
                .map(|e| e.to_ascii_lowercase().starts_with("null+") && e.to_ascii_lowercase().ends_with("@test.com"))
                .unwrap_or(true);
        return Ok(response_with_cookies(
            json!({
                "ok": true,
                "pendingApproval": false,
                "needsEmailBind": needs_email_bind
            }),
            session_cookie_headers(&session_token, state.secure_cookies),
        ));
    }

    // 2. 新用户首次通过 YunoPass 注册/登录：需要提供 7 位学籍号、姓名、届数、岗位
    let student_id = input
        .student_id
        .as_deref()
        .map(str::trim)
        .unwrap_or("");
    let name = input
        .name
        .as_deref()
        .or(profile.nickname.as_deref())
        .map(str::trim)
        .unwrap_or("");
    let cohort = input.cohort;
    let position = input.position.as_deref().map(str::trim).unwrap_or("");

    if student_id.len() != 7 || !student_id.chars().all(|ch| ch.is_ascii_digit()) {
        return Err(ApiError::BadRequest("请填写 7 位数字学籍号。".into()));
    }
    if name.is_empty() || name.chars().count() > 20 {
        return Err(ApiError::BadRequest("姓名长度应为 1 至 20 个字符。".into()));
    }
    let cohort = cohort.ok_or_else(|| ApiError::BadRequest("请选择届数。".into()))?;
    if !(2001..=2101).contains(&cohort) {
        return Err(ApiError::BadRequest("届数不在允许范围内。".into()));
    }
    if !valid_position(position) {
        return Err(ApiError::BadRequest("岗位不在允许范围内。".into()));
    }

    let reg_settings = load_registration_settings(&state.pool, true).await?;
    if reg_settings.mode == "invite" {
        let expected = reg_settings.invite_code.unwrap_or_default();
        let provided = input.invite_code.as_deref().unwrap_or("").trim();
        if expected.is_empty() || provided != expected {
            return Err(ApiError::BadRequest("入台邀请码不正确，请向台长或指导老师获取。".into()));
        }
    }
    let approval_status = if reg_settings.mode == "approval" {
        "pending"
    } else {
        "approved"
    };

    let sid_taken: Option<(String,)> =
        sqlx::query_as("SELECT id FROM members WHERE student_id = ?")
            .bind(student_id)
            .fetch_optional(&state.pool)
            .await?;
    if sid_taken.is_some() {
        return Err(ApiError::Conflict("该学籍号已注册，请直接登录。".into()));
    }

    let member_id = Uuid::new_v4().to_string();
    let created_at = now_iso();
    sqlx::query(
        "INSERT INTO members
         (id, student_id, name, password_hash, avatar_url, banner_url, cohort, direction, role, is_registered, approval_status, bio, equipment_model_ids, created_at, yunopass_id, yunopass_uid, email, email_verified)
         VALUES (?, ?, ?, NULL, ?, ?, ?, ?, 'member', 1, ?, ?, '[]', ?, ?, ?, ?, ?)",
    )
    .bind(&member_id)
    .bind(student_id)
    .bind(name)
    .bind(&profile.avatar_url)
    .bind(&profile.banner_url)
    .bind(cohort)
    .bind(position)
    .bind(approval_status)
    .bind("刚刚加入育明电视台，期待和大家一起记录校园。")
    .bind(&created_at)
    .bind(&profile.id)
    .bind(profile.uid)
    .bind(&clean_email)
    .bind(email_verified_int)
    .execute(&state.pool)
    .await
    .map_err(|error| {
        if error.to_string().contains("UNIQUE") {
            ApiError::Conflict("该学籍号或 YunoPass 账号已绑定。".into())
        } else {
            ApiError::from(error)
        }
    })?;

    if approval_status == "pending" {
        return Ok(Json(json!({
            "ok": true,
            "pendingApproval": true,
            "needsEmailBind": false
        }))
        .into_response());
    }

    let (session_token, _csrf) = create_session(&state.pool, &member_id).await?;
    Ok(response_with_cookies(
        json!({
            "ok": true,
            "pendingApproval": false,
            "needsEmailBind": !profile.email_verified
        }),
        session_cookie_headers(&session_token, state.secure_cookies),
    ))
}

async fn yunopass_sync_email(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<YunoPassSyncEmailInput>,
) -> ApiResult<Json<Value>> {
    let user = require_auth(&state.pool, &headers).await?;
    require_csrf(&headers, &user)?;
    let profile = fetch_yunopass_profile(&state, &input.token).await?;

    let bound: Option<(Option<String>,)> =
        sqlx::query_as("SELECT yunopass_id FROM members WHERE id = ?")
            .bind(&user.member_id)
            .fetch_optional(&state.pool)
            .await?;
    let Some((Some(bound_id),)) = bound else {
        return Err(ApiError::BadRequest("当前账号尚未绑定 YunoPass。".into()));
    };
    if bound_id != profile.id {
        return Err(ApiError::Forbidden);
    }

    let clean_email = profile
        .email
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let email_verified_int = i64::from(profile.email_verified);

    sqlx::query(
        "UPDATE members SET email = COALESCE(?, email), email_verified = ? WHERE id = ?",
    )
    .bind(&clean_email)
    .bind(email_verified_int)
    .bind(&user.member_id)
    .execute(&state.pool)
    .await?;

    Ok(Json(json!({
        "ok": true,
        "email": clean_email,
        "emailVerified": profile.email_verified
    })))
}

fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            b => {
                out.push('%');
                out.push_str(&format!("{b:02X}"));
            }
        }
    }
    out
}

fn require_yunopass_pool_admin(state: &AppState) -> ApiResult<(String, String, String)> {
    let base_url = state.config.yunopass.base_url.trim().trim_end_matches('/').to_string();
    let client_id = state.config.yunopass.client_id.trim().to_string();
    let client_secret = state.config.yunopass.client_secret.trim().to_string();
    if base_url.is_empty() || client_id.is_empty() || client_secret.is_empty() {
        return Err(ApiError::BadRequest(
            "尚未配置 YunoPass 管理密钥（yunopass.client_secret / YUNOPASS_CLIENT_SECRET），请在 ymtv 后端配置并确保 YunoPass 中该客户端已开启 allow_user_admin。".into(),
        ));
    }
    Ok((base_url, client_id, client_secret))
}

async fn yunopass_pool_admin_request(
    state: &AppState,
    method: reqwest::Method,
    path: &str,
    body: Option<Value>,
) -> ApiResult<Value> {
    let (base_url, client_id, client_secret) = require_yunopass_pool_admin(state)?;
    let url = format!("{base_url}{path}");
    let client = shared_http_client()?;
    let mut req = client
        .request(method, &url)
        .header("X-Client-Id", &client_id)
        .bearer_auth(&client_secret);
    if let Some(payload) = body {
        req = req.json(&payload);
    }

    let resp = req
        .send()
        .await
        .map_err(|e| ApiError::BadRequest(format!("无法连接 YunoPass 管理接口：{e}")))?;

    let status = resp.status();
    let envelope: Option<YunoPassApiEnvelope<Value>> = resp.json().await.ok();

    if !status.is_success() {
        let msg = envelope
            .as_ref()
            .map(|e| e.message.clone())
            .filter(|m| !m.is_empty())
            .unwrap_or_else(|| format!("YunoPass 管理接口请求失败（HTTP {}）。", status.as_u16()));
        return Err(match status {
            reqwest::StatusCode::UNAUTHORIZED => ApiError::UnauthorizedMessage(msg),
            reqwest::StatusCode::FORBIDDEN => ApiError::BadRequest(msg),
            reqwest::StatusCode::NOT_FOUND => ApiError::NotFound(msg),
            reqwest::StatusCode::CONFLICT => ApiError::Conflict(msg),
            _ => ApiError::BadRequest(msg),
        });
    }

    let envelope = envelope
        .ok_or_else(|| ApiError::Internal("解析 YunoPass 管理接口响应失败。".into()))?;
    if envelope.code != 0 && envelope.code != 200 {
        return Err(ApiError::BadRequest(if envelope.message.is_empty() {
            "YunoPass 管理接口返回错误。".into()
        } else {
            envelope.message
        }));
    }

    Ok(envelope.data.unwrap_or(Value::Null))
}

#[derive(Debug, serde::Deserialize)]
struct AdminYunoPassUsersQuery {
    search: Option<String>,
    page: Option<i64>,
    limit: Option<i64>,
}

async fn admin_yunopass_status(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    let _user = require_permission(&state.pool, &headers, "member.manage").await?;
    let configured = !state.config.yunopass.client_secret.trim().is_empty();
    if !configured {
        return Ok(Json(json!({
            "configured": false,
            "connected": false,
            "baseUrl": state.config.yunopass.base_url,
            "clientId": state.config.yunopass.client_id,
            "poolId": state.config.yunopass.pool_id,
            "error": "未配置 yunopass.client_secret / YUNOPASS_CLIENT_SECRET"
        })));
    }

    match yunopass_pool_admin_request(&state, reqwest::Method::GET, "/api/pool-admin/status", None).await {
        Ok(data) => Ok(Json(json!({
            "configured": true,
            "connected": true,
            "baseUrl": state.config.yunopass.base_url,
            "clientId": state.config.yunopass.client_id,
            "poolId": data.get("pool_id").and_then(|v| v.as_str()).unwrap_or(&state.config.yunopass.pool_id),
            "userCount": data.get("user_count").and_then(|v| v.as_i64()).unwrap_or(0)
        }))),
        Err(err) => Ok(Json(json!({
            "configured": true,
            "connected": false,
            "baseUrl": state.config.yunopass.base_url,
            "clientId": state.config.yunopass.client_id,
            "poolId": state.config.yunopass.pool_id,
            "error": err.to_string()
        }))),
    }
}

async fn admin_yunopass_list_users(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<AdminYunoPassUsersQuery>,
) -> ApiResult<Json<Value>> {
    let _user = require_permission(&state.pool, &headers, "member.manage").await?;
    let mut params: Vec<String> = Vec::new();
    let page = query.page.unwrap_or(1).max(1);
    let limit = query.limit.unwrap_or(100).clamp(1, 200);
    params.push(format!("page={page}"));
    params.push(format!("limit={limit}"));
    if let Some(search) = query.search.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        params.push(format!("search={}", percent_encode(search)));
    }
    let path = format!("/api/pool-admin/users?{}", params.join("&"));
    let data = yunopass_pool_admin_request(&state, reqwest::Method::GET, &path, None).await?;
    Ok(Json(data))
}

async fn admin_yunopass_get_user(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(yunopass_id): AxumPath<String>,
) -> ApiResult<Json<Value>> {
    let _user = require_permission(&state.pool, &headers, "member.manage").await?;
    let path = format!("/api/pool-admin/users/{}", percent_encode(yunopass_id.trim()));
    let data = yunopass_pool_admin_request(&state, reqwest::Method::GET, &path, None).await?;
    Ok(Json(data))
}

async fn admin_yunopass_create_user(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<AdminYunoPassCreateUserInput>,
) -> ApiResult<Json<Value>> {
    let user = require_permission(&state.pool, &headers, "member.manage").await?;
    require_csrf(&headers, &user)?;

    let mut payload = json!({
        "email": input.email.trim(),
        "nickname": input.nickname.trim(),
    });
    if let Some(obj) = payload.as_object_mut() {
        if let Some(u) = input.username.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            obj.insert("username".into(), json!(u));
        }
        if let Some(p) = input.password.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            obj.insert("password".into(), json!(p));
        }
        if let Some(v) = input.email_verified {
            obj.insert("email_verified".into(), json!(v));
        }
        if let Some(a) = input.avatar_url.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            obj.insert("avatar_url".into(), json!(a));
        }
    }

    let created = yunopass_pool_admin_request(
        &state,
        reqwest::Method::POST,
        "/api/pool-admin/users",
        Some(payload),
    )
    .await?;

    if let Some(member_id) = input.bind_member_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let yp_id = created.get("id").and_then(|v| v.as_str());
        let yp_uid = created.get("uid").and_then(|v| v.as_i64());
        let yp_email = created.get("email").and_then(|v| v.as_str());
        let yp_verified = created.get("email_verified").and_then(|v| v.as_bool()).unwrap_or(false);
        if let Some(yp_id) = yp_id {
            sqlx::query(
                "UPDATE members
                 SET yunopass_id = ?, yunopass_uid = ?, email = COALESCE(?, email), email_verified = ?
                 WHERE id = ?",
            )
            .bind(yp_id)
            .bind(yp_uid)
            .bind(yp_email)
            .bind(i64::from(yp_verified))
            .bind(member_id)
            .execute(&state.pool)
            .await?;
        }
    }

    Ok(Json(created))
}

async fn admin_yunopass_update_user(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(yunopass_id): AxumPath<String>,
    Json(input): Json<AdminYunoPassUserPatch>,
) -> ApiResult<Json<Value>> {
    let user = require_permission(&state.pool, &headers, "member.manage").await?;
    require_csrf(&headers, &user)?;

    let mut payload = serde_json::Map::new();
    if let Some(e) = input.email.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        payload.insert("email".into(), json!(e));
    }
    if let Some(u) = input.username.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        payload.insert("username".into(), json!(u));
    }
    if let Some(n) = input.nickname.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        payload.insert("nickname".into(), json!(n));
    }
    if let Some(p) = input.password.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        payload.insert("password".into(), json!(p));
    }
    if let Some(v) = input.email_verified {
        payload.insert("email_verified".into(), json!(v));
    }
    if let Some(a) = input.avatar_url.as_deref().map(str::trim) {
        payload.insert("avatar_url".into(), json!(a));
    }

    let path = format!("/api/pool-admin/users/{}", percent_encode(yunopass_id.trim()));
    let updated = yunopass_pool_admin_request(
        &state,
        reqwest::Method::PUT,
        &path,
        Some(Value::Object(payload)),
    )
    .await?;

    // 同步 YunoPass 的邮箱 / 验证状态 / 头像到本地绑定的成员记录
    let yp_email = updated.get("email").and_then(|v| v.as_str()).map(str::trim).filter(|s| !s.is_empty());
    let yp_verified = updated.get("email_verified").and_then(|v| v.as_bool()).unwrap_or(false);
    let yp_uid = updated.get("uid").and_then(|v| v.as_i64());
    sqlx::query(
        "UPDATE members
         SET yunopass_uid = COALESCE(?, yunopass_uid),
             email = COALESCE(?, email),
             email_verified = ?
         WHERE yunopass_id = ?",
    )
    .bind(yp_uid)
    .bind(yp_email)
    .bind(i64::from(yp_verified))
    .bind(yunopass_id.trim())
    .execute(&state.pool)
    .await?;

    Ok(Json(updated))
}

async fn admin_yunopass_delete_user(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(yunopass_id): AxumPath<String>,
) -> ApiResult<Json<Value>> {
    let user = require_permission(&state.pool, &headers, "member.manage").await?;
    require_csrf(&headers, &user)?;

    let path = format!("/api/pool-admin/users/{}", percent_encode(yunopass_id.trim()));
    yunopass_pool_admin_request(&state, reqwest::Method::DELETE, &path, None).await?;

    // 仅解绑本地成员，保留 YMTV 作品、活动等历史记录
    sqlx::query(
        "UPDATE members
         SET yunopass_id = NULL, yunopass_uid = NULL, email_verified = 0
         WHERE yunopass_id = ?",
    )
    .bind(yunopass_id.trim())
    .execute(&state.pool)
    .await?;

    Ok(Json(json!({ "ok": true })))
}

async fn update_member_profile_admin(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(member_id): AxumPath<String>,
    Json(input): Json<AdminMemberPatch>,
) -> ApiResult<Json<Value>> {
    let user = require_permission(&state.pool, &headers, "member.manage").await?;
    require_csrf(&headers, &user)?;

    let exists: Option<(String,)> = sqlx::query_as("SELECT id FROM members WHERE id = ?")
        .bind(&member_id)
        .fetch_optional(&state.pool)
        .await?;
    if exists.is_none() {
        return Err(ApiError::NotFound("成员不存在。".into()));
    }

    if let Some(name) = input.name.as_deref().map(str::trim) {
        if name.is_empty() || name.chars().count() > 20 {
            return Err(ApiError::BadRequest("姓名长度应为 1 至 20 个字符。".into()));
        }
    }
    if let Some(sid) = input.student_id.as_deref().map(str::trim) {
        if sid.len() != 7 || !sid.chars().all(|c| c.is_ascii_digit()) {
            return Err(ApiError::BadRequest("学籍号必须为 7 位数字。".into()));
        }
        let taken: Option<(String,)> =
            sqlx::query_as("SELECT id FROM members WHERE student_id = ? AND id != ?")
                .bind(sid)
                .bind(&member_id)
                .fetch_optional(&state.pool)
                .await?;
        if taken.is_some() {
            return Err(ApiError::Conflict("该学籍号已被其他成员使用。".into()));
        }
    }
    if let Some(cohort) = input.cohort {
        if !(2001..=2101).contains(&cohort) {
            return Err(ApiError::BadRequest("届数不在允许范围内。".into()));
        }
    }
    if let Some(direction) = input.direction.as_deref().map(str::trim) {
        if !direction.is_empty() && !valid_position(direction) {
            return Err(ApiError::BadRequest("岗位不在允许范围内。".into()));
        }
    }
    if let Some(bio) = input.bio.as_deref() {
        if bio.chars().count() > 200 {
            return Err(ApiError::BadRequest("个人简介不能超过 200 字。".into()));
        }
    }

    sqlx::query(
        "UPDATE members
         SET name = COALESCE(?, name),
             student_id = COALESCE(?, student_id),
             cohort = COALESCE(?, cohort),
             direction = COALESCE(?, direction),
             bio = COALESCE(?, bio)
         WHERE id = ?",
    )
    .bind(input.name.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .bind(input.student_id.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .bind(input.cohort)
    .bind(input.direction.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .bind(input.bio.as_deref().map(str::trim))
    .bind(&member_id)
    .execute(&state.pool)
    .await?;

    Ok(Json(json!({ "ok": true })))
}

fn response_with_cookies(payload: Value, cookie_headers: HeaderMap) -> Response {
    let mut response = Json(payload).into_response();
    for (name, value) in cookie_headers.iter() {
        response.headers_mut().append(name, value.clone());
    }
    response
}

fn now_iso() -> String {
    Utc::now().to_rfc3339()
}

fn new_id(prefix: &str) -> String {
    format!("{prefix}-{}", Uuid::new_v4())
}

fn valid_position(position: &str) -> bool {
    matches!(
        position,
        "摄影摄像" | "剪辑师" | "文案写手" | "航拍飞手" | "平面设计"
    )
}

async fn is_valid_board(pool: &sqlx::SqlitePool, board: &str) -> Result<bool, ApiError> {
    let (boards, _) = load_forum_taxonomy(pool).await?;
    Ok(boards.iter().any(|item| item.name == board))
}

fn valid_copy_status(status: &str) -> bool {
    matches!(status, "pending" | "copying" | "done")
}

fn valid_crew_role(role: &str) -> bool {
    matches!(role, "photography" | "videography" | "drone")
}

fn valid_date(date: &str) -> bool {
    NaiveDate::parse_from_str(date, "%Y-%m-%d").is_ok()
}

fn valid_external_url(url: &str) -> bool {
    let trimmed = url.trim();
    trimmed.is_empty()
        || trimmed.starts_with("https://")
        || trimmed.starts_with("http://")
}

fn excerpt(content: &str) -> String {
    let trimmed = content.trim();
    let text: String = trimmed.chars().take(86).collect();
    if trimmed.chars().count() > 86 {
        format!("{text}…")
    } else {
        text
    }
}

/// 标题选填：未填写时取正文首行（最多 30 字），正文也为空时按媒体类型生成默认标题。
fn derive_note_title(title: &str, content: &str, media_type: &str, image_count: usize) -> String {
    let title = title.trim();
    if !title.is_empty() {
        return title.to_string();
    }
    let first_line = content
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("");
    if !first_line.is_empty() {
        let short: String = first_line.chars().take(30).collect();
        return if first_line.chars().count() > 30 {
            format!("{short}…")
        } else {
            short
        };
    }
    match media_type {
        "image" if image_count > 1 => format!("分享了 {image_count} 张照片"),
        "image" => "分享了一张照片".to_string(),
        "live" => "分享了一张实况照片".to_string(),
        "video" => "分享了一段视频".to_string(),
        _ => "无标题主题".to_string(),
    }
}

async fn parse_register_request(
    state: &AppState,
    req: Request,
) -> ApiResult<(RegisterInput, Option<(String, String, Vec<u8>)>)> {
    let content_type = req
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();

    if !content_type.starts_with("multipart/form-data") {
        let Json(input) = Json::<RegisterInput>::from_request(req, state)
            .await
            .map_err(|e| ApiError::BadRequest(format!("注册请求格式不正确：{e}")))?;
        return Ok((input, None));
    }

    let mut multipart = Multipart::from_request(req, state)
        .await
        .map_err(|e| ApiError::BadRequest(format!("解析注册表单失败：{e}")))?;

    let mut name = String::new();
    let mut student_id = String::new();
    let mut password = String::new();
    let mut cohort: Option<i64> = None;
    let mut position = String::new();
    let mut invite_code: Option<String> = None;
    let mut avatar: Option<(String, String, Vec<u8>)> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| ApiError::BadRequest(e.to_string()))?
    {
        match field.name() {
            Some("name") => {
                name = field
                    .text()
                    .await
                    .map_err(|e| ApiError::BadRequest(e.to_string()))?;
            }
            Some("studentId") | Some("student_id") => {
                student_id = field
                    .text()
                    .await
                    .map_err(|e| ApiError::BadRequest(e.to_string()))?;
            }
            Some("password") => {
                password = field
                    .text()
                    .await
                    .map_err(|e| ApiError::BadRequest(e.to_string()))?;
            }
            Some("cohort") => {
                let raw = field
                    .text()
                    .await
                    .map_err(|e| ApiError::BadRequest(e.to_string()))?;
                cohort = raw.trim().parse::<i64>().ok();
            }
            Some("position") => {
                position = field
                    .text()
                    .await
                    .map_err(|e| ApiError::BadRequest(e.to_string()))?;
            }
            Some("inviteCode") | Some("invite_code") => {
                let raw = field
                    .text()
                    .await
                    .map_err(|e| ApiError::BadRequest(e.to_string()))?;
                let trimmed = raw.trim();
                if !trimmed.is_empty() {
                    invite_code = Some(trimmed.to_string());
                }
            }
            Some("avatar") => {
                let original_name = field.file_name().unwrap_or("avatar.webp").to_string();
                let mime = field
                    .content_type()
                    .unwrap_or("")
                    .split(';')
                    .next()
                    .unwrap_or("")
                    .trim()
                    .to_ascii_lowercase();
                if !matches!(mime.as_str(), "image/webp" | "image/jpeg" | "image/png") {
                    return Err(ApiError::BadRequest(
                        "注册头像仅支持 WebP、JPG 或 PNG 图片。".into(),
                    ));
                }
                let bytes = field
                    .bytes()
                    .await
                    .map_err(|e| ApiError::BadRequest(e.to_string()))?;
                if bytes.is_empty() {
                    continue;
                }
                const MAX_REGISTER_AVATAR_BYTES: usize = 2 * 1024 * 1024;
                if bytes.len() > MAX_REGISTER_AVATAR_BYTES {
                    return Err(ApiError::BadRequest("注册头像不能超过 2 MB。".into()));
                }
                if !validate_media_magic(&mime, &bytes) {
                    return Err(ApiError::BadRequest(
                        "头像文件内容与格式不匹配，请重新选择图片。".into(),
                    ));
                }
                avatar = Some((original_name, mime, bytes.to_vec()));
            }
            _ => {}
        }
    }

    let cohort = cohort.ok_or_else(|| ApiError::BadRequest("请选择届数。".into()))?;
    Ok((
        RegisterInput {
            name,
            student_id,
            password,
            cohort,
            position,
            invite_code,
        },
        avatar,
    ))
}

async fn register(
    State(state): State<AppState>,
    req: Request,
) -> ApiResult<Response> {
    let (input, avatar_upload) = parse_register_request(&state, req).await?;
    let student_id = input.student_id.trim();
    let name = input.name.trim();
    if student_id.len() != 7 || !student_id.chars().all(|ch| ch.is_ascii_digit()) {
        return Err(ApiError::BadRequest("请填写 7 位数字学籍号。".into()));
    }
    if name.is_empty() || name.chars().count() > 20 {
        return Err(ApiError::BadRequest("姓名长度应为 1 至 20 个字符。".into()));
    }
    if input.password.len() < 8 {
        return Err(ApiError::BadRequest("密码至少需要 8 位。".into()));
    }
    if !valid_position(&input.position) {
        return Err(ApiError::BadRequest("岗位不在允许范围内。".into()));
    }
    if !(2001..=2101).contains(&input.cohort) {
        return Err(ApiError::BadRequest("届数不在允许范围内。".into()));
    }

    let reg_settings = load_registration_settings(&state.pool, true).await?;
    if reg_settings.mode == "invite" {
        let expected = reg_settings.invite_code.unwrap_or_default();
        let provided = input.invite_code.as_deref().unwrap_or("").trim();
        if expected.is_empty() || provided != expected {
            return Err(ApiError::BadRequest("入台邀请码不正确，请向台长或指导老师获取。".into()));
        }
    }
    let approval_status = if reg_settings.mode == "approval" {
        "pending"
    } else {
        "approved"
    };

    let existing: Option<(String,)> =
        sqlx::query_as("SELECT id FROM members WHERE student_id = ?")
            .bind(student_id)
            .fetch_optional(&state.pool)
            .await?;
    if existing.is_some() {
        return Err(ApiError::Conflict("该学籍号已注册，请直接登录。".into()));
    }
    let password_hash = hash_password(&input.password)?;
    let member_id = Uuid::new_v4().to_string();

    struct StoredAvatar {
        original_name: String,
        mime: String,
        size: usize,
        url: String,
        r2_key: Option<String>,
        local_path: Option<std::path::PathBuf>,
    }

    // 在持有数据库写事务之前完成头像落盘或 R2 上传，确保审批前即可绑定头像且不产生权限冲突
    let mut stored_avatar: Option<StoredAvatar> = None;
    if let Some((original_name, mime, bytes)) = avatar_upload {
        let ext = extension_for_mime(&mime).unwrap_or("webp");
        let size = bytes.len();
        if state.r2.is_configured() {
            let key = R2Storage::build_object_key("avatars", &member_id, ext);
            state.r2.put_bytes(&key, &mime, bytes).await?;
            let url = state.r2.canonical_media_url(&key);
            stored_avatar = Some(StoredAvatar {
                original_name,
                mime,
                size,
                url,
                r2_key: Some(key),
                local_path: None,
            });
        } else {
            let member_dir = state.uploads_dir.join(&member_id);
            tokio::fs::create_dir_all(&member_dir).await?;
            let filename = format!("{}.{}", Uuid::new_v4(), ext);
            let path = member_dir.join(&filename);
            tokio::fs::write(&path, &bytes).await?;
            let url = format!("/media/{}/{}", member_id, filename);
            stored_avatar = Some(StoredAvatar {
                original_name,
                mime,
                size,
                url,
                r2_key: None,
                local_path: Some(path),
            });
        }
    }

    let avatar_url = stored_avatar.as_ref().map(|a| a.url.as_str());
    let created_at = now_iso();
    let insert_result = sqlx::query(
        "INSERT INTO members
         (id, student_id, name, password_hash, avatar_url, cohort, direction, role, is_registered, approval_status, bio, equipment_model_ids, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, 'member', 1, ?, ?, '[]', ?)",
    )
    .bind(&member_id)
    .bind(student_id)
    .bind(name)
    .bind(password_hash)
    .bind(avatar_url)
    .bind(input.cohort)
    .bind(&input.position)
    .bind(approval_status)
    .bind("刚刚加入育明电视台，期待和大家一起记录校园。")
    .bind(&created_at)
    .execute(&state.pool)
    .await;

    if let Err(error) = insert_result {
        if let Some(avatar) = stored_avatar {
            if let Some(key) = avatar.r2_key {
                let _ = state.r2.delete_object(&key).await;
            }
            if let Some(path) = avatar.local_path {
                let _ = tokio::fs::remove_file(path).await;
            }
        }
        return Err(if error.to_string().contains("UNIQUE") {
            ApiError::Conflict("该学籍号已注册，请直接登录。".into())
        } else {
            ApiError::from(error)
        });
    }

    if let Some(avatar) = stored_avatar {
        let _ = sqlx::query(
            "INSERT INTO uploads (id, member_id, filename, mime, size, media_url, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(Uuid::new_v4().to_string())
        .bind(&member_id)
        .bind(avatar.original_name)
        .bind(avatar.mime)
        .bind(avatar.size as i64)
        .bind(avatar.url)
        .bind(&created_at)
        .execute(&state.pool)
        .await;
    }

    if approval_status == "pending" {
        return Ok(Json(json!({
            "ok": true,
            "pendingApproval": true
        }))
        .into_response());
    }

    let (token, _csrf) = create_session(&state.pool, &member_id).await?;
    Ok(response_with_cookies(
        json!({ "ok": true, "pendingApproval": false }),
        session_cookie_headers(&token, state.secure_cookies),
    ))
}

async fn login(
    State(state): State<AppState>,
    Json(input): Json<LoginInput>,
) -> ApiResult<Response> {
    let student_id = input.student_id.trim().to_string();
    if student_id.len() != 7 || !student_id.chars().all(|ch| ch.is_ascii_digit()) {
        return Err(ApiError::BadRequest("请输入 7 位数字学籍号。".into()));
    }
    if login_is_limited(&state, &student_id) {
        return Err(ApiError::TooManyRequests(
            "登录尝试次数过多，请 10 分钟后再试。".into(),
        ));
    }
    let row: Option<(String, String, String, String)> = sqlx::query_as(
        "SELECT id, name, password_hash, approval_status FROM members WHERE student_id = ? AND password_hash IS NOT NULL",
    )
    .bind(&student_id)
    .fetch_optional(&state.pool)
    .await?;
    let Some((member_id, _name, password_hash, approval_status)) = row else {
        record_login_failure(&state, &student_id);
        return Err(ApiError::UnauthorizedMessage(
            "学籍号或密码不正确。".into(),
        ));
    };
    if !verify_password(&input.password, &password_hash) {
        record_login_failure(&state, &student_id);
        return Err(ApiError::UnauthorizedMessage(
            "学籍号或密码不正确。".into(),
        ));
    }
    if approval_status == "pending" {
        return Err(ApiError::Forbidden);
    }
    if approval_status == "rejected" {
        return Err(ApiError::UnauthorizedMessage(
            "该注册申请未通过审核，请联系管理员。".into(),
        ));
    }
    clear_login_failures(&state, &student_id);
    let (token, _csrf) = create_session(&state.pool, &member_id).await?;
    Ok(response_with_cookies(
        json!({ "ok": true }),
        session_cookie_headers(&token, state.secure_cookies),
    ))
}

async fn logout(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Response> {
    let user = require_auth(&state.pool, &headers).await?;
    require_csrf(&headers, &user)?;
    delete_session(&state.pool, &headers).await?;
    Ok(response_with_cookies(
        json!({ "ok": true }),
        clear_cookie_headers(),
    ))
}

async fn update_profile(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<ProfilePatch>,
) -> ApiResult<Json<Value>> {
    let user = require_auth(&state.pool, &headers).await?;
    require_csrf(&headers, &user)?;
    if let Some(cohort) = input.cohort {
        if !(2001..=2101).contains(&cohort) {
            return Err(ApiError::BadRequest("届数不在允许范围内。".into()));
        }
    }
    if let Some(bio) = &input.bio {
        if bio.chars().count() > 200 {
            return Err(ApiError::BadRequest("个人简介不能超过 200 字。".into()));
        }
    }
    if let Some(avatar) = &input.avatar {
        let trimmed = avatar.trim();
        if !trimmed.is_empty() && (trimmed.len() > 800 || !is_allowed_media_url(&state, trimmed)) {
            return Err(ApiError::BadRequest("头像地址无效。".into()));
        }
    }
    if let Some(banner) = &input.banner {
        let trimmed = banner.trim();
        if !trimmed.is_empty() && (trimmed.len() > 800 || !is_allowed_media_url(&state, trimmed)) {
            return Err(ApiError::BadRequest("头图地址无效。".into()));
        }
    }
    let old_media: Option<(Option<String>, Option<String>)> =
        sqlx::query_as("SELECT avatar_url, banner_url FROM members WHERE id = ?")
            .bind(&user.member_id)
            .fetch_optional(&state.pool)
            .await?;
    let previous_avatar = old_media.as_ref().and_then(|(url, _)| url.clone());
    let previous_banner = old_media.as_ref().and_then(|(_, url)| url.clone());
    let replacing_avatar = input.avatar.is_some();
    let replacing_banner = input.banner.is_some();
    let next_banner_flag = i64::from(replacing_banner);
    let next_banner_value: Option<String> = input
        .banner
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned);

    sqlx::query(
        "UPDATE members
         SET avatar_url = COALESCE(?, avatar_url),
             banner_url = CASE WHEN ? = 1 THEN ? ELSE banner_url END,
             cohort = COALESCE(?, cohort),
             bio = COALESCE(?, bio)
         WHERE id = ?",
    )
    .bind(&input.avatar)
    .bind(next_banner_flag)
    .bind(&next_banner_value)
    .bind(input.cohort)
    .bind(&input.bio)
    .bind(&user.member_id)
    .execute(&state.pool)
    .await?;

    if replacing_avatar {
        if let Some(old_url) = previous_avatar {
            if Some(&old_url) != input.avatar.as_ref() {
                let _ = remove_media_if_unreferenced(&state.pool, &state.uploads_dir, &old_url).await;
            }
        }
    }
    if replacing_banner {
        if let Some(old_url) = previous_banner {
            if Some(&old_url) != next_banner_value.as_ref() {
                let _ = remove_media_if_unreferenced(&state.pool, &state.uploads_dir, &old_url).await;
            }
        }
    }
    Ok(Json(json!({ "ok": true })))
}

async fn change_password(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<ChangePasswordInput>,
) -> ApiResult<Json<Value>> {
    let user = require_auth(&state.pool, &headers).await?;
    require_csrf(&headers, &user)?;
    if input.new_password.len() < 6 {
        return Err(ApiError::BadRequest("新密码至少需要 6 位。".into()));
    }
    let row: Option<(Option<String>,)> =
        sqlx::query_as("SELECT password_hash FROM members WHERE id = ?")
            .bind(&user.member_id)
            .fetch_optional(&state.pool)
            .await?;
    let Some((Some(current_hash),)) = row else {
        return Err(ApiError::BadRequest("当前账号不支持修改密码。".into()));
    };
    if !verify_password(&input.current_password, &current_hash) {
        return Err(ApiError::BadRequest("原密码不正确。".into()));
    }
    let next_hash = hash_password(&input.new_password)?;
    sqlx::query("UPDATE members SET password_hash = ? WHERE id = ?")
        .bind(next_hash)
        .bind(&user.member_id)
        .execute(&state.pool)
        .await?;
    Ok(Json(json!({ "ok": true })))
}

async fn update_profile_equipment(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<ProfileEquipmentInput>,
) -> ApiResult<Json<Value>> {
    let user = require_permission(&state.pool, &headers, "equipment.manage_own").await?;
    require_csrf(&headers, &user)?;
    let unique: Vec<String> = input
        .model_ids
        .into_iter()
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    sqlx::query("UPDATE members SET equipment_model_ids = ? WHERE id = ?")
        .bind(serde_json::to_string(&unique).unwrap_or_else(|_| "[]".into()))
        .bind(&user.member_id)
        .execute(&state.pool)
        .await?;
    Ok(Json(json!({ "ok": true })))
}

async fn get_member_profile(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(member_id): AxumPath<String>,
) -> ApiResult<Json<PublicMemberProfileDto>> {
    let auth = current_auth(&state.read_pool, &headers).await?;
    let profile = load_public_member_profile(&state.read_pool, auth.as_ref(), &member_id)
        .await?
        .ok_or_else(|| ApiError::NotFound("成员不存在。".into()))?;
    Ok(Json(profile))
}

async fn list_notes(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<NotesQuery>,
) -> ApiResult<Json<PaginatedNotesDto>> {
    let auth = require_auth(&state.read_pool, &headers).await?;
    Ok(Json(
        load_notes_page(&state.read_pool, Some(&auth), &query).await?,
    ))
}

async fn get_note(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(note_id): AxumPath<String>,
) -> ApiResult<Json<NoteDetailDto>> {
    let auth = require_auth(&state.read_pool, &headers).await?;
    let mut note = load_note_detail(&state.read_pool, Some(&auth), &note_id, false)
        .await?
        .ok_or_else(|| ApiError::NotFound("笔记不存在。".into()))?;
    let pending_delta = state.record_note_view(&note_id);
    note.view_count += pending_delta;
    Ok(Json(note))
}

async fn create_note(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<NoteInput>,
) -> ApiResult<Json<Value>> {
    let user = require_permission(&state.pool, &headers, "note.create").await?;
    require_csrf(&headers, &user)?;
    let title = input.title.trim();
    let content = input.content.trim();
    let board = input.board.as_deref().unwrap_or("成片展映").trim();
    if title.chars().count() > 60 {
        return Err(ApiError::BadRequest("标题请控制在 60 个字符以内。".into()));
    }
    if content.chars().count() > 5000 {
        return Err(ApiError::BadRequest("正文请控制在 5000 字以内。".into()));
    }
    if input.media_type == "text" && title.is_empty() && content.is_empty() {
        return Err(ApiError::BadRequest("纯文字主题请至少填写标题或正文。".into()));
    }
    let title_owned = derive_note_title(
        title,
        content,
        &input.media_type,
        input.media_urls.as_ref().map(|v| v.len()).unwrap_or(0),
    );
    let title = title_owned.as_str();
    if !is_valid_board(&state.pool, board).await? {
        return Err(ApiError::BadRequest("所选板块不正确。".into()));
    }
    if board == "公告与版规" && !has_permission(&state.pool, &user, "note.manage_all").await? {
        return Err(ApiError::Forbidden);
    }
    if input.category.trim().is_empty() {
        return Err(ApiError::BadRequest("请选择笔记分类。".into()));
    }
    if !matches!(input.media_type.as_str(), "text" | "image" | "video" | "live") {
        return Err(ApiError::BadRequest("作品类型不正确。".into()));
    }
    let (media_src, poster, media_urls_json) = if input.media_type == "text" {
        (String::new(), String::new(), "[]".to_string())
    } else if input.media_type == "image" {
        let mut urls: Vec<String> = input
            .media_urls
            .unwrap_or_default()
            .into_iter()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        if urls.is_empty() && !input.media_src.trim().is_empty() {
            urls.push(input.media_src.trim().to_string());
        }
        if urls.is_empty() {
            return Err(ApiError::BadRequest("请先上传作品图片。".into()));
        }
        if urls.len() > 9 {
            return Err(ApiError::BadRequest("单篇作品最多上传 9 张图片。".into()));
        }
        let first = urls[0].clone();
        let poster_val = if input.poster.trim().is_empty() {
            first.clone()
        } else {
            input.poster.trim().to_string()
        };
        let serialized = serde_json::to_string(&urls).unwrap_or_else(|_| "[]".to_string());
        (first, poster_val, serialized)
    } else {
        if input.media_src.trim().is_empty() || input.poster.trim().is_empty() {
            return Err(ApiError::BadRequest(if input.media_type == "live" {
                "实况照片需要同时提供封面照片与动态短视频。".into()
            } else {
                "请先上传作品文件。".into()
            }));
        }
        (
            input.media_src.trim().to_string(),
            input.poster.trim().to_string(),
            "[]".to_string(),
        )
    };
    let external_video_url = input
        .external_video_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from);
    if let Some(url) = &external_video_url {
        if !valid_external_url(url) || url.len() > 500 {
            return Err(ApiError::BadRequest(
                "外链视频地址必须以 http:// 或 https:// 开头。".into(),
            ));
        }
    }
    let activity_id = input
        .activity_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from);
    if let Some(aid) = &activity_id {
        let exists: Option<(String,)> =
            sqlx::query_as("SELECT id FROM activities WHERE id = ?")
                .bind(aid)
                .fetch_optional(&state.pool)
                .await?;
        if exists.is_none() {
            return Err(ApiError::BadRequest("关联活动不存在。".into()));
        }
    }

    let id = new_id("note");
    let now = now_iso();
    let mut transaction = state.pool.begin_with("BEGIN IMMEDIATE").await?;
    sqlx::query(
        "INSERT INTO notes
         (id, title, excerpt, content, board, category, media_type, media_url, media_urls, poster_url, author_id, published_at, last_reply_at, activity_id, external_video_url)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(title)
    .bind(excerpt(content))
    .bind(content)
    .bind(board)
    .bind(input.category.trim())
    .bind(&input.media_type)
    .bind(&media_src)
    .bind(&media_urls_json)
    .bind(&poster)
    .bind(&user.member_id)
    .bind(&now)
    .bind(&now)
    .bind(&activity_id)
    .bind(&external_video_url)
    .execute(&mut *transaction)
    .await?;

    // Auto-subscribe author to discussion notifications
    sqlx::query(
        "INSERT OR IGNORE INTO note_subscriptions (note_id, member_id, created_at) VALUES (?, ?, ?)",
    )
    .bind(&id)
    .bind(&user.member_id)
    .bind(&now)
    .execute(&mut *transaction)
    .await?;

    transaction.commit().await?;
    Ok(Json(json!({ "id": id })))
}

async fn update_note(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(note_id): AxumPath<String>,
    Json(input): Json<NotePatch>,
) -> ApiResult<Json<Value>> {
    let user = require_auth(&state.pool, &headers).await?;
    require_csrf(&headers, &user)?;
    type NoteEditRow = (
        String,
        String,
        String,
        String,
        String,
        Option<String>,
        Option<String>,
        String,
    );
    let row: Option<NoteEditRow> = sqlx::query_as(
            "SELECT author_id, title, board, category, content, activity_id, external_video_url, media_type
             FROM notes WHERE id = ?",
        )
        .bind(&note_id)
        .fetch_optional(&state.pool)
        .await?;
    let Some((author_id, title, board, category, content, activity_id, external_video_url, media_type_for_title)) = row
    else {
        return Err(ApiError::NotFound("笔记不存在。".into()));
    };
    if author_id != user.member_id {
        return Err(ApiError::Forbidden);
    }
    let can_manage_all = has_permission(&state.pool, &user, "note.manage_all").await?;

    let next_title = input
        .title
        .map(|s| s.trim().to_string())
        .unwrap_or(title);
    if next_title.chars().count() > 60 {
        return Err(ApiError::BadRequest("标题请控制在 60 个字符以内。".into()));
    }
    let next_board = input
        .board
        .map(|s| s.trim().to_string())
        .unwrap_or(board);
    if !is_valid_board(&state.pool, &next_board).await? {
        return Err(ApiError::BadRequest("所选板块不正确。".into()));
    }
    if next_board == "公告与版规" && !can_manage_all {
        return Err(ApiError::Forbidden);
    }
    let next_category = input
        .category
        .map(|s| s.trim().to_string())
        .unwrap_or(category);
    if next_category.is_empty() {
        return Err(ApiError::BadRequest("请选择笔记分类。".into()));
    }
    let next_content = input
        .content
        .map(|s| s.trim().to_string())
        .unwrap_or(content);
    if next_content.chars().count() > 5000 {
        return Err(ApiError::BadRequest("正文请控制在 5000 字以内。".into()));
    }
    let next_title = derive_note_title(&next_title, &next_content, &media_type_for_title, 0);
    let next_activity_id = match input.activity_id {
        Some(opt) => opt.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()),
        None => activity_id,
    };
    if let Some(aid) = &next_activity_id {
        let exists: Option<(String,)> =
            sqlx::query_as("SELECT id FROM activities WHERE id = ?")
                .bind(aid)
                .fetch_optional(&state.pool)
                .await?;
        if exists.is_none() {
            return Err(ApiError::BadRequest("关联活动不存在。".into()));
        }
    }
    let next_external_url = match input.external_video_url {
        Some(opt) => opt.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()),
        None => external_video_url,
    };
    if let Some(url) = &next_external_url {
        if !valid_external_url(url) || url.len() > 500 {
            return Err(ApiError::BadRequest(
                "外链视频地址必须以 http:// 或 https:// 开头。".into(),
            ));
        }
    }

    sqlx::query(
        "UPDATE notes
         SET title = ?, excerpt = ?, board = ?, category = ?, content = ?, activity_id = ?, external_video_url = ?
         WHERE id = ?",
    )
    .bind(&next_title)
    .bind(excerpt(&next_content))
    .bind(&next_board)
    .bind(&next_category)
    .bind(&next_content)
    .bind(&next_activity_id)
    .bind(&next_external_url)
    .bind(&note_id)
    .execute(&state.pool)
    .await?;

    Ok(Json(json!({ "ok": true })))
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProfilePinnedNoteInput {
    note_id: Option<String>,
}

async fn set_profile_pinned_note(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<ProfilePinnedNoteInput>,
) -> ApiResult<Json<Value>> {
    let user = require_auth(&state.pool, &headers).await?;
    require_csrf(&headers, &user)?;
    let target_id = input
        .note_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    if let Some(note_id) = target_id {
        let row: Option<(String,)> = sqlx::query_as("SELECT author_id FROM notes WHERE id = ?")
            .bind(note_id)
            .fetch_optional(&state.pool)
            .await?;
        let Some((author_id,)) = row else {
            return Err(ApiError::NotFound("帖子不存在。".into()));
        };
        if author_id != user.member_id {
            return Err(ApiError::Forbidden);
        }
        let mut transaction = state.pool.begin_with("BEGIN IMMEDIATE").await?;
        sqlx::query("UPDATE notes SET is_pinned = 0 WHERE author_id = ?")
            .bind(&user.member_id)
            .execute(&mut *transaction)
            .await?;
        sqlx::query("UPDATE notes SET is_pinned = 1 WHERE id = ? AND author_id = ?")
            .bind(note_id)
            .bind(&user.member_id)
            .execute(&mut *transaction)
            .await?;
        transaction.commit().await?;
        return Ok(Json(json!({ "ok": true, "pinnedNoteId": note_id })));
    }

    sqlx::query("UPDATE notes SET is_pinned = 0 WHERE author_id = ?")
        .bind(&user.member_id)
        .execute(&state.pool)
        .await?;
    Ok(Json(json!({ "ok": true, "pinnedNoteId": null })))
}

async fn delete_note(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(note_id): AxumPath<String>,
) -> ApiResult<Json<Value>> {
    let user = require_auth(&state.pool, &headers).await?;
    require_csrf(&headers, &user)?;
    let row: Option<(String, String, String, String)> =
        sqlx::query_as("SELECT author_id, media_url, media_urls, poster_url FROM notes WHERE id = ?")
            .bind(&note_id)
            .fetch_optional(&state.pool)
            .await?;
    let Some((author_id, media_url, media_urls_raw, poster_url)) = row else {
        return Err(ApiError::NotFound("笔记不存在。".into()));
    };
    if author_id != user.member_id {
        return Err(ApiError::Forbidden);
    }

    let comment_images: Vec<(String,)> = sqlx::query_as(
        "SELECT image_url FROM note_comments WHERE note_id = ? AND image_url IS NOT NULL",
    )
    .bind(&note_id)
    .fetch_all(&state.pool)
    .await?;

    sqlx::query("DELETE FROM notes WHERE id = ?")
        .bind(&note_id)
        .execute(&state.pool)
        .await?;

    let _ = remove_media_if_unreferenced(&state.pool, &state.uploads_dir, &media_url).await;
    let _ = remove_media_if_unreferenced(&state.pool, &state.uploads_dir, &poster_url).await;
    if let Ok(extra_urls) = serde_json::from_str::<Vec<String>>(&media_urls_raw) {
        for url in extra_urls {
            let _ = remove_media_if_unreferenced(&state.pool, &state.uploads_dir, &url).await;
        }
    }
    for (img,) in comment_images {
        let _ = remove_media_if_unreferenced(&state.pool, &state.uploads_dir, &img).await;
    }

    Ok(Json(json!({ "ok": true })))
}

async fn insert_notification(
    transaction: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    recipient_id: &str,
    actor_id: &str,
    kind: &str,
    note_id: Option<&str>,
    comment_id: Option<&str>,
    activity_id: Option<&str>,
) -> Result<(), sqlx::Error> {
    if recipient_id == actor_id {
        return Ok(());
    }
    sqlx::query(
        "INSERT INTO notifications
         (id, recipient_id, actor_id, type, note_id, comment_id, activity_id, is_read, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, 0, ?)",
    )
    .bind(new_id("notification"))
    .bind(recipient_id)
    .bind(actor_id)
    .bind(kind)
    .bind(note_id)
    .bind(comment_id)
    .bind(activity_id)
    .bind(now_iso())
    .execute(&mut **transaction)
    .await?;
    Ok(())
}

async fn toggle_like(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(note_id): AxumPath<String>,
) -> ApiResult<Json<Value>> {
    let user = require_auth(&state.pool, &headers).await?;
    require_csrf(&headers, &user)?;
    let mut transaction = state.pool.begin_with("BEGIN IMMEDIATE").await?;
    let note: Option<(String,)> =
        sqlx::query_as("SELECT author_id FROM notes WHERE id = ?")
            .bind(&note_id)
            .fetch_optional(&mut *transaction)
            .await?;
    let Some((author_id,)) = note else {
        return Err(ApiError::NotFound("笔记不存在。".into()));
    };
    let existing: Option<(String,)> = sqlx::query_as(
        "SELECT member_id FROM note_likes WHERE note_id = ? AND member_id = ?",
    )
    .bind(&note_id)
    .bind(&user.member_id)
    .fetch_optional(&mut *transaction)
    .await?;

    let liked = if existing.is_some() {
        sqlx::query("DELETE FROM note_likes WHERE note_id = ? AND member_id = ?")
            .bind(&note_id)
            .bind(&user.member_id)
            .execute(&mut *transaction)
            .await?;
        sqlx::query(
            "DELETE FROM notifications
             WHERE note_id = ? AND actor_id = ? AND type = 'like' AND is_read = 0",
        )
        .bind(&note_id)
        .bind(&user.member_id)
        .execute(&mut *transaction)
        .await?;
        false
    } else {
        sqlx::query("INSERT INTO note_likes (note_id, member_id, created_at) VALUES (?, ?, ?)")
            .bind(&note_id)
            .bind(&user.member_id)
            .bind(now_iso())
            .execute(&mut *transaction)
            .await?;
        // Only notify the post author to avoid spamming every past liker/commenter
        if author_id != user.member_id {
            insert_notification(
                &mut transaction,
                &author_id,
                &user.member_id,
                "like",
                Some(&note_id),
                None,
                None,
            )
            .await?;
        }
        true
    };
    transaction.commit().await?;
    Ok(Json(json!({ "ok": true, "liked": liked })))
}

async fn toggle_bookmark(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(note_id): AxumPath<String>,
) -> ApiResult<Json<Value>> {
    let user = require_auth(&state.pool, &headers).await?;
    require_csrf(&headers, &user)?;
    let exists: Option<(String,)> = sqlx::query_as("SELECT id FROM notes WHERE id = ?")
        .bind(&note_id)
        .fetch_optional(&state.pool)
        .await?;
    if exists.is_none() {
        return Err(ApiError::NotFound("笔记不存在。".into()));
    }
    let existing: Option<(String,)> = sqlx::query_as(
        "SELECT member_id FROM note_bookmarks WHERE note_id = ? AND member_id = ?",
    )
    .bind(&note_id)
    .bind(&user.member_id)
    .fetch_optional(&state.pool)
    .await?;
    let bookmarked = if existing.is_some() {
        sqlx::query("DELETE FROM note_bookmarks WHERE note_id = ? AND member_id = ?")
            .bind(&note_id)
            .bind(&user.member_id)
            .execute(&state.pool)
            .await?;
        false
    } else {
        sqlx::query(
            "INSERT INTO note_bookmarks (note_id, member_id, created_at) VALUES (?, ?, ?)",
        )
        .bind(&note_id)
        .bind(&user.member_id)
        .bind(now_iso())
        .execute(&state.pool)
        .await?;
        true
    };
    Ok(Json(json!({ "ok": true, "bookmarked": bookmarked })))
}

async fn toggle_subscribe(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(note_id): AxumPath<String>,
) -> ApiResult<Json<Value>> {
    let user = require_auth(&state.pool, &headers).await?;
    require_csrf(&headers, &user)?;
    let exists: Option<(String,)> = sqlx::query_as("SELECT id FROM notes WHERE id = ?")
        .bind(&note_id)
        .fetch_optional(&state.pool)
        .await?;
    if exists.is_none() {
        return Err(ApiError::NotFound("笔记不存在。".into()));
    }
    let existing: Option<(String,)> = sqlx::query_as(
        "SELECT member_id FROM note_subscriptions WHERE note_id = ? AND member_id = ?",
    )
    .bind(&note_id)
    .bind(&user.member_id)
    .fetch_optional(&state.pool)
    .await?;
    let subscribed = if existing.is_some() {
        sqlx::query("DELETE FROM note_subscriptions WHERE note_id = ? AND member_id = ?")
            .bind(&note_id)
            .bind(&user.member_id)
            .execute(&state.pool)
            .await?;
        false
    } else {
        sqlx::query(
            "INSERT INTO note_subscriptions (note_id, member_id, created_at) VALUES (?, ?, ?)",
        )
        .bind(&note_id)
        .bind(&user.member_id)
        .bind(now_iso())
        .execute(&state.pool)
        .await?;
        true
    };
    Ok(Json(json!({ "ok": true, "subscribed": subscribed })))
}

async fn add_comment(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(note_id): AxumPath<String>,
    Json(input): Json<CommentInput>,
) -> ApiResult<Json<Value>> {
    let user = require_permission(&state.pool, &headers, "comment.create").await?;
    require_csrf(&headers, &user)?;
    let content = input.content.trim();
    if content.is_empty() || content.chars().count() > 1000 {
        return Err(ApiError::BadRequest("评论长度应为 1 至 1000 字。".into()));
    }
    let image_url = input
        .image_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from);
    if let Some(url) = &image_url {
        if !is_allowed_media_url(&state, url) || url.len() > 800 {
            return Err(ApiError::BadRequest("评论图片地址无效。".into()));
        }
    }

    let mut transaction = state.pool.begin_with("BEGIN IMMEDIATE").await?;
    let note: Option<(String,)> =
        sqlx::query_as("SELECT author_id FROM notes WHERE id = ?")
            .bind(&note_id)
            .fetch_optional(&mut *transaction)
            .await?;
    let Some((author_id,)) = note else {
        return Err(ApiError::NotFound("笔记不存在。".into()));
    };

    let parent_author: Option<String> = if let Some(parent_id) = &input.reply_to_id {
        let parent: Option<(String,)> = sqlx::query_as(
            "SELECT author_id FROM note_comments WHERE id = ? AND note_id = ?",
        )
        .bind(parent_id)
        .bind(&note_id)
        .fetch_optional(&mut *transaction)
        .await?;
        let Some((parent_author,)) = parent else {
            return Err(ApiError::BadRequest("回复的评论不存在。".into()));
        };
        Some(parent_author)
    } else {
        None
    };

    let comment_id = new_id("comment");
    let now = now_iso();
    sqlx::query(
        "INSERT INTO note_comments (id, note_id, author_id, content, image_url, reply_to_id, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&comment_id)
    .bind(&note_id)
    .bind(&user.member_id)
    .bind(content)
    .bind(&image_url)
    .bind(&input.reply_to_id)
    .bind(&now)
    .execute(&mut *transaction)
    .await?;

    sqlx::query("UPDATE notes SET last_reply_at = ? WHERE id = ?")
        .bind(&now)
        .bind(&note_id)
        .execute(&mut *transaction)
        .await?;

    // Notify parent comment author, post author, and explicit subscribers only
    let mut recipients: HashMap<String, &str> = HashMap::new();
    if let Some(parent_author) = &parent_author {
        if parent_author != &user.member_id {
            recipients.insert(parent_author.clone(), "reply");
        }
    }
    if author_id != user.member_id && Some(&author_id) != parent_author.as_ref() {
        recipients.insert(author_id.clone(), "comment");
    }
    let subscribers: Vec<(String,)> = sqlx::query_as(
        "SELECT member_id FROM note_subscriptions WHERE note_id = ?",
    )
    .bind(&note_id)
    .fetch_all(&mut *transaction)
    .await?;
    for (member_id,) in subscribers {
        if member_id != user.member_id && !recipients.contains_key(&member_id) {
            recipients.insert(member_id, "comment");
        }
    }

    for (recipient, kind) in recipients {
        insert_notification(
            &mut transaction,
            &recipient,
            &user.member_id,
            kind,
            Some(&note_id),
            Some(&comment_id),
            None,
        )
        .await?;
    }
    transaction.commit().await?;
    Ok(Json(json!({ "id": comment_id })))
}

async fn delete_comment(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath((note_id, comment_id)): AxumPath<(String, String)>,
) -> ApiResult<Json<Value>> {
    let user = require_auth(&state.pool, &headers).await?;
    require_csrf(&headers, &user)?;
    let row: Option<(String, Option<String>)> = sqlx::query_as(
        "SELECT author_id, image_url FROM note_comments WHERE id = ? AND note_id = ?",
    )
    .bind(&comment_id)
    .bind(&note_id)
    .fetch_optional(&state.pool)
    .await?;
    let Some((author_id, image_url)) = row else {
        return Err(ApiError::NotFound("评论不存在。".into()));
    };
    if author_id != user.member_id {
        return Err(ApiError::Forbidden);
    }
    sqlx::query("DELETE FROM note_comments WHERE id = ?")
        .bind(&comment_id)
        .execute(&state.pool)
        .await?;
    if let Some(img) = image_url {
        let _ = remove_media_if_unreferenced(&state.pool, &state.uploads_dir, &img).await;
    }
    Ok(Json(json!({ "ok": true })))
}

async fn toggle_comment_like(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath((note_id, comment_id)): AxumPath<(String, String)>,
) -> ApiResult<Json<Value>> {
    let user = require_auth(&state.pool, &headers).await?;
    require_csrf(&headers, &user)?;
    let exists: Option<(String,)> =
        sqlx::query_as("SELECT id FROM note_comments WHERE id = ? AND note_id = ?")
            .bind(&comment_id)
            .bind(&note_id)
            .fetch_optional(&state.pool)
            .await?;
    if exists.is_none() {
        return Err(ApiError::NotFound("评论不存在。".into()));
    }
    let existing: Option<(String,)> = sqlx::query_as(
        "SELECT member_id FROM note_comment_likes WHERE comment_id = ? AND member_id = ?",
    )
    .bind(&comment_id)
    .bind(&user.member_id)
    .fetch_optional(&state.pool)
    .await?;
    let liked = if existing.is_some() {
        sqlx::query("DELETE FROM note_comment_likes WHERE comment_id = ? AND member_id = ?")
            .bind(&comment_id)
            .bind(&user.member_id)
            .execute(&state.pool)
            .await?;
        false
    } else {
        sqlx::query(
            "INSERT INTO note_comment_likes (comment_id, member_id, created_at) VALUES (?, ?, ?)",
        )
        .bind(&comment_id)
        .bind(&user.member_id)
        .bind(now_iso())
        .execute(&state.pool)
        .await?;
        true
    };
    Ok(Json(json!({ "ok": true, "liked": liked })))
}

async fn save_activity_crew(
    transaction: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    activity_id: &str,
    crew: &CrewDto,
) -> Result<HashSet<String>, sqlx::Error> {
    let existing_statuses: HashMap<(String, String), String> =
        sqlx::query_as::<_, (String, String, String)>(
            "SELECT member_id, role, copy_status FROM activity_crew WHERE activity_id = ?",
        )
        .bind(activity_id)
        .fetch_all(&mut **transaction)
        .await?
        .into_iter()
        .map(|(mid, role, status)| ((mid, role), status))
        .collect();

    sqlx::query("DELETE FROM activity_crew WHERE activity_id = ?")
        .bind(activity_id)
        .execute(&mut **transaction)
        .await?;
    let mut assigned = HashSet::new();
    for (role, list) in [
        ("photography", &crew.photography),
        ("videography", &crew.videography),
        ("drone", &crew.drone),
    ] {
        let unique: HashSet<&String> = list.iter().collect();
        for member_id in unique {
            let status = existing_statuses
                .get(&(member_id.clone(), role.to_string()))
                .map(String::as_str)
                .unwrap_or("pending");
            sqlx::query(
                "INSERT OR IGNORE INTO activity_crew (activity_id, member_id, role, copy_status) VALUES (?, ?, ?, ?)",
            )
            .bind(activity_id)
            .bind(member_id)
            .bind(role)
            .bind(status)
            .execute(&mut **transaction)
            .await?;
            assigned.insert(member_id.clone());
        }
    }
    Ok(assigned)
}

async fn create_activity(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<ActivityInput>,
) -> ApiResult<Json<Value>> {
    let user = require_auth(&state.pool, &headers).await?;
    require_csrf(&headers, &user)?;
    let can_create = has_permission(&state.pool, &user, "activity.manage_own").await?
        || has_permission(&state.pool, &user, "activity.manage_all").await?;
    if !can_create {
        return Err(ApiError::Forbidden);
    }

    let name = input.name.trim();
    let location = input.location.trim();
    if name.is_empty() || name.chars().count() > 60 {
        return Err(ApiError::BadRequest(
            "活动名称长度应为 1 至 60 个字符。".into(),
        ));
    }
    if location.is_empty() || location.chars().count() > 60 {
        return Err(ApiError::BadRequest(
            "活动地点长度应为 1 至 60 个字符。".into(),
        ));
    }
    if !valid_date(&input.date) {
        return Err(ApiError::BadRequest("活动日期格式不正确。".into()));
    }
    let copy_status = input.copy_status.unwrap_or_else(|| "pending".into());
    if !valid_copy_status(&copy_status) {
        return Err(ApiError::BadRequest("拷卡状态不正确。".into()));
    }

    let id = new_id("activity");
    let now = now_iso();
    let mut transaction = state.pool.begin_with("BEGIN IMMEDIATE").await?;
    sqlx::query(
        "INSERT INTO activities
         (id, name, date, location, copy_status, history_card_count, created_by, created_at)
         VALUES (?, ?, ?, ?, ?, NULL, ?, ?)",
    )
    .bind(&id)
    .bind(name)
    .bind(&input.date)
    .bind(location)
    .bind(&copy_status)
    .bind(&user.member_id)
    .bind(&now)
    .execute(&mut *transaction)
    .await?;

    let mut assigned_members: HashSet<String> = input.participant_ids.into_iter().collect();
    if let Some(crew) = &input.crew {
        let crew_members = save_activity_crew(&mut transaction, &id, crew).await?;
        assigned_members.extend(crew_members);
    }
    for member_id in &assigned_members {
        sqlx::query(
            "INSERT OR IGNORE INTO activity_participants (activity_id, member_id, created_at) VALUES (?, ?, ?)",
        )
        .bind(&id)
        .bind(member_id)
        .bind(&now)
        .execute(&mut *transaction)
        .await?;
    }

    // Notify only registered & approved members, excluding creator
    let member_ids: Vec<(String,)> = sqlx::query_as(
        "SELECT id FROM members WHERE is_registered = 1 AND approval_status = 'approved'",
    )
    .fetch_all(&mut *transaction)
    .await?;
    for (member_id,) in member_ids {
        if member_id == user.member_id {
            continue;
        }
        insert_notification(
            &mut transaction,
            &member_id,
            &user.member_id,
            "activity",
            None,
            None,
            Some(&id),
        )
        .await?;
        if assigned_members.contains(&member_id) {
            insert_notification(
                &mut transaction,
                &member_id,
                &user.member_id,
                "activity-assignment",
                None,
                None,
                Some(&id),
            )
            .await?;
        }
    }
    transaction.commit().await?;
    Ok(Json(json!({ "id": id })))
}

async fn update_activity(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(activity_id): AxumPath<String>,
    Json(input): Json<ActivityPatch>,
) -> ApiResult<Json<Value>> {
    let user = require_auth(&state.pool, &headers).await?;
    require_csrf(&headers, &user)?;
    let current: Option<(String, String, String, String, Option<String>)> = sqlx::query_as(
        "SELECT name, date, location, copy_status, created_by FROM activities WHERE id = ?",
    )
    .bind(&activity_id)
    .fetch_optional(&state.pool)
    .await?;
    let Some((name, date, location, copy_status, created_by)) = current else {
        return Err(ApiError::NotFound("活动不存在。".into()));
    };

    let previous_participants: HashSet<String> = sqlx::query_as::<_, (String,)>(
        "SELECT member_id FROM activity_participants WHERE activity_id = ?",
    )
    .bind(&activity_id)
    .fetch_all(&state.pool)
    .await?
    .into_iter()
    .map(|(id,)| id)
    .collect();
    let previous_crew: HashSet<String> = sqlx::query_as::<_, (String,)>(
        "SELECT member_id FROM activity_crew WHERE activity_id = ?",
    )
    .bind(&activity_id)
    .fetch_all(&state.pool)
    .await?
    .into_iter()
    .map(|(id,)| id)
    .collect();

    let is_involved = created_by.as_deref() == Some(user.member_id.as_str())
        || previous_participants.contains(&user.member_id)
        || previous_crew.contains(&user.member_id);
    let can_manage_all = has_permission(&state.pool, &user, "activity.manage_all").await?;
    let can_manage = can_manage_all
        || (created_by.as_deref() == Some(user.member_id.as_str())
            && has_permission(&state.pool, &user, "activity.manage_own").await?);
    let can_update_copy = can_manage_all
        || (is_involved && has_permission(&state.pool, &user, "activity.copy_own").await?);

    if !can_manage
        && (input.name.is_some()
            || input.date.is_some()
            || input.location.is_some()
            || input.participant_ids.is_some()
            || input.crew.is_some())
    {
        return Err(ApiError::Forbidden);
    }
    if input.copy_status.is_some() && !can_update_copy {
        return Err(ApiError::Forbidden);
    }
    if let Some(status) = &input.copy_status {
        if !valid_copy_status(status) {
            return Err(ApiError::BadRequest("拷卡状态不正确。".into()));
        }
    }
    if let Some(next_date) = &input.date {
        if !valid_date(next_date) {
            return Err(ApiError::BadRequest("活动日期格式不正确。".into()));
        }
    }

    let next_name = input.name.unwrap_or(name);
    let next_date = input.date.unwrap_or(date);
    let next_location = input.location.unwrap_or(location);
    let status_changed = input
        .copy_status
        .as_deref()
        .map(|s| s != copy_status)
        .unwrap_or(false);
    let next_status = input.copy_status.unwrap_or(copy_status);
    let now = now_iso();

    let mut transaction = state.pool.begin_with("BEGIN IMMEDIATE").await?;
    if status_changed {
        sqlx::query(
            "UPDATE activities
             SET name = ?, date = ?, location = ?, copy_status = ?, copy_status_updated_by = ?, copy_status_updated_at = ?
             WHERE id = ?",
        )
        .bind(&next_name)
        .bind(&next_date)
        .bind(&next_location)
        .bind(&next_status)
        .bind(&user.member_id)
        .bind(&now)
        .bind(&activity_id)
        .execute(&mut *transaction)
        .await?;
    } else {
        sqlx::query(
            "UPDATE activities SET name = ?, date = ?, location = ?, copy_status = ? WHERE id = ?",
        )
        .bind(&next_name)
        .bind(&next_date)
        .bind(&next_location)
        .bind(&next_status)
        .bind(&activity_id)
        .execute(&mut *transaction)
        .await?;
    }

    let mut newly_assigned = HashSet::new();
    let mut prev_all = previous_participants.clone();
    prev_all.extend(previous_crew);

    if let Some(crew) = &input.crew {
        let crew_ids = save_activity_crew(&mut transaction, &activity_id, crew).await?;
        for mid in crew_ids {
            sqlx::query(
                "INSERT OR IGNORE INTO activity_participants (activity_id, member_id, created_at) VALUES (?, ?, ?)",
            )
            .bind(&activity_id)
            .bind(&mid)
            .bind(&now)
            .execute(&mut *transaction)
            .await?;
            if !prev_all.contains(&mid) {
                newly_assigned.insert(mid);
            }
        }
    }

    if let Some(participants) = input.participant_ids {
        let existing_statuses: HashMap<String, String> = sqlx::query_as::<_, (String, String)>(
            "SELECT member_id, copy_status FROM activity_participants WHERE activity_id = ?",
        )
        .bind(&activity_id)
        .fetch_all(&mut *transaction)
        .await?
        .into_iter()
        .collect();
        let mut participant_set: HashSet<String> = participants.into_iter().collect();
        if let Some(crew) = &input.crew {
            participant_set.extend(crew.photography.iter().cloned());
            participant_set.extend(crew.videography.iter().cloned());
            participant_set.extend(crew.drone.iter().cloned());
        }
        sqlx::query("DELETE FROM activity_participants WHERE activity_id = ?")
            .bind(&activity_id)
            .execute(&mut *transaction)
            .await?;
        for member_id in &participant_set {
            let member_status = existing_statuses
                .get(member_id)
                .map(String::as_str)
                .unwrap_or("pending");
            sqlx::query(
                "INSERT OR IGNORE INTO activity_participants (activity_id, member_id, created_at, copy_status) VALUES (?, ?, ?, ?)",
            )
            .bind(&activity_id)
            .bind(member_id)
            .bind(&now)
            .bind(member_status)
            .execute(&mut *transaction)
            .await?;
            if !prev_all.contains(member_id) {
                newly_assigned.insert(member_id.clone());
            }
        }
    }

    for member_id in newly_assigned {
        if member_id != user.member_id {
            insert_notification(
                &mut transaction,
                &member_id,
                &user.member_id,
                "activity-assignment",
                None,
                None,
                Some(&activity_id),
            )
            .await?;
        }
    }

    transaction.commit().await?;
    Ok(Json(json!({ "ok": true })))
}

async fn toggle_activity_signup(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(activity_id): AxumPath<String>,
    Json(input): Json<ActivitySignupInput>,
) -> ApiResult<Json<Value>> {
    let user = require_auth(&state.pool, &headers).await?;
    require_csrf(&headers, &user)?;
    if !valid_crew_role(&input.role) {
        return Err(ApiError::BadRequest("报名岗位不正确。".into()));
    }
    let exists: Option<(String,)> = sqlx::query_as("SELECT id FROM activities WHERE id = ?")
        .bind(&activity_id)
        .fetch_optional(&state.pool)
        .await?;
    if exists.is_none() {
        return Err(ApiError::NotFound("活动不存在。".into()));
    }
    let mut transaction = state.pool.begin_with("BEGIN IMMEDIATE").await?;
    let existing: Option<(String,)> = sqlx::query_as(
        "SELECT member_id FROM activity_crew WHERE activity_id = ? AND member_id = ? AND role = ?",
    )
    .bind(&activity_id)
    .bind(&user.member_id)
    .bind(&input.role)
    .fetch_optional(&mut *transaction)
    .await?;

    let signed_up = if existing.is_some() {
        sqlx::query(
            "DELETE FROM activity_crew WHERE activity_id = ? AND member_id = ? AND role = ?",
        )
        .bind(&activity_id)
        .bind(&user.member_id)
        .bind(&input.role)
        .execute(&mut *transaction)
        .await?;
        false
    } else {
        sqlx::query(
            "INSERT INTO activity_crew (activity_id, member_id, role) VALUES (?, ?, ?)",
        )
        .bind(&activity_id)
        .bind(&user.member_id)
        .bind(&input.role)
        .execute(&mut *transaction)
        .await?;
        sqlx::query(
            "INSERT OR IGNORE INTO activity_participants (activity_id, member_id, created_at) VALUES (?, ?, ?)",
        )
        .bind(&activity_id)
        .bind(&user.member_id)
        .bind(now_iso())
        .execute(&mut *transaction)
        .await?;
        true
    };
    transaction.commit().await?;
    Ok(Json(json!({ "ok": true, "signedUp": signed_up })))
}

async fn update_member_copy_status(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath((activity_id, target_member_id)): AxumPath<(String, String)>,
    Json(input): Json<MemberCopyStatusInput>,
) -> ApiResult<Json<Value>> {
    let user = require_auth(&state.pool, &headers).await?;
    require_csrf(&headers, &user)?;
    if !valid_copy_status(&input.copy_status) {
        return Err(ApiError::BadRequest("拷卡状态不正确。".into()));
    }
    let activity: Option<(String,)> =
        sqlx::query_as("SELECT id FROM activities WHERE id = ?")
            .bind(&activity_id)
            .fetch_optional(&state.pool)
            .await?;
    if activity.is_none() {
        return Err(ApiError::NotFound("活动不存在。".into()));
    }

    let participants: HashSet<String> = sqlx::query_as::<_, (String,)>(
        "SELECT member_id FROM activity_participants WHERE activity_id = ?",
    )
    .bind(&activity_id)
    .fetch_all(&state.pool)
    .await?
    .into_iter()
    .map(|(id,)| id)
    .collect();
    let crew_members: HashSet<String> =
        sqlx::query_as::<_, (String,)>("SELECT member_id FROM activity_crew WHERE activity_id = ?")
            .bind(&activity_id)
            .fetch_all(&state.pool)
            .await?
            .into_iter()
            .map(|(id,)| id)
            .collect();

    if !participants.contains(&target_member_id) && !crew_members.contains(&target_member_id) {
        return Err(ApiError::NotFound("该成员未参与此活动。".into()));
    }

    if user.member_id != target_member_id {
        return Err(ApiError::Forbidden);
    }

    let role_opt = input.role.as_deref().map(str::trim).filter(|s| !s.is_empty());
    if let Some(role) = role_opt {
        if !valid_crew_role(role) {
            return Err(ApiError::BadRequest("岗位类型不正确。".into()));
        }
    }

    let now = now_iso();
    let mut transaction = state.pool.begin_with("BEGIN IMMEDIATE").await?;
    if let Some(role) = role_opt {
        let updated = sqlx::query(
            "UPDATE activity_crew
             SET copy_status = ?
             WHERE activity_id = ? AND member_id = ? AND role = ?",
        )
        .bind(&input.copy_status)
        .bind(&activity_id)
        .bind(&target_member_id)
        .bind(role)
        .execute(&mut *transaction)
        .await?;
        if updated.rows_affected() == 0 {
            return Err(ApiError::NotFound("该成员未认领此机位。".into()));
        }
    } else {
        sqlx::query(
            "INSERT INTO activity_participants (activity_id, member_id, created_at, copy_status)
             VALUES (?, ?, ?, ?)
             ON CONFLICT(activity_id, member_id) DO UPDATE SET copy_status = excluded.copy_status",
        )
        .bind(&activity_id)
        .bind(&target_member_id)
        .bind(&now)
        .bind(&input.copy_status)
        .execute(&mut *transaction)
        .await?;
    }

    // Recalculate aggregate activity copy_status across all per-role crew slots + unassigned participants
    let crew_status_rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT member_id, copy_status FROM activity_crew WHERE activity_id = ?",
    )
    .bind(&activity_id)
    .fetch_all(&mut *transaction)
    .await?;
    let assigned_in_crew: HashSet<String> = crew_status_rows
        .iter()
        .map(|(mid, _)| mid.clone())
        .collect();
    let participant_status_rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT member_id, copy_status FROM activity_participants WHERE activity_id = ?",
    )
    .bind(&activity_id)
    .fetch_all(&mut *transaction)
    .await?;

    let mut all_statuses: Vec<String> = crew_status_rows.into_iter().map(|(_, s)| s).collect();
    for (mid, status) in participant_status_rows {
        if !assigned_in_crew.contains(&mid) {
            all_statuses.push(status);
        }
    }

    let aggregate_status = if !all_statuses.is_empty() && all_statuses.iter().all(|s| s == "done") {
        "done"
    } else if all_statuses.iter().all(|s| s == "pending") {
        "pending"
    } else {
        "copying"
    };

    sqlx::query(
        "UPDATE activities
         SET copy_status = ?, copy_status_updated_by = ?, copy_status_updated_at = ?
         WHERE id = ?",
    )
    .bind(aggregate_status)
    .bind(&user.member_id)
    .bind(&now)
    .bind(&activity_id)
    .execute(&mut *transaction)
    .await?;

    transaction.commit().await?;
    Ok(Json(json!({
        "ok": true,
        "copyStatus": input.copy_status,
        "activityCopyStatus": aggregate_status
    })))
}

async fn delete_activity(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(activity_id): AxumPath<String>,
) -> ApiResult<Json<Value>> {
    let user = require_permission(&state.pool, &headers, "activity.manage_all").await?;
    require_csrf(&headers, &user)?;
    sqlx::query("DELETE FROM activities WHERE id = ?")
        .bind(&activity_id)
        .execute(&state.pool)
        .await?;
    Ok(Json(json!({ "ok": true })))
}

async fn create_card(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<StorageCardInput>,
) -> ApiResult<Json<Value>> {
    let user = require_auth(&state.pool, &headers).await?;
    require_csrf(&headers, &user)?;
    let can_manage_all = has_permission(&state.pool, &user, "storage.manage_all").await?;
    let can_manage_own = input.owner_id == user.member_id
        && has_permission(&state.pool, &user, "storage.manage_own").await?;
    if !can_manage_all && !can_manage_own {
        return Err(ApiError::Forbidden);
    }
    if !matches!(input.card_type.as_str(), "SD" | "TF") {
        return Err(ApiError::BadRequest("储存卡类型不正确。".into()));
    }
    if input.label.trim().is_empty() || input.capacity.trim().is_empty() {
        return Err(ApiError::BadRequest("请填写卡片备注和容量。".into()));
    }
    let owner: Option<(String,)> = sqlx::query_as("SELECT id FROM members WHERE id = ?")
        .bind(&input.owner_id)
        .fetch_optional(&state.pool)
        .await?;
    if owner.is_none() {
        return Err(ApiError::BadRequest("储存卡持有人不存在。".into()));
    }
    if let Some(activity_id) = &input.activity_id {
        let exists: Option<(String,)> =
            sqlx::query_as("SELECT id FROM activities WHERE id = ?")
                .bind(activity_id)
                .fetch_optional(&state.pool)
                .await?;
        if exists.is_none() {
            return Err(ApiError::BadRequest("关联活动不存在。".into()));
        }
    }
    let id = new_id("card");
    sqlx::query(
        "INSERT INTO storage_cards
         (id, owner_id, label, type, capacity, front_image_url, activity_id, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(&input.owner_id)
    .bind(input.label.trim())
    .bind(&input.card_type)
    .bind(input.capacity.trim())
    .bind(&input.front_image)
    .bind(&input.activity_id)
    .bind(now_iso())
    .execute(&state.pool)
    .await?;
    Ok(Json(json!({ "id": id })))
}

async fn update_card(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(card_id): AxumPath<String>,
    Json(input): Json<StorageCardPatch>,
) -> ApiResult<Json<Value>> {
    let user = require_auth(&state.pool, &headers).await?;
    require_csrf(&headers, &user)?;
    let owner: Option<(String,)> =
        sqlx::query_as("SELECT owner_id FROM storage_cards WHERE id = ?")
            .bind(&card_id)
            .fetch_optional(&state.pool)
            .await?;
    let Some((owner_id,)) = owner else {
        return Err(ApiError::NotFound("储存卡不存在。".into()));
    };
    let can_manage_all = has_permission(&state.pool, &user, "storage.manage_all").await?;
    let can_manage_own = owner_id == user.member_id
        && has_permission(&state.pool, &user, "storage.manage_own").await?;
    if !can_manage_all && !can_manage_own {
        return Err(ApiError::Forbidden);
    }
    if let Some(activity_id) = &input.activity_id {
        let exists: Option<(String,)> =
            sqlx::query_as("SELECT id FROM activities WHERE id = ?")
                .bind(activity_id)
                .fetch_optional(&state.pool)
                .await?;
        if exists.is_none() {
            return Err(ApiError::BadRequest("关联活动不存在。".into()));
        }
    }
    sqlx::query("UPDATE storage_cards SET activity_id = ? WHERE id = ?")
        .bind(&input.activity_id)
        .bind(&card_id)
        .execute(&state.pool)
        .await?;
    Ok(Json(json!({ "ok": true })))
}

async fn delete_card(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(card_id): AxumPath<String>,
) -> ApiResult<Json<Value>> {
    let user = require_auth(&state.pool, &headers).await?;
    require_csrf(&headers, &user)?;
    let owner: Option<(String, Option<String>)> =
        sqlx::query_as("SELECT owner_id, front_image_url FROM storage_cards WHERE id = ?")
            .bind(&card_id)
            .fetch_optional(&state.pool)
            .await?;
    let Some((owner_id, front_image_url)) = owner else {
        return Err(ApiError::NotFound("储存卡不存在。".into()));
    };
    let can_manage_all = has_permission(&state.pool, &user, "storage.manage_all").await?;
    let can_manage_own = owner_id == user.member_id
        && has_permission(&state.pool, &user, "storage.manage_own").await?;
    if !can_manage_all && !can_manage_own {
        return Err(ApiError::Forbidden);
    }
    sqlx::query("DELETE FROM storage_cards WHERE id = ?")
        .bind(&card_id)
        .execute(&state.pool)
        .await?;
    if let Some(img) = front_image_url {
        let _ = remove_media_if_unreferenced(&state.pool, &state.uploads_dir, &img).await;
    }
    Ok(Json(json!({ "ok": true })))
}

async fn create_station_gear(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<StationGearInput>,
) -> ApiResult<Json<Value>> {
    let user = require_permission(&state.pool, &headers, "equipment.catalog.manage").await?;
    require_csrf(&headers, &user)?;
    let name = input.name.trim();
    let category = input.category.trim();
    if name.is_empty() || category.is_empty() {
        return Err(ApiError::BadRequest("请填写器材名称与分类。".into()));
    }
    let status = input.status.unwrap_or_else(|| "available".into());
    if !matches!(status.as_str(), "available" | "borrowed" | "maintenance") {
        return Err(ApiError::BadRequest("器材状态不正确。".into()));
    }
    let id = new_id("gear");
    sqlx::query(
        "INSERT INTO station_gear (id, name, category, asset_code, status, notes, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(name)
    .bind(category)
    .bind(input.asset_code.unwrap_or_default().trim())
    .bind(&status)
    .bind(input.notes.unwrap_or_default().trim())
    .bind(now_iso())
    .execute(&state.pool)
    .await?;
    Ok(Json(json!({ "id": id })))
}

async fn update_station_gear(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(gear_id): AxumPath<String>,
    Json(input): Json<StationGearPatch>,
) -> ApiResult<Json<Value>> {
    let user = require_permission(&state.pool, &headers, "equipment.catalog.manage").await?;
    require_csrf(&headers, &user)?;
    let row: Option<(String, String, String, String, String)> = sqlx::query_as(
        "SELECT name, category, asset_code, status, notes FROM station_gear WHERE id = ?",
    )
    .bind(&gear_id)
    .fetch_optional(&state.pool)
    .await?;
    let Some((name, category, asset_code, status, notes)) = row else {
        return Err(ApiError::NotFound("台内器材不存在。".into()));
    };
    let next_status = input.status.unwrap_or(status);
    if !matches!(next_status.as_str(), "available" | "borrowed" | "maintenance") {
        return Err(ApiError::BadRequest("器材状态不正确。".into()));
    }
    sqlx::query(
        "UPDATE station_gear SET name = ?, category = ?, asset_code = ?, status = ?, notes = ? WHERE id = ?",
    )
    .bind(input.name.unwrap_or(name).trim())
    .bind(input.category.unwrap_or(category).trim())
    .bind(input.asset_code.unwrap_or(asset_code).trim())
    .bind(&next_status)
    .bind(input.notes.unwrap_or(notes).trim())
    .bind(&gear_id)
    .execute(&state.pool)
    .await?;
    Ok(Json(json!({ "ok": true })))
}

async fn delete_station_gear(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(gear_id): AxumPath<String>,
) -> ApiResult<Json<Value>> {
    let user = require_permission(&state.pool, &headers, "equipment.catalog.manage").await?;
    require_csrf(&headers, &user)?;
    sqlx::query("DELETE FROM station_gear WHERE id = ?")
        .bind(&gear_id)
        .execute(&state.pool)
        .await?;
    Ok(Json(json!({ "ok": true })))
}

async fn create_gear_loan(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<GearLoanInput>,
) -> ApiResult<Json<Value>> {
    let user = require_auth(&state.pool, &headers).await?;
    require_csrf(&headers, &user)?;
    if input.purpose.trim().is_empty() {
        return Err(ApiError::BadRequest("请填写借用用途。".into()));
    }
    if !valid_date(&input.due_date) {
        return Err(ApiError::BadRequest("请选择正确的预计归还日期。".into()));
    }
    let mut transaction = state.pool.begin_with("BEGIN IMMEDIATE").await?;
    let gear: Option<(String,)> =
        sqlx::query_as("SELECT status FROM station_gear WHERE id = ?")
            .bind(&input.gear_id)
            .fetch_optional(&mut *transaction)
            .await?;
    let Some((status,)) = gear else {
        return Err(ApiError::NotFound("台内器材不存在。".into()));
    };
    if status != "available" {
        return Err(ApiError::Conflict("该器材当前不可借用。".into()));
    }
    let activity_id = input
        .activity_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from);
    if let Some(aid) = &activity_id {
        let exists: Option<(String,)> =
            sqlx::query_as("SELECT id FROM activities WHERE id = ?")
                .bind(aid)
                .fetch_optional(&mut *transaction)
                .await?;
        if exists.is_none() {
            return Err(ApiError::BadRequest("关联活动不存在。".into()));
        }
    }
    let loan_id = new_id("loan");
    let now = now_iso();
    sqlx::query(
        "INSERT INTO gear_loans (id, gear_id, borrower_id, activity_id, purpose, borrowed_at, due_date, returned_at, status, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, NULL, 'borrowed', ?)",
    )
    .bind(&loan_id)
    .bind(&input.gear_id)
    .bind(&user.member_id)
    .bind(&activity_id)
    .bind(input.purpose.trim())
    .bind(&now)
    .bind(&input.due_date)
    .bind(&now)
    .execute(&mut *transaction)
    .await?;
    sqlx::query("UPDATE station_gear SET status = 'borrowed' WHERE id = ?")
        .bind(&input.gear_id)
        .execute(&mut *transaction)
        .await?;

    // 器材借出广播：通知全体已通过审核的台员（借用人本人除外）
    let recipients: Vec<(String,)> = sqlx::query_as(
        "SELECT id FROM members WHERE id != ? AND approval_status = 'approved' AND is_registered = 1",
    )
    .bind(&user.member_id)
    .fetch_all(&mut *transaction)
    .await?;
    for (recipient_id,) in recipients {
        sqlx::query(
            "INSERT INTO notifications
             (id, recipient_id, actor_id, type, note_id, comment_id, activity_id, gear_loan_id, is_read, created_at)
             VALUES (?, ?, ?, 'gear-loan', NULL, NULL, ?, ?, 0, ?)",
        )
        .bind(new_id("notification"))
        .bind(&recipient_id)
        .bind(&user.member_id)
        .bind(&activity_id)
        .bind(&loan_id)
        .bind(&now)
        .execute(&mut *transaction)
        .await?;
    }

    transaction.commit().await?;
    Ok(Json(json!({ "id": loan_id })))
}

async fn return_gear_loan(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(loan_id): AxumPath<String>,
) -> ApiResult<Json<Value>> {
    let user = require_auth(&state.read_pool, &headers).await?;
    require_csrf(&headers, &user)?;
    let is_admin = has_permission(&state.read_pool, &user, "equipment.catalog.manage").await?;
    let mut transaction = state.pool.begin_with("BEGIN IMMEDIATE").await?;
    let row: Option<(String, String, String)> =
        sqlx::query_as("SELECT gear_id, borrower_id, status FROM gear_loans WHERE id = ?")
            .bind(&loan_id)
            .fetch_optional(&mut *transaction)
            .await?;
    let Some((gear_id, borrower_id, status)) = row else {
        return Err(ApiError::NotFound("借用记录不存在。".into()));
    };
    if borrower_id != user.member_id && !is_admin {
        return Err(ApiError::Forbidden);
    }
    if status == "returned" {
        return Ok(Json(json!({ "ok": true })));
    }
    sqlx::query("UPDATE gear_loans SET status = 'returned', returned_at = ? WHERE id = ?")
        .bind(now_iso())
        .bind(&loan_id)
        .execute(&mut *transaction)
        .await?;
    sqlx::query("UPDATE station_gear SET status = 'available' WHERE id = ?")
        .bind(&gear_id)
        .execute(&mut *transaction)
        .await?;
    transaction.commit().await?;
    Ok(Json(json!({ "ok": true })))
}

async fn update_carousel(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(slide_id): AxumPath<String>,
    Json(input): Json<CarouselPatch>,
) -> ApiResult<Json<Value>> {
    let user = require_permission(&state.pool, &headers, "carousel.manage").await?;
    require_csrf(&headers, &user)?;
    let row: Option<(String, String, String, String, i64, i64)> = sqlx::query_as(
        "SELECT title, summary, image_url, link, online, \"order\" FROM carousel_slides WHERE id = ?",
    )
    .bind(&slide_id)
    .fetch_optional(&state.pool)
    .await?;
    let Some((title, summary, old_image, link, online, order)) = row else {
        return Err(ApiError::NotFound("轮播图不存在。".into()));
    };
    let next_image = input.image.clone().unwrap_or_else(|| old_image.clone());
    let next_link = input.link.unwrap_or(link);
    let trimmed_link = next_link.trim();
    if !trimmed_link.is_empty()
        && !trimmed_link.starts_with('/')
        && !trimmed_link.starts_with("https://")
        && !trimmed_link.starts_with("http://")
    {
        return Err(ApiError::BadRequest("轮播图跳转链接必须为站内路径或 http(s) 地址。".into()));
    }
    sqlx::query(
        "UPDATE carousel_slides
         SET title = ?, summary = ?, image_url = ?, link = ?, online = ?, \"order\" = ?
         WHERE id = ?",
    )
    .bind(input.title.unwrap_or(title))
    .bind(input.summary.unwrap_or(summary))
    .bind(&next_image)
    .bind(trimmed_link)
    .bind(
        input
            .online
            .map(|value| if value { 1 } else { 0 })
            .unwrap_or(online),
    )
    .bind(input.order.unwrap_or(order))
    .bind(&slide_id)
    .execute(&state.pool)
    .await?;
    if next_image != old_image {
        let _ = remove_media_if_unreferenced(&state.pool, &state.uploads_dir, &old_image).await;
    }
    Ok(Json(json!({ "ok": true })))
}

async fn reorder_carousel(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<CarouselOrderInput>,
) -> ApiResult<Json<Value>> {
    let user = require_permission(&state.pool, &headers, "carousel.manage").await?;
    require_csrf(&headers, &user)?;
    let mut transaction = state.pool.begin_with("BEGIN IMMEDIATE").await?;
    for (order, id) in input.ids.iter().enumerate() {
        sqlx::query("UPDATE carousel_slides SET \"order\" = ? WHERE id = ?")
            .bind(order as i64)
            .bind(id)
            .execute(&mut *transaction)
            .await?;
    }
    transaction.commit().await?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct AssignAdminInput {
    student_id: String,
}

async fn assign_admin_by_student_id(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<AssignAdminInput>,
) -> ApiResult<Json<Value>> {
    let user = require_permission(&state.pool, &headers, "role.manage").await?;
    require_csrf(&headers, &user)?;
    let student_id = input.student_id.trim();
    if student_id.len() != 7 || !student_id.chars().all(|ch| ch.is_ascii_digit()) {
        return Err(ApiError::BadRequest("请输入 7 位数字学籍号。".into()));
    }
    let target: Option<(String, String, String, i64, String)> = sqlx::query_as(
        "SELECT id, name, role, is_registered, approval_status FROM members WHERE student_id = ?",
    )
    .bind(student_id)
    .fetch_optional(&state.pool)
    .await?;
    let Some((member_id, name, current_role, is_registered, approval_status)) = target else {
        return Err(ApiError::NotFound("未找到该学籍号对应的已注册台员。".into()));
    };
    if is_registered == 0 || approval_status != "approved" {
        return Err(ApiError::BadRequest("只能指定已审核通过的在册台员为管理员。".into()));
    }
    if current_role == "super_admin" {
        return Err(ApiError::Conflict(format!("成员「{name}」已经是超级管理员。")));
    }
    sqlx::query("UPDATE members SET role = 'super_admin' WHERE id = ?")
        .bind(&member_id)
        .execute(&state.pool)
        .await?;
    Ok(Json(json!({ "ok": true, "id": member_id, "name": name })))
}

async fn update_member_role(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(member_id): AxumPath<String>,
    Json(input): Json<RolePatch>,
) -> ApiResult<Json<Value>> {
    let user = require_permission(&state.pool, &headers, "role.manage").await?;
    require_csrf(&headers, &user)?;
    if !matches!(input.role.as_str(), "super_admin" | "member") {
        return Err(ApiError::BadRequest("角色不正确。".into()));
    }
    let target: Option<(String, i64, String)> = sqlx::query_as(
        "SELECT role, is_registered, approval_status FROM members WHERE id = ?",
    )
    .bind(&member_id)
    .fetch_optional(&state.pool)
    .await?;
    let Some((current_role, is_registered, approval_status)) = target else {
        return Err(ApiError::NotFound("成员不存在。".into()));
    };
    if input.role == "super_admin" && (is_registered == 0 || approval_status != "approved") {
        return Err(ApiError::BadRequest("只能将已审核通过的在册台员指定为管理员。".into()));
    }
    if member_id == user.member_id && input.role != "super_admin" {
        return Err(ApiError::Conflict("不能取消当前登录账号的管理员身份。".into()));
    }
    if current_role == "super_admin" && input.role != "super_admin" {
        let admins: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM members WHERE role = 'super_admin' AND is_registered = 1 AND approval_status = 'approved'",
        )
        .fetch_one(&state.pool)
        .await?;
        if admins <= 1 {
            return Err(ApiError::Conflict("至少需要保留一位超级管理员。".into()));
        }
    }
    sqlx::query("UPDATE members SET role = ? WHERE id = ?")
        .bind(&input.role)
        .bind(&member_id)
        .execute(&state.pool)
        .await?;
    Ok(Json(json!({ "ok": true })))
}

async fn update_member_approval(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(member_id): AxumPath<String>,
    Json(input): Json<ApprovalPatch>,
) -> ApiResult<Json<Value>> {
    let user = require_permission(&state.pool, &headers, "member.manage").await?;
    require_csrf(&headers, &user)?;
    if !matches!(input.approval_status.as_str(), "approved" | "pending" | "rejected") {
        return Err(ApiError::BadRequest("审核状态不正确。".into()));
    }
    let target: Option<(String,)> = sqlx::query_as("SELECT role FROM members WHERE id = ?")
        .bind(&member_id)
        .fetch_optional(&state.pool)
        .await?;
    let Some((target_role,)) = target else {
        return Err(ApiError::NotFound("成员不存在。".into()));
    };
    if input.approval_status != "approved" {
        if member_id == user.member_id {
            return Err(ApiError::Conflict("不能停用当前登录账号。".into()));
        }
        if target_role == "super_admin" {
            let admins: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM members WHERE role = 'super_admin' AND is_registered = 1 AND approval_status = 'approved'",
            )
            .fetch_one(&state.pool)
            .await?;
            if admins <= 1 {
                return Err(ApiError::Conflict("至少需要保留一位可用超级管理员。".into()));
            }
        }
    }
    sqlx::query("UPDATE members SET approval_status = ? WHERE id = ?")
        .bind(&input.approval_status)
        .bind(&member_id)
        .execute(&state.pool)
        .await?;
    if input.approval_status != "approved" {
        sqlx::query("DELETE FROM sessions WHERE member_id = ?")
            .bind(&member_id)
            .execute(&state.pool)
            .await?;
    }
    Ok(Json(json!({ "ok": true })))
}

async fn reset_member_password(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(member_id): AxumPath<String>,
    Json(input): Json<ResetPasswordInput>,
) -> ApiResult<Json<Value>> {
    let user = require_permission(&state.pool, &headers, "member.manage").await?;
    require_csrf(&headers, &user)?;
    let exists: Option<(String,)> =
        sqlx::query_as("SELECT id FROM members WHERE id = ? AND is_registered = 1")
            .bind(&member_id)
            .fetch_optional(&state.pool)
            .await?;
    if exists.is_none() {
        return Err(ApiError::NotFound("已注册成员不存在。".into()));
    }
    let temp_password = match input.new_password.as_deref().map(str::trim) {
        Some(p) if !p.is_empty() => {
            if p.len() < 6 {
                return Err(ApiError::BadRequest("重置密码至少需要 6 位。".into()));
            }
            p.to_string()
        }
        _ => format!("Ymtv{}", random_hex(4)),
    };
    let password_hash = hash_password(&temp_password)?;
    let mut transaction = state.pool.begin_with("BEGIN IMMEDIATE").await?;
    sqlx::query("UPDATE members SET password_hash = ? WHERE id = ?")
        .bind(password_hash)
        .bind(&member_id)
        .execute(&mut *transaction)
        .await?;
    sqlx::query("DELETE FROM sessions WHERE member_id = ?")
        .bind(&member_id)
        .execute(&mut *transaction)
        .await?;
    transaction.commit().await?;
    Ok(Json(json!({
        "ok": true,
        "temporaryPassword": temp_password
    })))
}

async fn delete_member(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(member_id): AxumPath<String>,
) -> ApiResult<Json<Value>> {
    let user = require_permission(&state.pool, &headers, "member.manage").await?;
    require_csrf(&headers, &user)?;
    if member_id == user.member_id {
        return Err(ApiError::Conflict("不能删除当前登录账号。".into()));
    }
    let target: Option<(String, Option<String>, Option<String>)> =
        sqlx::query_as("SELECT role, avatar_url, banner_url FROM members WHERE id = ?")
            .bind(&member_id)
            .fetch_optional(&state.pool)
            .await?;
    let Some((role, avatar_url, banner_url)) = target else {
        return Err(ApiError::NotFound("成员不存在。".into()));
    };
    if role == "super_admin" {
        let admins: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM members WHERE role = 'super_admin' AND is_registered = 1 AND approval_status = 'approved'",
        )
        .fetch_one(&state.pool)
        .await?;
        if admins <= 1 {
            return Err(ApiError::Conflict("至少需要保留一位超级管理员。".into()));
        }
    }
    sqlx::query("DELETE FROM members WHERE id = ?")
        .bind(&member_id)
        .execute(&state.pool)
        .await?;
    if let Some(url) = avatar_url {
        let _ = remove_media_if_unreferenced(&state.pool, &state.uploads_dir, &url).await;
    }
    if let Some(url) = banner_url {
        let _ = remove_media_if_unreferenced(&state.pool, &state.uploads_dir, &url).await;
    }
    Ok(Json(json!({ "ok": true })))
}

async fn update_role_permissions(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(role): AxumPath<String>,
    Json(input): Json<PermissionIdsInput>,
) -> ApiResult<Json<Value>> {
    let user = require_permission(&state.pool, &headers, "role.manage").await?;
    require_csrf(&headers, &user)?;
    if !matches!(role.as_str(), "super_admin" | "member") {
        return Err(ApiError::BadRequest("角色不正确。".into()));
    }
    let known: HashSet<String> = seed::permissions().into_iter().map(|item| item.id).collect();
    if input.permission_ids.iter().any(|id| !known.contains(id)) {
        return Err(ApiError::BadRequest("包含未知权限。".into()));
    }
    let mut unique_set: HashSet<String> = input.permission_ids.into_iter().collect();
    if role == "super_admin" {
        for core in ["admin.access", "role.manage", "member.manage"] {
            unique_set.insert(core.to_string());
        }
    }
    let unique: Vec<String> = unique_set.into_iter().collect();
    sqlx::query(
        "INSERT INTO role_permissions (role, permission_ids) VALUES (?, ?)
         ON CONFLICT(role) DO UPDATE SET permission_ids = excluded.permission_ids",
    )
    .bind(&role)
    .bind(serde_json::to_string(&unique).unwrap_or_else(|_| "[]".into()))
    .execute(&state.pool)
    .await?;
    Ok(Json(json!({ "ok": true })))
}

async fn update_equipment_catalog(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<EquipmentCatalogInput>,
) -> ApiResult<Json<Value>> {
    let user = require_permission(&state.pool, &headers, "equipment.catalog.manage").await?;
    require_csrf(&headers, &user)?;
    if input.brands.is_empty() {
        return Err(ApiError::BadRequest("设备目录不能为空。".into()));
    }
    let old_row: Option<(String,)> =
        sqlx::query_as("SELECT value FROM site_settings WHERE key = 'equipment_catalog'")
            .fetch_optional(&state.pool)
            .await?;
    let old_brands: Vec<EquipmentBrand> = old_row
        .and_then(|(raw,)| serde_json::from_str(&raw).ok())
        .unwrap_or_else(seed::default_equipment);
    let old_ids: HashSet<String> = old_brands
        .iter()
        .flat_map(|brand| brand.categories.iter())
        .flat_map(|category| category.models.iter())
        .map(|model| model.id.clone())
        .collect();
    let new_ids: HashSet<String> = input
        .brands
        .iter()
        .flat_map(|brand| brand.categories.iter())
        .flat_map(|category| category.models.iter())
        .map(|model| model.id.clone())
        .collect();
    let removed: HashSet<String> = old_ids.difference(&new_ids).cloned().collect();
    let mut transaction = state.pool.begin_with("BEGIN IMMEDIATE").await?;
    sqlx::query(
        "INSERT INTO site_settings (key, value, updated_at) VALUES ('equipment_catalog', ?, ?)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
    )
    .bind(serde_json::to_string(&input.brands).unwrap_or_else(|_| "[]".into()))
    .bind(now_iso())
    .execute(&mut *transaction)
    .await?;
    if !removed.is_empty() {
        let members: Vec<(String, String)> =
            sqlx::query_as("SELECT id, equipment_model_ids FROM members")
                .fetch_all(&mut *transaction)
                .await?;
        for (member_id, raw) in members {
            let model_ids: Vec<String> = serde_json::from_str(&raw).unwrap_or_default();
            if model_ids.iter().any(|id| removed.contains(id)) {
                let next: Vec<String> = model_ids
                    .into_iter()
                    .filter(|id| !removed.contains(id))
                    .collect();
                sqlx::query("UPDATE members SET equipment_model_ids = ? WHERE id = ?")
                    .bind(serde_json::to_string(&next).unwrap_or_else(|_| "[]".into()))
                    .bind(member_id)
                    .execute(&mut *transaction)
                    .await?;
            }
        }
    }
    transaction.commit().await?;
    Ok(Json(json!({ "ok": true })))
}

async fn update_registration_settings(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<RegistrationSettingsPatch>,
) -> ApiResult<Json<Value>> {
    let user = require_permission(&state.pool, &headers, "member.manage").await?;
    require_csrf(&headers, &user)?;
    if !matches!(input.mode.as_str(), "open" | "invite" | "approval") {
        return Err(ApiError::BadRequest("注册模式不正确。".into()));
    }
    let now = now_iso();
    sqlx::query(
        "INSERT INTO site_settings (key, value, updated_at) VALUES ('registration_mode', ?, ?)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
    )
    .bind(&input.mode)
    .bind(&now)
    .execute(&state.pool)
    .await?;
    if let Some(code) = input.invite_code {
        let trimmed = code.trim();
        if trimmed.len() < 4 || trimmed.len() > 32 {
            return Err(ApiError::BadRequest("邀请码长度应为 4 至 32 个字符。".into()));
        }
        sqlx::query(
            "INSERT INTO site_settings (key, value, updated_at) VALUES ('registration_invite_code', ?, ?)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
        )
        .bind(trimmed)
        .bind(&now)
        .execute(&state.pool)
        .await?;
    }
    Ok(Json(json!({ "ok": true })))
}

async fn update_forum_taxonomy(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<ForumTaxonomyInput>,
) -> ApiResult<Json<Value>> {
    let user = require_permission(&state.pool, &headers, "note.manage_all").await?;
    require_csrf(&headers, &user)?;

    let mut seen_boards = HashSet::new();
    let mut boards = Vec::new();
    for item in input.boards {
        let name = item.name.trim().to_string();
        let description = item.description.trim().to_string();
        if name.is_empty() || name.chars().count() > 20 {
            return Err(ApiError::BadRequest("板块名称长度应为 1 至 20 字。".into()));
        }
        if description.chars().count() > 80 {
            return Err(ApiError::BadRequest("板块简介不能超过 80 字。".into()));
        }
        if seen_boards.insert(name.clone()) {
            boards.push(ForumBoardDef { name, description });
        }
    }
    if boards.is_empty() || boards.len() > 20 {
        return Err(ApiError::BadRequest("论坛板块数量需在 1 至 20 个之间。".into()));
    }

    let mut seen_cats = HashSet::new();
    let mut categories = Vec::new();
    for raw in input.categories {
        let tag = raw.trim().to_string();
        if tag.is_empty() || tag.chars().count() > 16 {
            return Err(ApiError::BadRequest("标签长度应为 1 至 16 字。".into()));
        }
        if seen_cats.insert(tag.clone()) {
            categories.push(tag);
        }
    }
    if categories.is_empty() || categories.len() > 30 {
        return Err(ApiError::BadRequest("内容标签数量需在 1 至 30 个之间。".into()));
    }

    let boards_json = serde_json::to_string(&boards)
        .map_err(|e| ApiError::Internal(format!("序列化板块失败：{e}")))?;
    let cats_json = serde_json::to_string(&categories)
        .map_err(|e| ApiError::Internal(format!("序列化标签失败：{e}")))?;

    let now = now_iso();
    sqlx::query(
        "INSERT INTO site_settings (key, value, updated_at) VALUES ('forum_boards', ?, ?)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
    )
    .bind(boards_json)
    .bind(&now)
    .execute(&state.pool)
    .await?;

    sqlx::query(
        "INSERT INTO site_settings (key, value, updated_at) VALUES ('forum_categories', ?, ?)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
    )
    .bind(cats_json)
    .bind(&now)
    .execute(&state.pool)
    .await?;

    Ok(Json(json!({
        "ok": true,
        "forumBoards": boards,
        "forumCategories": categories
    })))
}

async fn cleanup_uploads(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    let user = require_permission(&state.pool, &headers, "admin.access").await?;
    require_csrf(&headers, &user)?;
    let (removed_files, freed_bytes) =
        cleanup_all_orphan_media(&state.pool, &state.uploads_dir).await?;
    Ok(Json(json!({
        "ok": true,
        "removedFiles": removed_files,
        "freedBytes": freed_bytes
    })))
}

async fn list_notifications(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Vec<NotificationDto>>> {
    let user = require_auth(&state.pool, &headers).await?;
    Ok(Json(load_notifications(&state.pool, &user.member_id).await?))
}

async fn unread_notification_count(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    let auth = current_auth(&state.pool, &headers).await?;
    let unread_count: i64 = if let Some(user) = auth {
        sqlx::query_scalar(
            "SELECT COUNT(*) FROM notifications WHERE recipient_id = ? AND is_read = 0",
        )
        .bind(&user.member_id)
        .fetch_one(&state.pool)
        .await?
    } else {
        0
    };
    Ok(Json(json!({ "unreadCount": unread_count })))
}

async fn mark_notification_read(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(notification_id): AxumPath<String>,
) -> ApiResult<Json<Value>> {
    let user = require_auth(&state.pool, &headers).await?;
    require_csrf(&headers, &user)?;
    sqlx::query("UPDATE notifications SET is_read = 1 WHERE id = ? AND recipient_id = ?")
        .bind(&notification_id)
        .bind(&user.member_id)
        .execute(&state.pool)
        .await?;
    Ok(Json(json!({ "ok": true })))
}

async fn mark_all_notifications(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    let user = require_auth(&state.pool, &headers).await?;
    require_csrf(&headers, &user)?;
    sqlx::query("UPDATE notifications SET is_read = 1 WHERE recipient_id = ? AND is_read = 0")
        .bind(&user.member_id)
        .execute(&state.pool)
        .await?;
    Ok(Json(json!({ "ok": true })))
}

fn extension_for_mime(mime: &str) -> Option<&'static str> {
    Some(match mime {
        "image/webp" => "webp",
        "image/jpeg" => "jpg",
        "image/png" => "png",
        "image/gif" => "gif",
        "video/webm" => "webm",
        "video/mp4" => "mp4",
        "video/quicktime" => "mov",
        _ => return None,
    })
}

fn validate_media_magic(mime: &str, bytes: &[u8]) -> bool {
    if bytes.len() < 12 {
        return false;
    }
    match mime {
        "image/webp" => &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP",
        "image/jpeg" => bytes.starts_with(&[0xFF, 0xD8, 0xFF]),
        "image/png" => bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]),
        "image/gif" => bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a"),
        "video/webm" => bytes.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]),
        "video/mp4" | "video/quicktime" => &bytes[4..8] == b"ftyp",
        _ => false,
    }
}

fn media_size_limit(mime: &str) -> usize {
    if mime.starts_with("video/") {
        50 * 1024 * 1024
    } else {
        12 * 1024 * 1024
    }
}

fn is_allowed_media_url(state: &AppState, url: &str) -> bool {
    if url.starts_with("/media/") || url.starts_with("/api/media/") {
        return true;
    }
    if let Some(base) = state.r2.public_base_url() {
        return url.starts_with(base);
    }
    false
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct PresignUploadInput {
    #[serde(default)]
    filename: String,
    content_type: String,
    size: usize,
    #[serde(default)]
    kind: String,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct ConfirmUploadInput {
    key: String,
    #[serde(default)]
    filename: String,
    content_type: String,
    size: i64,
    #[serde(default)]
    original_url: Option<String>,
}

#[derive(serde::Deserialize)]
struct MediaInfoQuery {
    url: String,
}

async fn presign_upload(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<PresignUploadInput>,
) -> ApiResult<Json<Value>> {
    let user = require_auth(&state.pool, &headers).await?;
    require_csrf(&headers, &user)?;

    if !state.r2.is_configured() {
        return Ok(Json(json!({ "fallback": true })));
    }

    let content_type = input
        .content_type
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    let Some(extension) = extension_for_mime(&content_type) else {
        return Err(ApiError::BadRequest(
            "仅支持 WebP、JPG、PNG、GIF、WebM、MP4 或 MOV 文件。".into(),
        ));
    };
    let limit = media_size_limit(&content_type);
    if input.size == 0 || input.size > limit {
        return Err(ApiError::BadRequest(format!(
            "文件过大，{} 文件不能超过 {} MB。",
            if content_type.starts_with("video/") {
                "视频"
            } else {
                "图片"
            },
            limit / 1024 / 1024
        )));
    }

    let kind = if input.kind.trim().is_empty() {
        "posts"
    } else {
        input.kind.trim()
    };
    if matches!(kind, "carousel" | "site-resource" | "SiteResource") {
        if !has_permission(&state.pool, &user, "carousel.manage").await? {
            return Err(ApiError::Forbidden);
        }
    }
    let key = R2Storage::build_object_key(kind, &user.member_id, extension);
    let upload_url = state.r2.presign_put(&key, &content_type).await?;
    let media_url = state.r2.canonical_media_url(&key);

    Ok(Json(json!({
        "fallback": false,
        "uploadUrl": upload_url,
        "key": key,
        "mediaUrl": media_url,
        "contentType": content_type,
        "filename": input.filename,
    })))
}

async fn confirm_upload(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<ConfirmUploadInput>,
) -> ApiResult<Json<Value>> {
    let user = require_auth(&state.pool, &headers).await?;
    require_csrf(&headers, &user)?;

    let key = R2Storage::sanitize_object_key(&input.key)?;
    let expected_user_prefix = format!("userData/{}/", user.member_id);
    let is_site_resource = key.starts_with("SiteResource/");
    if is_site_resource {
        if !has_permission(&state.pool, &user, "carousel.manage").await? {
            return Err(ApiError::Forbidden);
        }
    } else if !key.starts_with(&expected_user_prefix) {
        return Err(ApiError::Forbidden);
    }
    let content_type = input
        .content_type
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    if extension_for_mime(&content_type).is_none() {
        return Err(ApiError::BadRequest("不支持的文件类型。".into()));
    }
    let limit = media_size_limit(&content_type) as i64;
    if input.size <= 0 || input.size > limit {
        return Err(ApiError::BadRequest("文件大小超出限制。".into()));
    }

    let media_url = state.r2.canonical_media_url(&key);
    let is_video = content_type.starts_with("video/");
    let mut original_media_url = input
        .original_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from);
    if let Some(url) = &original_media_url {
        if !is_allowed_media_url(&state, url) || url.len() > 800 {
            return Err(ApiError::BadRequest("原图地址无效。".into()));
        }
    }
    if is_video && original_media_url.is_none() {
        original_media_url = Some(media_url.clone());
    }

    let transcode_status = "none";
    let filename = if input.filename.trim().is_empty() {
        key.rsplit('/').next().unwrap_or("upload").to_string()
    } else {
        input.filename.trim().to_string()
    };

    sqlx::query(
        "INSERT INTO uploads (id, member_id, filename, mime, size, media_url, original_media_url, transcode_status, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(Uuid::new_v4().to_string())
    .bind(&user.member_id)
    .bind(&filename)
    .bind(&content_type)
    .bind(input.size)
    .bind(&media_url)
    .bind(&original_media_url)
    .bind(transcode_status)
    .bind(now_iso())
    .execute(&state.pool)
    .await?;

    Ok(Json(json!({
        "url": media_url,
        "key": key,
        "originalUrl": original_media_url,
        "transcodeStatus": transcode_status
    })))
}

async fn get_media(
    State(state): State<AppState>,
    AxumPath(raw_key): AxumPath<String>,
) -> ApiResult<Response> {
    let key = R2Storage::sanitize_object_key(&raw_key)?;
    if !state.r2.is_configured() && state.r2.public_base_url().is_none() {
        return Err(ApiError::NotFound("对象存储未配置。".into()));
    }
    let target = state.r2.presign_get(&key).await?;
    let mut res = Redirect::temporary(&target).into_response();
    res.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, max-age=300"),
    );
    Ok(res)
}

async fn get_media_info(
    State(state): State<AppState>,
    Query(query): Query<MediaInfoQuery>,
) -> ApiResult<Json<Value>> {
    let url = query.url.trim();
    if url.is_empty() || url.len() > 800 || !is_allowed_media_url(&state, url) {
        return Ok(Json(json!({
            "url": url,
            "originalUrl": Value::Null,
            "transcodeStatus": "none",
            "transcodeError": Value::Null,
            "variants": []
        })));
    }
    type MediaInfoRow = (Option<String>, String, Option<String>, Option<String>);
    let row: Option<MediaInfoRow> = sqlx::query_as(
        "SELECT original_media_url, transcode_status, transcode_error, variants_json
         FROM uploads
         WHERE media_url = ?
         ORDER BY created_at DESC
         LIMIT 1",
    )
    .bind(url)
    .fetch_optional(&state.read_pool)
    .await?;
    let (original_url, variants) = match row {
        Some((orig, _status, _err, variants_raw)) => {
            let parsed: Vec<Value> = variants_raw
                .as_deref()
                .and_then(|raw| serde_json::from_str(raw).ok())
                .unwrap_or_default();
            (
                orig.filter(|s| !s.trim().is_empty()),
                parsed,
            )
        }
        None => (None, Vec::new()),
    };
    Ok(Json(json!({
        "url": url,
        "originalUrl": original_url,
        "transcodeStatus": "none",
        "transcodeError": Value::Null,
        "variants": variants
    })))
}

async fn get_site_resource(
    State(state): State<AppState>,
    AxumPath(raw_key): AxumPath<String>,
) -> ApiResult<Response> {
    let cleaned = raw_key.trim_start_matches('/').to_string();
    let full_key = if cleaned.starts_with("SiteResource/") {
        cleaned
    } else {
        format!("SiteResource/{cleaned}")
    };
    let key = R2Storage::sanitize_object_key(&full_key)?;
    if !state.r2.is_configured() && state.r2.public_base_url().is_none() {
        return Err(ApiError::NotFound("SiteResource 对象存储未配置。".into()));
    }
    let target = state.r2.presign_get(&key).await?;
    let mut res = Redirect::temporary(&target).into_response();
    res.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=300"),
    );
    Ok(res)
}

async fn upload_file(
    State(state): State<AppState>,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> ApiResult<Json<Value>> {
    let user = require_auth(&state.pool, &headers).await?;
    require_csrf(&headers, &user)?;
    let mut kind = "posts".to_string();
    let mut original_url: Option<String> = None;
    let mut uploaded: Option<(String, String, Vec<u8>)> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|error| ApiError::BadRequest(error.to_string()))?
    {
        match field.name() {
            Some("kind") => {
                if let Ok(text) = field.text().await {
                    let trimmed = text.trim();
                    if !trimmed.is_empty() {
                        kind = trimmed.to_string();
                    }
                }
            }
            Some("originalUrl") | Some("original_url") => {
                if let Ok(text) = field.text().await {
                    let trimmed = text.trim();
                    if !trimmed.is_empty() {
                        original_url = Some(trimmed.to_string());
                    }
                }
            }
            Some("file") => {
                let original_name = field.file_name().unwrap_or("upload").to_string();
                let content_type = field
                    .content_type()
                    .unwrap_or("")
                    .split(';')
                    .next()
                    .unwrap_or("")
                    .trim()
                    .to_ascii_lowercase();
                if extension_for_mime(&content_type).is_none() {
                    return Err(ApiError::BadRequest(
                        "仅支持 WebP、JPG、PNG、GIF、WebM、MP4 或 MOV 文件。".into(),
                    ));
                }
                let bytes = field
                    .bytes()
                    .await
                    .map_err(|error| ApiError::BadRequest(error.to_string()))?;
                let limit = media_size_limit(&content_type);
                if bytes.len() > limit {
                    return Err(ApiError::BadRequest(format!(
                        "文件过大，{} 文件不能超过 {} MB。",
                        if content_type.starts_with("video/") {
                            "视频"
                        } else {
                            "图片"
                        },
                        limit / 1024 / 1024
                    )));
                }
                if !validate_media_magic(&content_type, &bytes) {
                    return Err(ApiError::BadRequest(
                        "文件内容与声明的格式不匹配。".into(),
                    ));
                }
                uploaded = Some((original_name, content_type, bytes.to_vec()));
            }
            _ => {}
        }
    }

    if matches!(kind.as_str(), "carousel" | "site-resource" | "SiteResource") {
        if !has_permission(&state.pool, &user, "carousel.manage").await? {
            return Err(ApiError::Forbidden);
        }
    }

    if let Some(url) = &original_url {
        if !is_allowed_media_url(&state, url) || url.len() > 800 {
            return Err(ApiError::BadRequest("原图地址无效。".into()));
        }
    }

    let Some((original_name, content_type, bytes)) = uploaded else {
        return Err(ApiError::BadRequest("没有收到上传文件。".into()));
    };
    let extension = extension_for_mime(&content_type).unwrap_or("bin");

    let size = bytes.len() as i64;
    let is_video = content_type.starts_with("video/");

    let media_url = if state.r2.is_configured() {
        let key = R2Storage::build_object_key(&kind, &user.member_id, extension);
        state.r2.put_bytes(&key, &content_type, bytes).await?;
        state.r2.canonical_media_url(&key)
    } else {
        let member_dir = state.uploads_dir.join(&user.member_id);
        tokio::fs::create_dir_all(&member_dir).await?;
        let filename = format!("{}.{}", Uuid::new_v4(), extension);
        let path = member_dir.join(&filename);
        tokio::fs::write(&path, &bytes).await?;
        format!("/media/{}/{}", user.member_id, filename)
    };

    if is_video && original_url.is_none() {
        original_url = Some(media_url.clone());
    }
    let transcode_status = "none";

    sqlx::query(
        "INSERT INTO uploads (id, member_id, filename, mime, size, media_url, original_media_url, transcode_status, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(Uuid::new_v4().to_string())
    .bind(&user.member_id)
    .bind(&original_name)
    .bind(&content_type)
    .bind(size)
    .bind(&media_url)
    .bind(&original_url)
    .bind(transcode_status)
    .bind(now_iso())
    .execute(&state.pool)
    .await?;

    Ok(Json(json!({
        "url": media_url,
        "originalUrl": original_url,
        "transcodeStatus": transcode_status
    })))
}
