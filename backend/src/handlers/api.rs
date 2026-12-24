use std::collections::{HashMap, HashSet};

use axum::{
    extract::{FromRequest, Multipart, Path as AxumPath, Query, Request, State},
    http::{header, HeaderMap, HeaderValue},
    response::{IntoResponse, Redirect, Response},
    routing::{delete, get, patch, post, put},
    Json, Router,
};
use chrono::{NaiveDate, Utc};
use rusqlite::{params, OptionalExtension, TransactionBehavior};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    auth::{
        clear_cookie_headers, clear_login_failures, create_session, current_auth, delete_session,
        has_permission, hash_password, login_is_limited, random_hex, record_login_failure,
        require_auth, require_csrf, require_permission, session_cookie_headers, verify_password,
    },
    config::{AuthSettings, CorsSettings, ForumSettings, RegistrationSettings, SiteSettings, StorageSettings},
    db::{
        cleanup_all_orphan_media, load_bootstrap, load_note_detail, load_notes_page,
        load_notifications, load_public_member_profile, remove_media_if_unreferenced, SqliteDb,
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
        .route("/auth/yunopass/sync-profile", post(yunopass_sync_profile))
        .route("/auth/logout", post(logout))
        .route("/profile", patch(update_profile))
        .route("/profile/avatar", post(upload_profile_avatar))
        .route("/profile/banner", post(upload_profile_banner))
        .route("/profile/password", post(change_password))
        .route("/profile/equipment", put(update_profile_equipment))
        .route("/profile/pinned-note", put(set_profile_pinned_note))
        .route("/profile/apply-staff", post(apply_staff))
        .route("/profile/complete-onboarding", post(complete_onboarding))
        .route("/preferences", get(get_preferences).put(update_preferences))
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
        .route("/carousel", post(create_carousel))
        .route("/carousel/order", put(reorder_carousel))
        .route("/carousel/{id}", patch(update_carousel).delete(delete_carousel))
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
        .route("/admin/config", get(get_admin_config))
        .route("/admin/config/site", put(update_site_config))
        .route("/admin/config/cors", put(update_cors_config))
        .route("/admin/config/storage", put(update_storage_config))
        .route("/admin/config/storage/test", post(test_storage_config))
        .route("/admin/config/auth", put(update_auth_config))
        .route("/admin/config/yunopass", put(update_auth_config))
        .route("/admin/config/reload", post(reload_config))
        .route("/admin/backup/database", get(backup_database))
        .route("/admin/backup/config", get(backup_config))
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
    let cfg = state.config.get_auth();
    YunoPassConfigDto {
        base_url: cfg.base_url.trim_end_matches('/').to_string(),
        client_id: cfg.client_id,
        pool_id: cfg.pool_id,
        turnstile_site_key: cfg.turnstile_site_key,
    }
}

async fn bootstrap(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<BootstrapDto>> {
    let auth = current_auth(&state.read_pool, &headers)?;
    let site_cfg = state.config.get_site();
    let site_dto = SiteConfigDto {
        name: site_cfg.name,
        description: site_cfg.description,
        favicon_url: site_cfg.favicon_url,
        logo_url: site_cfg.logo_url,
    };
    let reg = state.config.get_registration();
    let forum = state.config.get_forum();
    let carousel = state.config.get_carousel();
    let role_permissions = state.config.get_role_permissions();
    let equipment = state.config.get_equipment_catalog();
    let invite_codes = reg.effective_invite_codes();
    let reg_dto = RegistrationSettingsDto {
        mode: reg.mode,
        invite_code: Some(reg.invite_code),
        invite_codes,
    };
    Ok(Json(
        load_bootstrap(
            &state.read_pool,
            auth.as_ref(),
            site_dto,
            yunopass_config_dto(&state),
            reg_dto,
            forum.boards,
            forum.categories,
            carousel,
            role_permissions,
            equipment,
        )?,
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
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| ApiError::Internal(format!("初始化 HTTP 客户端失败：{e}")))?;
    Ok(CLIENT.get_or_init(|| built))
}

async fn fetch_yunopass_profile(state: &AppState, token: &str) -> ApiResult<YunoPassProfile> {
    let token = token.trim();
    if token.is_empty() {
        return Err(ApiError::UnauthorizedMessage("缺少 YunoPass 令牌。".into()));
    }
    let yp_cfg = state.config.get_auth();
    let url = format!(
        "{}/api/user/profile",
        yp_cfg.base_url.trim_end_matches('/')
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

    let expected_pool = yp_cfg.pool_id.trim();
    if !expected_pool.is_empty() {
        match profile.user_pool_id.as_deref().map(str::trim) {
            Some(actual_pool) if actual_pool.eq_ignore_ascii_case(expected_pool) => {}
            _ => return Err(ApiError::Forbidden),
        }
    }

    Ok(profile)
}

fn is_placeholder_email(email: Option<&str>) -> bool {
    match email {
        None => true,
        Some(e) => {
            let lower = e.trim().to_ascii_lowercase();
            lower.is_empty() || (lower.starts_with("null+") && lower.ends_with("@test.com"))
        }
    }
}

fn validate_password(password: &str) -> ApiResult<()> {
    if password.chars().count() < 6 || password.len() > 72 {
        return Err(ApiError::BadRequest(
            "密码长度至少 6 个字符，且不超过 72 UTF-8 字节。".into(),
        ));
    }
    Ok(())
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

    // 1. 仅按 yunopass_id 精确查找已绑定账号（不再用 username == student_id 自动绑定，学籍号由 YMTV 独立管理）
    let existing: Option<(String, String, Option<String>, i64)> = state.pool.lock().query_row(
        "SELECT id, approval_status, yunopass_id, profile_reviewed FROM members WHERE yunopass_id = ? LIMIT 1",
        params![&profile.id],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
    ).optional()?;

    if let Some((member_id, approval_status, existing_yunopass_id, profile_reviewed)) = existing {
        if let Some(bound_id) = existing_yunopass_id.as_deref() {
            if bound_id != profile.id {
                return Err(ApiError::Conflict("该账号已绑定其他 YunoPass 账号。".into()));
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

        let clean_avatar = profile
            .avatar_url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let clean_banner = profile
            .banner_url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        state.pool.lock().execute(
        "UPDATE members
             SET yunopass_id = ?,
                 yunopass_uid = ?,
                 email = COALESCE(?, email),
                 email_verified = ?,
                 avatar_url = ?,
                 banner_url = ?
             WHERE id = ?",
        params![&profile.id, profile.uid, &clean_email, email_verified_int, clean_avatar, clean_banner, &member_id],
    )?;

        let (session_token, _csrf) = create_session(&state.pool, &member_id)?;
        let needs_email_bind = !profile.email_verified || is_placeholder_email(clean_email.as_deref());
        return Ok(response_with_cookies(
            json!({
                "ok": true,
                "pendingApproval": false,
                "needsEmailBind": needs_email_bind,
                "needsProfileReview": profile_reviewed == 0
            }),
            session_cookie_headers(&session_token, state.secure_cookies),
        ));
    }

    // 2. 新用户首次通过 YunoPass 注册：默认成为 guest（游客）
    // 如果勾选申请成为台员（apply_for_staff = true），需填写 7 位学籍号、真实姓名、届数、岗位；
    // 命中任意预配置邀请码直接成为 member，否则保持 guest 并进入待审核通道。
    let nickname = input
        .nickname
        .as_deref()
        .or(profile.nickname.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("新用户");
    if nickname.chars().count() > 20 {
        return Err(ApiError::BadRequest("昵称长度不能超过 20 个字符。".into()));
    }

    let (student_id_val, name_val, cohort_val, direction_val, role_val, staff_app_status) =
        if input.apply_for_staff {
            let sid = input.student_id.as_deref().map(str::trim).unwrap_or("");
            let real_name = input
                .name
                .as_deref()
                .map(str::trim)
                .unwrap_or("");
            let cohort = input.cohort.ok_or_else(|| ApiError::BadRequest("请选择届数。".into()))?;
            let position = input.position.as_deref().map(str::trim).unwrap_or("");

            if sid.len() != 7 || !sid.chars().all(|ch| ch.is_ascii_digit()) {
                return Err(ApiError::BadRequest("请填写 7 位数字学籍号。".into()));
            }
            if real_name.is_empty() || real_name.chars().count() > 20 {
                return Err(ApiError::BadRequest("真实姓名长度应为 1 至 20 个字符。".into()));
            }
            if !(2001..=2101).contains(&cohort) {
                return Err(ApiError::BadRequest("届数不在允许范围内。".into()));
            }
            if !valid_position(position) {
                return Err(ApiError::BadRequest("岗位不在允许范围内。".into()));
            }

            let sid_taken: Option<(String,)> =
                state.pool.lock().query_row(
        "SELECT id FROM members WHERE student_id = ?",
        params![sid],
        |row| Ok((row.get(0)?,)),
    ).optional()?;
            if sid_taken.is_some() {
                return Err(ApiError::Conflict("该学籍号已注册或已被占用。".into()));
            }

            let reg_settings = state.config.get_registration();
            let provided_code = input.invite_code.as_deref().unwrap_or("").trim();
            if !provided_code.is_empty() {
                if reg_settings.matches_invite_code(provided_code) {
                    (Some(sid.to_string()), real_name.to_string(), cohort, position.to_string(), "member", "approved")
                } else {
                    return Err(ApiError::BadRequest("入台邀请码不正确，若无邀请码请留空进入审核通道。".into()));
                }
            } else {
                // 保持 guest 账号，进入台员审核通道，审核通过后自动升级为 member
                (Some(sid.to_string()), real_name.to_string(), cohort, position.to_string(), "guest", "pending")
            }
        } else {
            let sid_opt = input
                .student_id
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty());
            let clean_sid = if let Some(sid) = sid_opt {
                if sid.len() != 7 || !sid.chars().all(|ch| ch.is_ascii_digit()) {
                    return Err(ApiError::BadRequest("学籍号应为 7 位数字。".into()));
                }
                let sid_taken: Option<(String,)> =
                    state.pool.lock().query_row(
        "SELECT id FROM members WHERE student_id = ?",
        params![sid],
        |row| Ok((row.get(0)?,)),
    ).optional()?;
                if sid_taken.is_some() {
                    return Err(ApiError::Conflict("该学籍号已被使用。".into()));
                }
                Some(sid.to_string())
            } else {
                None
            };
            (clean_sid, nickname.to_string(), 0_i64, String::new(), "guest", "none")
        };

    let member_id = Uuid::new_v4().to_string();
    let created_at = now_iso();
    let student_id_db = student_id_val
        .unwrap_or_else(|| format!("guest_{}", &member_id[..8]));
    let bio_val = if role_val == "guest" {
        "游客账号，欢迎参与评论与互动。"
    } else {
        "刚刚加入育明电视台，期待和大家一起记录校园。"
    };
    state.pool.lock().execute(
        "INSERT INTO members
         (id, student_id, name, nickname, password_hash, avatar_url, banner_url, cohort, direction, role, is_registered, approval_status, staff_application_status, profile_reviewed, bio, equipment_model_ids, created_at, yunopass_id, yunopass_uid, email, email_verified)
         VALUES (?, ?, ?, ?, NULL, ?, ?, ?, ?, ?, 1, 'approved', ?, 1, ?, '[]', ?, ?, ?, ?, ?)",
        params![&member_id, &student_id_db, &name_val, nickname, &profile.avatar_url, &profile.banner_url, cohort_val, &direction_val, role_val, staff_app_status, bio_val, &created_at, &profile.id, profile.uid, &clean_email, email_verified_int],
    )
    .map_err(|error| {
        if is_unique_violation(&error) {
            ApiError::Conflict("该学籍号或 YunoPass 账号已绑定。".into())
        } else {
            ApiError::from(error)
        }
    })?;

    let (session_token, _csrf) = create_session(&state.pool, &member_id)?;
    Ok(response_with_cookies(
        json!({
            "ok": true,
            "pendingApproval": false,
            "staffPending": staff_app_status == "pending",
            "needsEmailBind": !profile.email_verified || is_placeholder_email(clean_email.as_deref()),
            "needsProfileReview": false
        }),
        session_cookie_headers(&session_token, state.secure_cookies),
    ))
}

async fn yunopass_sync_email(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<YunoPassSyncEmailInput>,
) -> ApiResult<Json<Value>> {
    let user = require_auth(&state.pool, &headers)?;
    require_csrf(&headers, &user)?;
    let profile = fetch_yunopass_profile(&state, &input.token).await?;

    let bound: Option<(Option<String>,)> =
        state.pool.lock().query_row(
        "SELECT yunopass_id FROM members WHERE id = ?",
        params![&user.member_id],
        |row| Ok((row.get(0)?,)),
    ).optional()?;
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

    let clean_avatar = profile
        .avatar_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let clean_banner = profile
        .banner_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    state.pool.lock().execute(
        "UPDATE members
         SET yunopass_uid = CASE WHEN NOT EXISTS (SELECT 1 FROM members WHERE yunopass_uid = ? AND id != ?) THEN ? ELSE yunopass_uid END,
             email = COALESCE(?, email),
             email_verified = ?,
             avatar_url = CASE WHEN ? = 1 THEN ? ELSE avatar_url END,
             banner_url = CASE WHEN ? = 1 THEN ? ELSE banner_url END
         WHERE id = ?",
        params![profile.uid, &user.member_id, profile.uid, &clean_email, email_verified_int, 1_i64, &clean_avatar, 1_i64, &clean_banner, &user.member_id],
    )?;

    Ok(Json(json!({
        "ok": true,
        "email": clean_email,
        "emailVerified": profile.email_verified
    })))
}

fn sync_single_member_from_yunopass_json(
    pool: &SqliteDb,
    yp_id: &str,
    data: &Value,
) -> Result<(), rusqlite::Error> {
    let yp_uid = data.get("uid").and_then(Value::as_i64);
    let yp_email = data
        .get("email")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let yp_verified = data
        .get("email_verified")
        .and_then(Value::as_bool)
        .map(i64::from);
    let has_avatar = data.get("avatar_url").is_some();
    let yp_avatar = data
        .get("avatar_url")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let has_banner = data.get("banner_url").is_some();
    let yp_banner = data
        .get("banner_url")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    pool.lock().execute(
        "UPDATE members
         SET yunopass_uid = CASE WHEN ? IS NOT NULL AND NOT EXISTS (SELECT 1 FROM members WHERE yunopass_uid = ? AND yunopass_id != ?) THEN ? ELSE yunopass_uid END,
             email = COALESCE(?, email),
             email_verified = COALESCE(?, email_verified),
             avatar_url = CASE WHEN ? = 1 THEN ? ELSE avatar_url END,
             banner_url = CASE WHEN ? = 1 THEN ? ELSE banner_url END
         WHERE yunopass_id = ?",
        params![yp_uid, yp_uid, yp_id, yp_uid, &yp_email, yp_verified, i64::from(has_avatar), &yp_avatar, i64::from(has_banner), &yp_banner, yp_id],
    )?;

    Ok(())
}

async fn yunopass_sync_profile(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    let user = require_auth(&state.pool, &headers)?;
    require_csrf(&headers, &user)?;

    let bound: Option<(Option<String>,)> =
        state.pool.lock().query_row(
        "SELECT yunopass_id FROM members WHERE id = ?",
        params![&user.member_id],
        |row| Ok((row.get(0)?,)),
    ).optional()?;
    let Some((Some(raw_yp_id),)) = bound else {
        return Ok(Json(json!({ "ok": true, "synced": false })));
    };
    let yp_id = raw_yp_id.trim();
    if yp_id.is_empty() || state.config.get_auth().client_secret.trim().is_empty() {
        return Ok(Json(json!({ "ok": true, "synced": false })));
    }

    let path = format!("/api/pool-admin/users/{}", percent_encode(yp_id));
    let data = yunopass_pool_admin_request(&state, reqwest::Method::GET, &path, None).await?;
    sync_single_member_from_yunopass_json(&state.pool, yp_id, &data)?;

    Ok(Json(json!({ "ok": true, "synced": true })))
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
    let yp = state.config.get_auth();
    let base_url = yp.base_url.trim().trim_end_matches('/').to_string();
    let client_id = yp.client_id.trim().to_string();
    let client_secret = yp.client_secret.trim().to_string();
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
    let _user = require_permission(&state.pool, &state.config, &headers, "member.manage")?;
    let yp = state.config.get_auth();
    let configured = !yp.client_secret.trim().is_empty();
    if !configured {
        return Ok(Json(json!({
            "configured": false,
            "connected": false,
            "baseUrl": yp.base_url,
            "clientId": yp.client_id,
            "poolId": yp.pool_id,
            "error": "未配置 yunopass.client_secret / YUNOPASS_CLIENT_SECRET"
        })));
    }

    match yunopass_pool_admin_request(&state, reqwest::Method::GET, "/api/pool-admin/status", None).await {
        Ok(data) => Ok(Json(json!({
            "configured": true,
            "connected": true,
            "baseUrl": yp.base_url,
            "clientId": yp.client_id,
            "poolId": data.get("pool_id").and_then(|v| v.as_str()).unwrap_or(&yp.pool_id),
            "userCount": data.get("user_count").and_then(|v| v.as_i64()).unwrap_or(0)
        }))),
        Err(err) => Ok(Json(json!({
            "configured": true,
            "connected": false,
            "baseUrl": yp.base_url,
            "clientId": yp.client_id,
            "poolId": yp.pool_id,
            "error": err.to_string()
        }))),
    }
}

async fn admin_yunopass_list_users(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<AdminYunoPassUsersQuery>,
) -> ApiResult<Json<Value>> {
    let _user = require_permission(&state.pool, &state.config, &headers, "member.manage")?;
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

    // 将 YunoPass 返回的 UID / 邮箱 / 验证状态 / 头像 / 头图同步回本地 members（两阶段事务避免 UID 互换触发 UNIQUE 冲突）
    if let Some(users) = data.get("users").and_then(Value::as_array) {
        type YunoPassUserSyncRow = (
            String,
            Option<i64>,
            Option<String>,
            Option<i64>,
            bool,
            Option<String>,
            bool,
            Option<String>,
        );
        let mut updates: Vec<YunoPassUserSyncRow> = Vec::new();
        for item in users {
            let Some(yp_id) = item.get("id").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()) else {
                continue;
            };
            let yp_uid = item.get("uid").and_then(Value::as_i64);
            let yp_email = item.get("email").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
            let yp_verified = item.get("email_verified").and_then(Value::as_bool).map(i64::from);
            let has_avatar = item.get("avatar_url").is_some();
            let yp_avatar = item.get("avatar_url").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
            let has_banner = item.get("banner_url").is_some();
            let yp_banner = item.get("banner_url").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
            updates.push((yp_id.to_string(), yp_uid, yp_email, yp_verified, has_avatar, yp_avatar, has_banner, yp_banner));
        }

        if !updates.is_empty() {
            let mut __tx_conn = state.pool.lock();
            let tx = __tx_conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            // 阶段 1：先把涉及 UID 变更的本地记录挪到临时负数，避免两两互换时触发 UNIQUE 约束
            for (idx, (yp_id, yp_uid, _, _, _, _, _, _)) in updates.iter().enumerate() {
                if let Some(uid) = yp_uid {
                    let temp_uid = -(idx as i64 + 1) - 1_000_000;
                    tx.execute(
        "UPDATE members SET yunopass_uid = ? WHERE yunopass_id = ? AND (yunopass_uid IS NULL OR yunopass_uid != ?)",
        params![temp_uid, yp_id, uid],
    )?;
                }
            }
            // 阶段 2：写入最终 UID 与资料字段
            for (yp_id, yp_uid, yp_email, yp_verified, has_avatar, yp_avatar, has_banner, yp_banner) in &updates {
                tx.execute(
        "UPDATE members
                     SET yunopass_uid = COALESCE(?, yunopass_uid),
                         email = COALESCE(?, email),
                         email_verified = COALESCE(?, email_verified),
                         avatar_url = CASE WHEN ? = 1 THEN ? ELSE avatar_url END,
                         banner_url = CASE WHEN ? = 1 THEN ? ELSE banner_url END
                     WHERE yunopass_id = ?",
        params![yp_uid, yp_email, yp_verified, i64::from(*has_avatar), yp_avatar, i64::from(*has_banner), yp_banner, yp_id],
    )?;
            }
            tx.commit()?;
        }
    }

    Ok(Json(data))
}

async fn admin_yunopass_get_user(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(yunopass_id): AxumPath<String>,
) -> ApiResult<Json<Value>> {
    let _user = require_permission(&state.pool, &state.config, &headers, "member.manage")?;
    let path = format!("/api/pool-admin/users/{}", percent_encode(yunopass_id.trim()));
    let data = yunopass_pool_admin_request(&state, reqwest::Method::GET, &path, None).await?;
    let _ = sync_single_member_from_yunopass_json(&state.pool, yunopass_id.trim(), &data);
    Ok(Json(data))
}

async fn admin_yunopass_create_user(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<AdminYunoPassCreateUserInput>,
) -> ApiResult<Json<Value>> {
    let user = require_permission(&state.pool, &state.config, &headers, "member.manage")?;
    require_csrf(&headers, &user)?;

    let bind_member_id = input
        .bind_member_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if let Some(member_id) = bind_member_id {
        let target: Option<(Option<String>,)> =
            state.pool.lock().query_row(
        "SELECT yunopass_id FROM members WHERE id = ?",
        params![member_id],
        |row| Ok((row.get(0)?,)),
    ).optional()?;
        match target {
            None => return Err(ApiError::NotFound("待绑定的本地成员不存在。".into())),
            Some((Some(existing_yp_id),)) if !existing_yp_id.trim().is_empty() => {
                return Err(ApiError::Conflict(
                    "该本地成员已绑定其他 YunoPass 账号，请先解绑后再创建绑定。".into(),
                ));
            }
            Some(_) => {}
        }
    }

    let clean_email = input.email.trim();
    let clean_nickname = input.nickname.trim();
    if clean_email.is_empty() || !clean_email.contains('@') || clean_email.len() > 254 {
        return Err(ApiError::BadRequest("请填写有效的邮箱地址。".into()));
    }
    if clean_nickname.is_empty() || clean_nickname.chars().count() > 20 {
        return Err(ApiError::BadRequest("昵称长度应为 1 至 20 个字符。".into()));
    }
    let mut payload = json!({
        "email": clean_email,
        "nickname": clean_nickname,
    });
    if let Some(obj) = payload.as_object_mut() {
        if let Some(u) = input.username.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            obj.insert("username".into(), json!(u));
        }
        if let Some(p) = input.password.as_deref().filter(|s| !s.is_empty()) {
            validate_password(p)?;
            obj.insert("password".into(), json!(p));
        }
        if let Some(v) = input.email_verified {
            obj.insert("email_verified".into(), json!(v));
        }
        if let Some(a) = input.avatar_url.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            if a.len() > 800 || !(a.starts_with('/') || a.starts_with("https://") || a.starts_with("http://")) {
                return Err(ApiError::BadRequest("头像地址无效。".into()));
            }
            obj.insert("avatar_url".into(), json!(a));
        }
        if let Some(b) = input.banner_url.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            if b.len() > 800 || !(b.starts_with('/') || b.starts_with("https://") || b.starts_with("http://")) {
                return Err(ApiError::BadRequest("头图地址无效。".into()));
            }
            obj.insert("banner_url".into(), json!(b));
        }
    }

    let created = yunopass_pool_admin_request(
        &state,
        reqwest::Method::POST,
        "/api/pool-admin/users",
        Some(payload),
    )
    .await?;

    if let Some(member_id) = bind_member_id {
        let yp_id = created.get("id").and_then(|v| v.as_str());
        let yp_uid = created.get("uid").and_then(|v| v.as_i64());
        let yp_email = created.get("email").and_then(|v| v.as_str());
        let yp_verified = created
            .get("email_verified")
            .and_then(|v| v.as_bool())
            .map(i64::from);
        let has_avatar = created.get("avatar_url").is_some() || input.avatar_url.is_some();
        let yp_avatar = created.get("avatar_url").and_then(|v| v.as_str()).map(str::trim).filter(|s| !s.is_empty());
        let has_banner = created.get("banner_url").is_some() || input.banner_url.is_some();
        let yp_banner = created.get("banner_url").and_then(|v| v.as_str()).map(str::trim).filter(|s| !s.is_empty());
        if let Some(yp_id) = yp_id {
            state.pool.lock().execute(
        "UPDATE members
                 SET yunopass_id = ?, yunopass_uid = ?, email = COALESCE(?, email), email_verified = COALESCE(?, email_verified), avatar_url = CASE WHEN ? = 1 THEN ? ELSE avatar_url END, banner_url = CASE WHEN ? = 1 THEN ? ELSE banner_url END
                 WHERE id = ? AND (yunopass_id IS NULL OR yunopass_id = ?)",
        params![yp_id, yp_uid, yp_email, yp_verified, i64::from(has_avatar), yp_avatar, i64::from(has_banner), yp_banner, member_id, yp_id],
    )?;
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
    let user = require_permission(&state.pool, &state.config, &headers, "member.manage")?;
    require_csrf(&headers, &user)?;

    let mut payload = serde_json::Map::new();
    if let Some(e) = input.email.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        if !e.contains('@') || e.len() > 254 {
            return Err(ApiError::BadRequest("请填写有效的邮箱地址。".into()));
        }
        payload.insert("email".into(), json!(e));
    }
    if let Some(u) = input.username.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        if u.chars().count() > 40 {
            return Err(ApiError::BadRequest("用户名长度不能超过 40 个字符。".into()));
        }
        payload.insert("username".into(), json!(u));
    }
    if let Some(n) = input.nickname.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        if n.chars().count() > 20 {
            return Err(ApiError::BadRequest("昵称长度应为 1 至 20 个字符。".into()));
        }
        payload.insert("nickname".into(), json!(n));
    }
    if let Some(p) = input.password.as_deref().filter(|s| !s.is_empty()) {
        validate_password(p)?;
        payload.insert("password".into(), json!(p));
    }
    if let Some(v) = input.email_verified {
        payload.insert("email_verified".into(), json!(v));
    }
    if let Some(a) = input.avatar_url.as_deref().map(str::trim) {
        if !a.is_empty() && (a.len() > 800 || !(a.starts_with('/') || a.starts_with("https://") || a.starts_with("http://"))) {
            return Err(ApiError::BadRequest("头像地址无效。".into()));
        }
        payload.insert("avatar_url".into(), json!(a));
    }
    if let Some(b) = input.banner_url.as_deref().map(str::trim) {
        if !b.is_empty() && (b.len() > 800 || !(b.starts_with('/') || b.starts_with("https://") || b.starts_with("http://"))) {
            return Err(ApiError::BadRequest("头图地址无效。".into()));
        }
        payload.insert("banner_url".into(), json!(b));
    }

    let path = format!("/api/pool-admin/users/{}", percent_encode(yunopass_id.trim()));
    let updated = yunopass_pool_admin_request(
        &state,
        reqwest::Method::PUT,
        &path,
        Some(Value::Object(payload)),
    )
    .await?;

    // 同步 YunoPass 返回的最新资料到本地绑定的成员记录
    sync_single_member_from_yunopass_json(&state.pool, yunopass_id.trim(), &updated)?;

    Ok(Json(updated))
}

async fn admin_yunopass_delete_user(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(yunopass_id): AxumPath<String>,
) -> ApiResult<Json<Value>> {
    let user = require_permission(&state.pool, &state.config, &headers, "member.manage")?;
    require_csrf(&headers, &user)?;

    let path = format!("/api/pool-admin/users/{}", percent_encode(yunopass_id.trim()));
    yunopass_pool_admin_request(&state, reqwest::Method::DELETE, &path, None).await?;

    // 仅解绑本地成员，保留 YMTV 作品、活动等历史记录
    state.pool.lock().execute(
        "UPDATE members
         SET yunopass_id = NULL, yunopass_uid = NULL, email_verified = 0
         WHERE yunopass_id = ?",
        params![yunopass_id.trim()],
    )?;

    Ok(Json(json!({ "ok": true })))
}

async fn update_member_profile_admin(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(member_id): AxumPath<String>,
    Json(input): Json<AdminMemberPatch>,
) -> ApiResult<Json<Value>> {
    let user = require_permission(&state.pool, &state.config, &headers, "member.manage")?;
    require_csrf(&headers, &user)?;

    let exists: Option<(String,)> = state.pool.lock().query_row(
        "SELECT id FROM members WHERE id = ?",
        params![&member_id],
        |row| Ok((row.get(0)?,)),
    ).optional()?;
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
            state.pool.lock().query_row(
        "SELECT id FROM members WHERE student_id = ? AND id != ?",
        params![sid, &member_id],
        |row| Ok((row.get(0)?,)),
    ).optional()?;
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

    state.pool.lock().execute(
        "UPDATE members
         SET name = COALESCE(?, name),
             student_id = COALESCE(?, student_id),
             cohort = COALESCE(?, cohort),
             direction = COALESCE(?, direction),
             bio = COALESCE(?, bio)
         WHERE id = ?",
        params![input.name.as_deref().map(str::trim).filter(|s| !s.is_empty()), input.student_id.as_deref().map(str::trim).filter(|s| !s.is_empty()), input.cohort, input.direction.as_deref().map(str::trim).filter(|s| !s.is_empty()), input.bio.as_deref().map(str::trim), &member_id],
    )
    .map_err(|error| {
        if is_unique_violation(&error) {
            ApiError::Conflict("该学籍号已被其他成员使用。".into())
        } else {
            ApiError::from(error)
        }
    })?;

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

fn is_valid_board(state: &AppState, board: &str) -> bool {
    state.config.get_forum().boards.iter().any(|item| item.name == board)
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
                const MAX_REGISTER_AVATAR_BYTES: usize = 2 * 1024 * 1024;
                let mut field = field;
                let mut bytes: Vec<u8> = Vec::new();
                while let Some(chunk) = field
                    .chunk()
                    .await
                    .map_err(|e| ApiError::BadRequest(e.to_string()))?
                {
                    if bytes.len().saturating_add(chunk.len()) > MAX_REGISTER_AVATAR_BYTES {
                        return Err(ApiError::BadRequest("注册头像不能超过 2 MB。".into()));
                    }
                    bytes.extend_from_slice(&chunk);
                }
                if bytes.is_empty() {
                    continue;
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
    validate_password(&input.password)?;
    if !valid_position(&input.position) {
        return Err(ApiError::BadRequest("岗位不在允许范围内。".into()));
    }
    if !(2001..=2101).contains(&input.cohort) {
        return Err(ApiError::BadRequest("届数不在允许范围内。".into()));
    }

    let reg_settings = state.config.get_registration();
    if reg_settings.mode == "invite" {
        let provided = input.invite_code.as_deref().unwrap_or("").trim();
        if !reg_settings.matches_invite_code(provided) {
            return Err(ApiError::BadRequest("入台邀请码不正确，请向台长或指导老师获取。".into()));
        }
    }
    let approval_status = if reg_settings.mode == "approval" {
        "pending"
    } else {
        "approved"
    };

    let existing: Option<(String,)> =
        state.pool.lock().query_row(
        "SELECT id FROM members WHERE student_id = ?",
        params![student_id],
        |row| Ok((row.get(0)?,)),
    ).optional()?;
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
        if state.r2().is_configured() {
            let key = R2Storage::build_object_key("avatars", &member_id, ext);
            state.r2().put_bytes(&key, &mime, bytes).await?;
            let url = state.r2().canonical_media_url(&key);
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
    let insert_result = state.pool.lock().execute(
        "INSERT INTO members
         (id, student_id, name, password_hash, avatar_url, cohort, direction, role, is_registered, approval_status, bio, equipment_model_ids, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, 'member', 1, ?, ?, '[]', ?)",
        params![&member_id, student_id, name, password_hash, avatar_url, input.cohort, &input.position, approval_status, "刚刚加入育明电视台，期待和大家一起记录校园。", &created_at],
    );

    if let Err(error) = insert_result {
        if let Some(avatar) = stored_avatar {
            if let Some(key) = avatar.r2_key {
                let _ = state.r2().delete_object(&key).await;
            }
            if let Some(path) = avatar.local_path {
                let _ = tokio::fs::remove_file(path).await;
            }
        }
        return Err(if is_unique_violation(&error) {
            ApiError::Conflict("该学籍号已注册，请直接登录。".into())
        } else {
            ApiError::from(error)
        });
    }

    if let Some(avatar) = stored_avatar {
        let _ = state.pool.lock().execute(
        "INSERT INTO uploads (id, member_id, filename, mime, size, media_url, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        params![Uuid::new_v4().to_string(), &member_id, avatar.original_name, avatar.mime, avatar.size as i64, avatar.url, &created_at],
    );
    }

    if approval_status == "pending" {
        return Ok(Json(json!({
            "ok": true,
            "pendingApproval": true
        }))
        .into_response());
    }

    let (token, _csrf) = create_session(&state.pool, &member_id)?;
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
    let row: Option<(String, String, String, String)> = state.pool.lock().query_row(
        "SELECT id, name, password_hash, approval_status FROM members WHERE student_id = ? AND password_hash IS NOT NULL",
        params![&student_id],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
    ).optional()?;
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
    let (token, _csrf) = create_session(&state.pool, &member_id)?;
    Ok(response_with_cookies(
        json!({ "ok": true }),
        session_cookie_headers(&token, state.secure_cookies),
    ))
}

async fn logout(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Response> {
    let user = require_auth(&state.pool, &headers)?;
    require_csrf(&headers, &user)?;
    delete_session(&state.pool, &headers)?;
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
    let user = require_auth(&state.pool, &headers)?;
    require_csrf(&headers, &user)?;
    if let Some(cohort) = input.cohort {
        if !(2001..=2101).contains(&cohort) {
            return Err(ApiError::BadRequest("届数不在允许范围内。".into()));
        }
    }
    if let Some(nickname) = &input.nickname {
        let trimmed = nickname.trim();
        if trimmed.is_empty() || trimmed.chars().count() > 20 {
            return Err(ApiError::BadRequest("昵称长度应为 1 至 20 个字符。".into()));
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
        state.pool.lock().query_row(
        "SELECT avatar_url, banner_url FROM members WHERE id = ?",
        params![&user.member_id],
        |row| Ok((row.get(0)?, row.get(1)?)),
    ).optional()?;
    let previous_avatar = old_media.as_ref().and_then(|(url, _)| url.clone());
    let previous_banner = old_media.as_ref().and_then(|(_, url)| url.clone());
    let replacing_avatar = input.avatar.is_some();
    let replacing_banner = input.banner.is_some();
    let next_avatar_flag = i64::from(replacing_avatar);
    let next_avatar_value: Option<String> = input
        .avatar
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned);
    let next_banner_flag = i64::from(replacing_banner);
    let next_banner_value: Option<String> = input
        .banner
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned);

    let next_nickname = input.nickname.as_deref().map(str::trim).map(ToOwned::to_owned);
    state.pool.lock().execute(
        "UPDATE members
         SET avatar_url = CASE WHEN ? = 1 THEN ? ELSE avatar_url END,
             banner_url = CASE WHEN ? = 1 THEN ? ELSE banner_url END,
             cohort = COALESCE(?, cohort),
             bio = COALESCE(?, bio),
             nickname = COALESCE(?, nickname)
         WHERE id = ?",
        params![next_avatar_flag, &next_avatar_value, next_banner_flag, &next_banner_value, input.cohort, &input.bio, &next_nickname, &user.member_id],
    )?;

    if replacing_avatar {
        if let Some(old_url) = previous_avatar {
            if Some(&old_url) != next_avatar_value.as_ref() {
                let _ = remove_media_if_unreferenced(&state.pool, &state.uploads_dir, &state.r2(), &old_url, &state.config.get_carousel_image_urls()).await;
            }
        }
    }
    if replacing_banner {
        if let Some(old_url) = previous_banner {
            if Some(&old_url) != next_banner_value.as_ref() {
                let _ = remove_media_if_unreferenced(&state.pool, &state.uploads_dir, &state.r2(), &old_url, &state.config.get_carousel_image_urls()).await;
            }
        }
    }

    let mut synced = false;
    if replacing_avatar || replacing_banner {
        let bound: Option<(Option<String>,)> = state.pool.lock().query_row(
        "SELECT yunopass_id FROM members WHERE id = ?",
        params![&user.member_id],
        |row| Ok((row.get(0)?,)),
    ).optional()?;
        if let Some((Some(yp_id),)) = bound {
            let yp_id = yp_id.trim();
            if !yp_id.is_empty() {
                let public_base = state.config.server.public_url.trim_end_matches('/');
                let normalize_for_yunopass = |val: &Option<String>| -> String {
                    match val.as_deref().map(str::trim) {
                        None | Some("") => String::new(),
                        Some(url) if url.starts_with('/') && !public_base.is_empty() => {
                            format!("{public_base}{url}")
                        }
                        Some(url) => url.to_string(),
                    }
                };
                let mut payload = serde_json::Map::new();
                if replacing_avatar {
                    payload.insert("avatar_url".into(), json!(normalize_for_yunopass(&next_avatar_value)));
                }
                if replacing_banner {
                    payload.insert("banner_url".into(), json!(normalize_for_yunopass(&next_banner_value)));
                }
                let path = format!("/api/pool-admin/users/{}", percent_encode(yp_id));
                match yunopass_pool_admin_request(&state, reqwest::Method::PUT, &path, Some(Value::Object(payload))).await {
                    Ok(_) => synced = true,
                    Err(err) => {
                        tracing::warn!("Failed to sync profile media update to YunoPass for {}: {}", yp_id, err);
                    }
                }
            }
        }
    }
    Ok(Json(json!({ "ok": true, "syncedToYunoPass": synced })))
}

async fn upload_profile_avatar(
    State(state): State<AppState>,
    headers: HeaderMap,
    multipart: Multipart,
) -> ApiResult<Json<Value>> {
    upload_profile_media(state, headers, multipart, "avatar", "头像", 2 * 1024 * 1024).await
}

async fn upload_profile_banner(
    State(state): State<AppState>,
    headers: HeaderMap,
    multipart: Multipart,
) -> ApiResult<Json<Value>> {
    upload_profile_media(state, headers, multipart, "banner", "头图", 3 * 1024 * 1024).await
}

async fn upload_profile_media(
    state: AppState,
    headers: HeaderMap,
    mut multipart: Multipart,
    kind: &str,
    label: &str,
    max_bytes: usize,
) -> ApiResult<Json<Value>> {
    let user = require_auth(&state.pool, &headers)?;
    require_csrf(&headers, &user)?;

    let row: Option<(Option<String>, Option<String>, Option<String>)> =
        state.pool.lock().query_row(
        "SELECT yunopass_id, avatar_url, banner_url FROM members WHERE id = ?",
        params![&user.member_id],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    ).optional()?;
    let (yunopass_id, old_avatar, old_banner) = row.unwrap_or((None, None, None));
    let old_url = if kind == "banner" { old_banner } else { old_avatar };

    let mut uploaded: Option<(String, String, Vec<u8>)> = None;
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| ApiError::BadRequest(e.to_string()))?
    {
        let name = field.name().unwrap_or("").to_string();
        if matches!(name.as_str(), "file" | "avatar" | "banner") {
            let original_name = field.file_name().unwrap_or(kind).to_string();
            let content_type = field
                .content_type()
                .unwrap_or("")
                .split(';')
                .next()
                .unwrap_or("")
                .trim()
                .to_ascii_lowercase();
            if !matches!(content_type.as_str(), "image/webp" | "image/jpeg" | "image/png" | "image/gif") {
                return Err(ApiError::BadRequest(format!("{label}仅支持 WebP、JPG、PNG 或 GIF 图片。")));
            }
            let mut field = field;
            let mut bytes: Vec<u8> = Vec::new();
            while let Some(chunk) = field
                .chunk()
                .await
                .map_err(|e| ApiError::BadRequest(e.to_string()))?
            {
                if bytes.len().saturating_add(chunk.len()) > max_bytes {
                    return Err(ApiError::BadRequest(format!("{label}不能超过 {} MB。", max_bytes / 1024 / 1024)));
                }
                bytes.extend_from_slice(&chunk);
            }
            if bytes.is_empty() {
                continue;
            }
            if !validate_media_magic(&content_type, &bytes) {
                return Err(ApiError::BadRequest(format!("{label}文件内容与格式不匹配。")));
            }
            uploaded = Some((original_name, content_type, bytes));
            break;
        }
    }

    let Some((original_name, content_type, bytes)) = uploaded else {
        return Err(ApiError::BadRequest(format!("未收到{label}文件数据。")));
    };

    let mut synced = false;
    let media_url = if let Some(yp_id) = yunopass_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let (base_url, client_id, client_secret) = require_yunopass_pool_admin(&state)?;
        let part = reqwest::multipart::Part::bytes(bytes)
            .file_name(original_name)
            .mime_str(&content_type)
            .map_err(|e| ApiError::BadRequest(format!("构造上传请求失败：{e}")))?;
        let form = reqwest::multipart::Form::new().part("file", part);
        let url = format!("{base_url}/api/pool-admin/users/{}/{kind}", percent_encode(yp_id));
        let client = shared_http_client()?;
        let resp = client
            .post(&url)
            .header("X-Client-Id", &client_id)
            .bearer_auth(&client_secret)
            .multipart(form)
            .send()
            .await
            .map_err(|e| ApiError::BadRequest(format!("无法连接 YunoPass 上传{label}：{e}")))?;
        let status = resp.status();
        let envelope: Option<YunoPassApiEnvelope<String>> = resp.json().await.ok();
        if !status.is_success() {
            let msg = envelope
                .as_ref()
                .map(|e| e.message.clone())
                .filter(|m| !m.is_empty())
                .unwrap_or_else(|| format!("YunoPass {label}上传失败（HTTP {}）。", status.as_u16()));
            return Err(ApiError::BadRequest(msg));
        }
        let envelope = envelope
            .ok_or_else(|| ApiError::Internal(format!("解析 YunoPass {label}上传响应失败。")))?;
        if envelope.code != 0 && envelope.code != 200 {
            return Err(ApiError::BadRequest(if envelope.message.is_empty() {
                format!("YunoPass {label}上传失败。")
            } else {
                envelope.message
            }));
        }
        synced = true;
        envelope
            .data
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| ApiError::Internal(format!("YunoPass 未返回{label}地址。")))?
    } else {
        let ext = extension_for_mime(&content_type).unwrap_or("webp");
        if state.r2().is_configured() {
            let folder = if kind == "banner" { "banners" } else { "avatars" };
            let key = R2Storage::build_object_key(folder, &user.member_id, ext);
            state.r2().put_bytes(&key, &content_type, bytes).await?;
            state.r2().canonical_media_url(&key)
        } else {
            let member_dir = state.uploads_dir.join(&user.member_id);
            tokio::fs::create_dir_all(&member_dir).await?;
            let filename = format!("{}.{}", Uuid::new_v4(), ext);
            let path = member_dir.join(&filename);
            tokio::fs::write(&path, &bytes).await?;
            format!("/media/{}/{}", user.member_id, filename)
        }
    };

    let column_sql = if kind == "banner" {
        "UPDATE members SET banner_url = ? WHERE id = ?"
    } else {
        "UPDATE members SET avatar_url = ? WHERE id = ?"
    };
    state.pool.lock().execute(
        column_sql,
        params![&media_url, &user.member_id],
    )?;

    if let Some(prev) = old_url {
        if prev != media_url && (prev.starts_with("/media/") || prev.starts_with("/api/media/")) {
            let _ = remove_media_if_unreferenced(&state.pool, &state.uploads_dir, &state.r2(), &prev, &state.config.get_carousel_image_urls()).await;
        }
    }

    Ok(Json(json!({ "url": media_url, "syncedToYunoPass": synced })))
}

async fn change_password(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<ChangePasswordInput>,
) -> ApiResult<Json<Value>> {
    let user = require_auth(&state.pool, &headers)?;
    require_csrf(&headers, &user)?;
    validate_password(&input.new_password)?;
    let row: Option<(Option<String>,)> =
        state.pool.lock().query_row(
        "SELECT password_hash FROM members WHERE id = ?",
        params![&user.member_id],
        |row| Ok((row.get(0)?,)),
    ).optional()?;
    let Some((Some(current_hash),)) = row else {
        return Err(ApiError::BadRequest("当前账号不支持修改密码。".into()));
    };
    if !verify_password(&input.current_password, &current_hash) {
        return Err(ApiError::BadRequest("原密码不正确。".into()));
    }
    let next_hash = hash_password(&input.new_password)?;
    state.pool.lock().execute(
        "UPDATE members SET password_hash = ? WHERE id = ?",
        params![next_hash, &user.member_id],
    )?;
    Ok(Json(json!({ "ok": true })))
}

async fn update_profile_equipment(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<ProfileEquipmentInput>,
) -> ApiResult<Json<Value>> {
    let user = require_permission(&state.pool, &state.config, &headers, "equipment.manage_own")?;
    require_csrf(&headers, &user)?;
    let unique: Vec<String> = input
        .model_ids
        .into_iter()
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    state.pool.lock().execute(
        "UPDATE members SET equipment_model_ids = ? WHERE id = ?",
        params![serde_json::to_string(&unique).unwrap_or_else(|_| "[]".into()), &user.member_id],
    )?;
    Ok(Json(json!({ "ok": true })))
}

async fn get_member_profile(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(member_id): AxumPath<String>,
) -> ApiResult<Json<PublicMemberProfileDto>> {
    let auth = current_auth(&state.read_pool, &headers)?;
    let profile = load_public_member_profile(&state.read_pool, auth.as_ref(), &member_id)?
        .ok_or_else(|| ApiError::NotFound("成员不存在。".into()))?;
    Ok(Json(profile))
}

async fn list_notes(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<NotesQuery>,
) -> ApiResult<Json<PaginatedNotesDto>> {
    let auth = current_auth(&state.read_pool, &headers)?;
    Ok(Json(
        load_notes_page(&state.read_pool, auth.as_ref(), &query)?,
    ))
}

async fn get_note(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(note_id): AxumPath<String>,
) -> ApiResult<Json<NoteDetailDto>> {
    let auth = current_auth(&state.read_pool, &headers)?;
    let mut note = load_note_detail(&state.read_pool, auth.as_ref(), &note_id, false)?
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
    let user = require_permission(&state.pool, &state.config, &headers, "note.create")?;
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
    if !is_valid_board(&state, board) {
        return Err(ApiError::BadRequest("所选板块不正确。".into()));
    }
    if board == "公告与版规" && !has_permission(&state.config, &user, "note.manage_all") {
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
        if urls.iter().any(|u| u.len() > 800 || !is_allowed_media_url(&state, u)) {
            return Err(ApiError::BadRequest("作品图片地址无效。".into()));
        }
        let first = urls[0].clone();
        let poster_val = if input.poster.trim().is_empty() {
            first.clone()
        } else {
            let trimmed_poster = input.poster.trim();
            if trimmed_poster.len() > 800 || !is_allowed_media_url(&state, trimmed_poster) {
                return Err(ApiError::BadRequest("封面图片地址无效。".into()));
            }
            trimmed_poster.to_string()
        };
        let serialized = serde_json::to_string(&urls).unwrap_or_else(|_| "[]".to_string());
        (first, poster_val, serialized)
    } else {
        let trimmed_src = input.media_src.trim();
        let trimmed_poster = input.poster.trim();
        if trimmed_src.is_empty() || trimmed_poster.is_empty() {
            return Err(ApiError::BadRequest(if input.media_type == "live" {
                "实况照片需要同时提供封面照片与动态短视频。".into()
            } else {
                "请先上传作品文件。".into()
            }));
        }
        if trimmed_src.len() > 800 || !is_allowed_media_url(&state, trimmed_src) {
            return Err(ApiError::BadRequest("作品文件地址无效。".into()));
        }
        if trimmed_poster.len() > 800 || !is_allowed_media_url(&state, trimmed_poster) {
            return Err(ApiError::BadRequest("封面图片地址无效。".into()));
        }
        (
            trimmed_src.to_string(),
            trimmed_poster.to_string(),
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
            state.pool.lock().query_row(
        "SELECT id FROM activities WHERE id = ?",
        params![aid],
        |row| Ok((row.get(0)?,)),
    ).optional()?;
        if exists.is_none() {
            return Err(ApiError::BadRequest("关联活动不存在。".into()));
        }
    }

    let id = new_id("note");
    let now = now_iso();
    let mut __tx_conn = state.pool.lock();
    let transaction = __tx_conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    transaction.execute(
        "INSERT INTO notes
         (id, title, excerpt, content, board, category, media_type, media_url, media_urls, poster_url, author_id, published_at, last_reply_at, activity_id, external_video_url, is_public)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        params![&id, title, excerpt(content), content, board, input.category.trim(), &input.media_type, &media_src, &media_urls_json, &poster, &user.member_id, &now, &now, &activity_id, &external_video_url, i64::from(input.is_public)],
    )?;

    // Auto-subscribe author to discussion notifications
    transaction.execute(
        "INSERT OR IGNORE INTO note_subscriptions (note_id, member_id, created_at) VALUES (?, ?, ?)",
        params![&id, &user.member_id, &now],
    )?;

    transaction.commit()?;
    Ok(Json(json!({ "id": id })))
}

async fn update_note(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(note_id): AxumPath<String>,
    Json(input): Json<NotePatch>,
) -> ApiResult<Json<Value>> {
    let user = require_auth(&state.pool, &headers)?;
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
        i64,
    );
    let row: Option<NoteEditRow> = state.pool.lock().query_row(
        "SELECT author_id, title, board, category, content, activity_id, external_video_url, media_type, is_public
             FROM notes WHERE id = ?",
        params![&note_id],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?, row.get(5)?, row.get(6)?, row.get(7)?, row.get(8)?)),
    ).optional()?;
    let Some((author_id, title, board, category, content, activity_id, external_video_url, media_type_for_title, is_public)) = row
    else {
        return Err(ApiError::NotFound("笔记不存在。".into()));
    };
    if author_id != user.member_id {
        return Err(ApiError::Forbidden);
    }
    let can_manage_all = has_permission(&state.config, &user, "note.manage_all");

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
    if !is_valid_board(&state, &next_board) {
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
            state.pool.lock().query_row(
        "SELECT id FROM activities WHERE id = ?",
        params![aid],
        |row| Ok((row.get(0)?,)),
    ).optional()?;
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

    let next_is_public = input.is_public.map(i64::from).unwrap_or(is_public);
    state.pool.lock().execute(
        "UPDATE notes
         SET title = ?, excerpt = ?, board = ?, category = ?, content = ?, activity_id = ?, external_video_url = ?, is_public = ?
         WHERE id = ?",
        params![&next_title, excerpt(&next_content), &next_board, &next_category, &next_content, &next_activity_id, &next_external_url, next_is_public, &note_id],
    )?;

    Ok(Json(json!({ "ok": true })))
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProfilePinnedNoteInput {
    note_id: Option<String>,
}

async fn apply_staff(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<StaffApplicationInput>,
) -> ApiResult<Json<Value>> {
    let user = require_auth(&state.pool, &headers)?;
    require_csrf(&headers, &user)?;
    if user.role == "member" || user.role == "super_admin" {
        return Err(ApiError::Conflict("你已经是正式台员，无需重复申请。".into()));
    }

    let student_id = input.student_id.trim();
    let real_name = input.name.trim();
    let position = input.position.trim();

    if student_id.len() != 7 || !student_id.chars().all(|ch| ch.is_ascii_digit()) {
        return Err(ApiError::BadRequest("请填写 7 位数字学籍号。".into()));
    }
    if real_name.is_empty() || real_name.chars().count() > 20 {
        return Err(ApiError::BadRequest("真实姓名长度应为 1 至 20 个字符。".into()));
    }
    if !(2001..=2101).contains(&input.cohort) {
        return Err(ApiError::BadRequest("届数不在允许范围内。".into()));
    }
    if !valid_position(position) {
        return Err(ApiError::BadRequest("岗位不在允许范围内。".into()));
    }

    let sid_taken: Option<(String,)> =
        state.pool.lock().query_row(
        "SELECT id FROM members WHERE student_id = ? AND id != ?",
        params![student_id, &user.member_id],
        |row| Ok((row.get(0)?,)),
    ).optional()?;
    if sid_taken.is_some() {
        return Err(ApiError::Conflict("该学籍号已被其他成员使用。".into()));
    }

    let reg_settings = state.config.get_registration();
    let provided_code = input.invite_code.as_deref().unwrap_or("").trim();
    let (next_role, next_status) = if !provided_code.is_empty() {
        if reg_settings.matches_invite_code(provided_code) {
            ("member", "approved")
        } else {
            return Err(ApiError::BadRequest("入台邀请码不正确，若无邀请码请留空进入审核。".into()));
        }
    } else {
        ("guest", "pending")
    };

    state.pool.lock().execute(
        "UPDATE members
         SET student_id = ?, name = ?, cohort = ?, direction = ?,
             role = CASE WHEN role = 'super_admin' THEN 'super_admin' ELSE ? END,
             staff_application_status = ?
         WHERE id = ?",
        params![student_id, real_name, input.cohort, position, next_role, next_status, &user.member_id],
    )
    .map_err(|error| {
        if is_unique_violation(&error) {
            ApiError::Conflict("该学籍号已被其他成员使用。".into())
        } else {
            ApiError::from(error)
        }
    })?;

    Ok(Json(json!({
        "ok": true,
        "role": next_role,
        "staffApplicationStatus": next_status
    })))
}

async fn complete_onboarding(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<OnboardingProfileInput>,
) -> ApiResult<Json<Value>> {
    let user = require_auth(&state.pool, &headers)?;
    require_csrf(&headers, &user)?;

    let nickname = input.nickname.as_deref().map(str::trim).unwrap_or("");
    if nickname.is_empty() || nickname.chars().count() > 20 {
        return Err(ApiError::BadRequest("昵称长度应为 1 至 20 个字符。".into()));
    }

    let clean_sid = if let Some(raw_sid) = input.student_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        if raw_sid.len() != 7 || !raw_sid.chars().all(|ch| ch.is_ascii_digit()) {
            return Err(ApiError::BadRequest("学籍号应为 7 位数字。".into()));
        }
        let taken: Option<(String,)> =
            state.pool.lock().query_row(
        "SELECT id FROM members WHERE student_id = ? AND id != ?",
        params![raw_sid, &user.member_id],
        |row| Ok((row.get(0)?,)),
    ).optional()?;
        if taken.is_some() {
            return Err(ApiError::Conflict("该学籍号已被其他成员使用。".into()));
        }
        Some(raw_sid.to_string())
    } else {
        None
    };

    state.pool.lock().execute(
        "UPDATE members
         SET nickname = ?,
             student_id = COALESCE(?, student_id),
             profile_reviewed = 1
         WHERE id = ?",
        params![nickname, &clean_sid, &user.member_id],
    )
    .map_err(|error| {
        if is_unique_violation(&error) {
            ApiError::Conflict("该学籍号已被其他成员使用。".into())
        } else {
            ApiError::from(error)
        }
    })?;

    Ok(Json(json!({ "ok": true })))
}

#[derive(serde::Deserialize)]
struct UserPreferencesInput {
    preferences: Value,
}

async fn get_preferences(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    let user = require_auth(&state.read_pool, &headers)?;
    let row: Option<(String, String)> = state
        .read_pool
        .lock()
        .query_row(
            "SELECT preferences_json, updated_at FROM user_preferences WHERE member_id = ?",
            params![&user.member_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    match row {
        Some((raw, updated_at)) => {
            let parsed: Value = serde_json::from_str(&raw).unwrap_or_else(|_| json!({}));
            let prefs = if parsed.is_object() { parsed } else { json!({}) };
            Ok(Json(json!({ "preferences": prefs, "updatedAt": updated_at })))
        }
        None => Ok(Json(json!({ "preferences": {}, "updatedAt": Value::Null }))),
    }
}

async fn update_preferences(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<UserPreferencesInput>,
) -> ApiResult<Json<Value>> {
    let user = require_auth(&state.pool, &headers)?;
    require_csrf(&headers, &user)?;
    let Some(incoming) = input.preferences.as_object() else {
        return Err(ApiError::BadRequest("偏好设置格式不正确，应为 JSON 对象。".into()));
    };
    const MAX_PREFERENCES_BYTES: usize = 64 * 1024;
    let now = now_iso();
    let mut conn = state.pool.lock();
    let transaction = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let existing_raw: Option<(String,)> = transaction
        .query_row(
            "SELECT preferences_json FROM user_preferences WHERE member_id = ?",
            params![&user.member_id],
            |row| Ok((row.get(0)?,)),
        )
        .optional()?;
    let mut merged = existing_raw
        .and_then(|(raw,)| serde_json::from_str::<serde_json::Map<String, Value>>(&raw).ok())
        .unwrap_or_default();
    for (key, value) in incoming {
        let trimmed = key.trim();
        if trimmed.is_empty() || trimmed.len() > 64 {
            return Err(ApiError::BadRequest("偏好设置键名无效。".into()));
        }
        if value.is_null() {
            merged.remove(trimmed);
        } else {
            merged.insert(trimmed.to_string(), value.clone());
        }
    }
    let serialized = serde_json::to_string(&merged)
        .map_err(|e| ApiError::Internal(format!("序列化偏好设置失败：{e}")))?;
    if serialized.len() > MAX_PREFERENCES_BYTES {
        return Err(ApiError::BadRequest("偏好设置数据过大（上限 64 KB）。".into()));
    }
    transaction.execute(
        "INSERT INTO user_preferences (member_id, preferences_json, updated_at)
         VALUES (?, ?, ?)
         ON CONFLICT(member_id) DO UPDATE SET preferences_json = excluded.preferences_json, updated_at = excluded.updated_at",
        params![&user.member_id, &serialized, &now],
    )?;
    transaction.commit()?;
    Ok(Json(json!({
        "ok": true,
        "preferences": Value::Object(merged),
        "updatedAt": now
    })))
}

async fn set_profile_pinned_note(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<ProfilePinnedNoteInput>,
) -> ApiResult<Json<Value>> {
    let user = require_auth(&state.pool, &headers)?;
    require_csrf(&headers, &user)?;
    let target_id = input
        .note_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    if let Some(note_id) = target_id {
        let mut __tx_conn = state.pool.lock();
    let transaction = __tx_conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let row: Option<(String,)> = transaction.query_row(
        "SELECT author_id FROM notes WHERE id = ?",
        params![note_id],
        |row| Ok((row.get(0)?,)),
    ).optional()?;
        let Some((author_id,)) = row else {
            return Err(ApiError::NotFound("帖子不存在。".into()));
        };
        if author_id != user.member_id {
            return Err(ApiError::Forbidden);
        }
        transaction.execute(
        "UPDATE notes SET is_pinned = 0 WHERE author_id = ?",
        params![&user.member_id],
    )?;
        transaction.execute(
        "UPDATE notes SET is_pinned = 1 WHERE id = ? AND author_id = ?",
        params![note_id, &user.member_id],
    )?;
        transaction.commit()?;
        return Ok(Json(json!({ "ok": true, "pinnedNoteId": note_id })));
    }

    state.pool.lock().execute(
        "UPDATE notes SET is_pinned = 0 WHERE author_id = ?",
        params![&user.member_id],
    )?;
    Ok(Json(json!({ "ok": true, "pinnedNoteId": null })))
}

async fn delete_note(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(note_id): AxumPath<String>,
) -> ApiResult<Json<Value>> {
    let user = require_auth(&state.pool, &headers)?;
    require_csrf(&headers, &user)?;
    let row: Option<(String, String, String, String)> =
        state.pool.lock().query_row(
        "SELECT author_id, media_url, media_urls, poster_url FROM notes WHERE id = ?",
        params![&note_id],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
    ).optional()?;
    let Some((author_id, media_url, media_urls_raw, poster_url)) = row else {
        return Err(ApiError::NotFound("笔记不存在。".into()));
    };
    if author_id != user.member_id {
        return Err(ApiError::Forbidden);
    }

    let comment_images: Vec<(String,)> = { let __conn = state.pool.lock(); let mut __stmt = __conn.prepare("SELECT image_url FROM note_comments WHERE note_id = ? AND image_url IS NOT NULL",)?; let __rows = __stmt.query_map(params![&note_id], |row| Ok((row.get(0)?,)))?; __rows.collect::<Result<Vec<_>, rusqlite::Error>>() }?;

    state.pool.lock().execute(
        "DELETE FROM notes WHERE id = ?",
        params![&note_id],
    )?;

    let _ = remove_media_if_unreferenced(&state.pool, &state.uploads_dir, &state.r2(), &media_url, &state.config.get_carousel_image_urls()).await;
    let _ = remove_media_if_unreferenced(&state.pool, &state.uploads_dir, &state.r2(), &poster_url, &state.config.get_carousel_image_urls()).await;
    if let Ok(extra_urls) = serde_json::from_str::<Vec<String>>(&media_urls_raw) {
        for url in extra_urls {
            let _ = remove_media_if_unreferenced(&state.pool, &state.uploads_dir, &state.r2(), &url, &state.config.get_carousel_image_urls()).await;
        }
    }
    for (img,) in comment_images {
        let _ = remove_media_if_unreferenced(&state.pool, &state.uploads_dir, &state.r2(), &img, &state.config.get_carousel_image_urls()).await;
    }

    Ok(Json(json!({ "ok": true })))
}

fn is_unique_violation(error: &rusqlite::Error) -> bool {
    match error {
        rusqlite::Error::SqliteFailure(err, msg) => {
            err.extended_code == rusqlite::ffi::SQLITE_CONSTRAINT_UNIQUE
                || err.extended_code == rusqlite::ffi::SQLITE_CONSTRAINT_PRIMARYKEY
                || (err.code == rusqlite::ErrorCode::ConstraintViolation
                    && msg.as_deref().is_some_and(|m| m.contains("UNIQUE")))
        }
        _ => false,
    }
}

fn insert_notification(
    transaction: &rusqlite::Transaction<'_>,
    recipient_id: &str,
    actor_id: &str,
    kind: &str,
    note_id: Option<&str>,
    comment_id: Option<&str>,
    activity_id: Option<&str>,
) -> Result<(), rusqlite::Error> {
    if recipient_id == actor_id {
        return Ok(());
    }
    transaction.execute(
        "INSERT INTO notifications
         (id, recipient_id, actor_id, type, note_id, comment_id, activity_id, is_read, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, 0, ?)",
        params![new_id("notification"), recipient_id, actor_id, kind, note_id, comment_id, activity_id, now_iso()],
    )?;
    Ok(())
}

async fn toggle_like(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(note_id): AxumPath<String>,
) -> ApiResult<Json<Value>> {
    let user = require_auth(&state.pool, &headers)?;
    require_csrf(&headers, &user)?;
    let mut __tx_conn = state.pool.lock();
    let transaction = __tx_conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let note: Option<(String, i64)> =
        transaction.query_row(
        "SELECT author_id, is_public FROM notes WHERE id = ?",
        params![&note_id],
        |row| Ok((row.get(0)?, row.get(1)?)),
    ).optional()?;
    let Some((author_id, is_public)) = note else {
        return Err(ApiError::NotFound("笔记不存在。".into()));
    };
    if is_public == 0 && user.role == "guest" {
        return Err(ApiError::Forbidden);
    }
    let existing: Option<(String,)> = transaction.query_row(
        "SELECT member_id FROM note_likes WHERE note_id = ? AND member_id = ?",
        params![&note_id, &user.member_id],
        |row| Ok((row.get(0)?,)),
    ).optional()?;

    let liked = if existing.is_some() {
        transaction.execute(
        "DELETE FROM note_likes WHERE note_id = ? AND member_id = ?",
        params![&note_id, &user.member_id],
    )?;
        transaction.execute(
        "DELETE FROM notifications
             WHERE note_id = ? AND actor_id = ? AND type = 'like' AND is_read = 0",
        params![&note_id, &user.member_id],
    )?;
        false
    } else {
        transaction.execute(
        "INSERT INTO note_likes (note_id, member_id, created_at) VALUES (?, ?, ?)",
        params![&note_id, &user.member_id, now_iso()],
    )?;
        // Only notify the post author to avoid spamming every past liker/commenter
        if author_id != user.member_id {
            insert_notification(
                &transaction,
                &author_id,
                &user.member_id,
                "like",
                Some(&note_id),
                None,
                None,
            )?;
        }
        true
    };
    transaction.commit()?;
    Ok(Json(json!({ "ok": true, "liked": liked })))
}

async fn toggle_bookmark(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(note_id): AxumPath<String>,
) -> ApiResult<Json<Value>> {
    let user = require_auth(&state.pool, &headers)?;
    require_csrf(&headers, &user)?;
    let mut __tx_conn = state.pool.lock();
    let transaction = __tx_conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let note: Option<(i64,)> = transaction.query_row(
        "SELECT is_public FROM notes WHERE id = ?",
        params![&note_id],
        |row| Ok((row.get(0)?,)),
    ).optional()?;
    let Some((is_public,)) = note else {
        return Err(ApiError::NotFound("笔记不存在。".into()));
    };
    if is_public == 0 && user.role == "guest" {
        return Err(ApiError::Forbidden);
    }
    let existing: Option<(String,)> = transaction.query_row(
        "SELECT member_id FROM note_bookmarks WHERE note_id = ? AND member_id = ?",
        params![&note_id, &user.member_id],
        |row| Ok((row.get(0)?,)),
    ).optional()?;
    let bookmarked = if existing.is_some() {
        transaction.execute(
        "DELETE FROM note_bookmarks WHERE note_id = ? AND member_id = ?",
        params![&note_id, &user.member_id],
    )?;
        false
    } else {
        transaction.execute(
        "INSERT INTO note_bookmarks (note_id, member_id, created_at) VALUES (?, ?, ?)",
        params![&note_id, &user.member_id, now_iso()],
    )?;
        true
    };
    transaction.commit()?;
    Ok(Json(json!({ "ok": true, "bookmarked": bookmarked })))
}

async fn toggle_subscribe(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(note_id): AxumPath<String>,
) -> ApiResult<Json<Value>> {
    let user = require_auth(&state.pool, &headers)?;
    require_csrf(&headers, &user)?;
    let mut __tx_conn = state.pool.lock();
    let transaction = __tx_conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let note: Option<(i64,)> = transaction.query_row(
        "SELECT is_public FROM notes WHERE id = ?",
        params![&note_id],
        |row| Ok((row.get(0)?,)),
    ).optional()?;
    let Some((is_public,)) = note else {
        return Err(ApiError::NotFound("笔记不存在。".into()));
    };
    if is_public == 0 && user.role == "guest" {
        return Err(ApiError::Forbidden);
    }
    let existing: Option<(String,)> = transaction.query_row(
        "SELECT member_id FROM note_subscriptions WHERE note_id = ? AND member_id = ?",
        params![&note_id, &user.member_id],
        |row| Ok((row.get(0)?,)),
    ).optional()?;
    let subscribed = if existing.is_some() {
        transaction.execute(
        "DELETE FROM note_subscriptions WHERE note_id = ? AND member_id = ?",
        params![&note_id, &user.member_id],
    )?;
        false
    } else {
        transaction.execute(
        "INSERT INTO note_subscriptions (note_id, member_id, created_at) VALUES (?, ?, ?)",
        params![&note_id, &user.member_id, now_iso()],
    )?;
        true
    };
    transaction.commit()?;
    Ok(Json(json!({ "ok": true, "subscribed": subscribed })))
}

async fn add_comment(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(note_id): AxumPath<String>,
    Json(input): Json<CommentInput>,
) -> ApiResult<Json<Value>> {
    let user = require_permission(&state.pool, &state.config, &headers, "comment.create")?;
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

    let mut __tx_conn = state.pool.lock();
    let transaction = __tx_conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let note: Option<(String, i64, i64)> =
        transaction.query_row(
        "SELECT author_id, is_public, is_locked FROM notes WHERE id = ?",
        params![&note_id],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    ).optional()?;
    let Some((author_id, is_public, is_locked)) = note else {
        return Err(ApiError::NotFound("笔记不存在。".into()));
    };
    if is_public == 0 && user.role == "guest" {
        return Err(ApiError::Forbidden);
    }
    if is_locked != 0 && !has_permission(&state.config, &user, "note.manage_all") {
        return Err(ApiError::Forbidden);
    }

    let parent_author: Option<String> = if let Some(parent_id) = &input.reply_to_id {
        let parent: Option<(String,)> = transaction.query_row(
        "SELECT author_id FROM note_comments WHERE id = ? AND note_id = ?",
        params![parent_id, &note_id],
        |row| Ok((row.get(0)?,)),
    ).optional()?;
        let Some((parent_author,)) = parent else {
            return Err(ApiError::BadRequest("回复的评论不存在。".into()));
        };
        Some(parent_author)
    } else {
        None
    };

    let comment_id = new_id("comment");
    let now = now_iso();
    transaction.execute(
        "INSERT INTO note_comments (id, note_id, author_id, content, image_url, reply_to_id, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?)",
        params![&comment_id, &note_id, &user.member_id, content, &image_url, &input.reply_to_id, &now],
    )?;

    transaction.execute(
        "UPDATE notes SET last_reply_at = ? WHERE id = ?",
        params![&now, &note_id],
    )?;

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
    let subscribers: Vec<(String,)> = { let __conn = &transaction; let mut __stmt = __conn.prepare("SELECT member_id FROM note_subscriptions WHERE note_id = ?",)?; let __rows = __stmt.query_map(params![&note_id], |row| Ok((row.get(0)?,)))?; __rows.collect::<Result<Vec<_>, rusqlite::Error>>() }?;
    for (member_id,) in subscribers {
        if member_id != user.member_id && !recipients.contains_key(&member_id) {
            recipients.insert(member_id, "comment");
        }
    }

    for (recipient, kind) in recipients {
        insert_notification(
            &transaction,
            &recipient,
            &user.member_id,
            kind,
            Some(&note_id),
            Some(&comment_id),
            None,
        )?;
    }
    transaction.commit()?;
    Ok(Json(json!({ "id": comment_id })))
}

async fn delete_comment(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath((note_id, comment_id)): AxumPath<(String, String)>,
) -> ApiResult<Json<Value>> {
    let user = require_auth(&state.pool, &headers)?;
    require_csrf(&headers, &user)?;
    let row: Option<(String, Option<String>)> = state.pool.lock().query_row(
        "SELECT author_id, image_url FROM note_comments WHERE id = ? AND note_id = ?",
        params![&comment_id, &note_id],
        |row| Ok((row.get(0)?, row.get(1)?)),
    ).optional()?;
    let Some((author_id, image_url)) = row else {
        return Err(ApiError::NotFound("评论不存在。".into()));
    };
    if author_id != user.member_id {
        return Err(ApiError::Forbidden);
    }
    state.pool.lock().execute(
        "DELETE FROM note_comments WHERE id = ?",
        params![&comment_id],
    )?;
    if let Some(img) = image_url {
        let _ = remove_media_if_unreferenced(&state.pool, &state.uploads_dir, &state.r2(), &img, &state.config.get_carousel_image_urls()).await;
    }
    Ok(Json(json!({ "ok": true })))
}

async fn toggle_comment_like(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath((note_id, comment_id)): AxumPath<(String, String)>,
) -> ApiResult<Json<Value>> {
    let user = require_auth(&state.pool, &headers)?;
    require_csrf(&headers, &user)?;
    let mut __tx_conn = state.pool.lock();
    let transaction = __tx_conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let found: Option<(i64,)> = transaction.query_row(
        "SELECT n.is_public FROM note_comments c JOIN notes n ON n.id = c.note_id WHERE c.id = ? AND c.note_id = ?",
        params![&comment_id, &note_id],
        |row| Ok((row.get(0)?,)),
    ).optional()?;
    let Some((is_public,)) = found else {
        return Err(ApiError::NotFound("评论不存在。".into()));
    };
    if is_public == 0 && user.role == "guest" {
        return Err(ApiError::Forbidden);
    }
    let existing: Option<(String,)> = transaction.query_row(
        "SELECT member_id FROM note_comment_likes WHERE comment_id = ? AND member_id = ?",
        params![&comment_id, &user.member_id],
        |row| Ok((row.get(0)?,)),
    ).optional()?;
    let liked = if existing.is_some() {
        transaction.execute(
        "DELETE FROM note_comment_likes WHERE comment_id = ? AND member_id = ?",
        params![&comment_id, &user.member_id],
    )?;
        false
    } else {
        transaction.execute(
        "INSERT INTO note_comment_likes (comment_id, member_id, created_at) VALUES (?, ?, ?)",
        params![&comment_id, &user.member_id, now_iso()],
    )?;
        true
    };
    transaction.commit()?;
    Ok(Json(json!({ "ok": true, "liked": liked })))
}

fn validate_members_exist(
    transaction: &rusqlite::Transaction<'_>,
    member_ids: &HashSet<String>,
) -> ApiResult<()> {
    for member_id in member_ids {
        let exists: Option<(String,)> =
            transaction.query_row(
        "SELECT id FROM members WHERE id = ?",
        params![member_id],
        |row| Ok((row.get(0)?,)),
    ).optional()?;
        if exists.is_none() {
            return Err(ApiError::BadRequest(format!("成员不存在：{member_id}")));
        }
    }
    Ok(())
}

fn save_activity_crew(
    transaction: &rusqlite::Transaction<'_>,
    activity_id: &str,
    crew: &CrewDto,
) -> Result<HashSet<String>, rusqlite::Error> {
    let existing_statuses: HashMap<(String, String), String> =
        { let __conn = &transaction; let mut __stmt = __conn.prepare("SELECT member_id, role, copy_status FROM activity_crew WHERE activity_id = ?",)?; let __rows = __stmt.query_map(params![activity_id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?; __rows.collect::<Result<Vec<_>, rusqlite::Error>>() }?
        .into_iter()
        .map(|(mid, role, status)| ((mid, role), status))
        .collect();

    transaction.execute(
        "DELETE FROM activity_crew WHERE activity_id = ?",
        params![activity_id],
    )?;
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
            transaction.execute(
        "INSERT OR IGNORE INTO activity_crew (activity_id, member_id, role, copy_status) VALUES (?, ?, ?, ?)",
        params![activity_id, member_id, role, status],
    )?;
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
    let user = require_auth(&state.pool, &headers)?;
    require_csrf(&headers, &user)?;
    let can_create = has_permission(&state.config, &user, "activity.manage_own")
        || has_permission(&state.config, &user, "activity.manage_all");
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
    let mut __tx_conn = state.pool.lock();
    let transaction = __tx_conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    transaction.execute(
        "INSERT INTO activities
         (id, name, date, location, copy_status, history_card_count, created_by, created_at)
         VALUES (?, ?, ?, ?, ?, NULL, ?, ?)",
        params![&id, name, &input.date, location, &copy_status, &user.member_id, &now],
    )?;

    let mut assigned_members: HashSet<String> = input.participant_ids.into_iter().collect();
    if let Some(crew) = &input.crew {
        assigned_members.extend(crew.photography.iter().cloned());
        assigned_members.extend(crew.videography.iter().cloned());
        assigned_members.extend(crew.drone.iter().cloned());
    }
    validate_members_exist(&transaction, &assigned_members)?;
    if let Some(crew) = &input.crew {
        let crew_members = save_activity_crew(&transaction, &id, crew)?;
        assigned_members.extend(crew_members);
    }
    for member_id in &assigned_members {
        transaction.execute(
        "INSERT OR IGNORE INTO activity_participants (activity_id, member_id, created_at) VALUES (?, ?, ?)",
        params![&id, member_id, &now],
    )?;
    }

    // Notify only registered & approved members, excluding creator
    let member_ids: Vec<(String,)> = { let __conn = &transaction; let mut __stmt = __conn.prepare("SELECT id FROM members WHERE is_registered = 1 AND approval_status = 'approved'",)?; let __rows = __stmt.query_map([], |row| Ok((row.get(0)?,)))?; __rows.collect::<Result<Vec<_>, rusqlite::Error>>() }?;
    for (member_id,) in member_ids {
        if member_id == user.member_id {
            continue;
        }
        insert_notification(
            &transaction,
            &member_id,
            &user.member_id,
            "activity",
            None,
            None,
            Some(&id),
        )?;
        if assigned_members.contains(&member_id) {
            insert_notification(
                &transaction,
                &member_id,
                &user.member_id,
                "activity-assignment",
                None,
                None,
                Some(&id),
            )?;
        }
    }
    transaction.commit()?;
    Ok(Json(json!({ "id": id })))
}

async fn update_activity(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(activity_id): AxumPath<String>,
    Json(input): Json<ActivityPatch>,
) -> ApiResult<Json<Value>> {
    let user = require_auth(&state.pool, &headers)?;
    require_csrf(&headers, &user)?;
    let current: Option<(String, String, String, String, Option<String>)> = state.pool.lock().query_row(
        "SELECT name, date, location, copy_status, created_by FROM activities WHERE id = ?",
        params![&activity_id],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?)),
    ).optional()?;
    let Some((name, date, location, copy_status, created_by)) = current else {
        return Err(ApiError::NotFound("活动不存在。".into()));
    };

    let previous_participants: HashSet<String> = { let __conn = state.pool.lock(); let mut __stmt = __conn.prepare("SELECT member_id FROM activity_participants WHERE activity_id = ?",)?; let __rows = __stmt.query_map(params![&activity_id], |row| Ok((row.get(0)?,)))?; __rows.collect::<Result<Vec<_>, rusqlite::Error>>() }?
    .into_iter()
    .map(|(id,)| id)
    .collect();
    let previous_crew: HashSet<String> = { let __conn = state.pool.lock(); let mut __stmt = __conn.prepare("SELECT member_id FROM activity_crew WHERE activity_id = ?",)?; let __rows = __stmt.query_map(params![&activity_id], |row| Ok((row.get(0)?,)))?; __rows.collect::<Result<Vec<_>, rusqlite::Error>>() }?
    .into_iter()
    .map(|(id,)| id)
    .collect();

    let is_involved = created_by.as_deref() == Some(user.member_id.as_str())
        || previous_participants.contains(&user.member_id)
        || previous_crew.contains(&user.member_id);
    let can_manage_all = has_permission(&state.config, &user, "activity.manage_all");
    let can_manage = can_manage_all
        || (created_by.as_deref() == Some(user.member_id.as_str())
            && has_permission(&state.config, &user, "activity.manage_own"));
    let can_update_copy = can_manage_all
        || (is_involved && has_permission(&state.config, &user, "activity.copy_own"));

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

    let next_name = input.name.unwrap_or(name).trim().to_string();
    let next_date = input.date.unwrap_or(date);
    let next_location = input.location.unwrap_or(location).trim().to_string();
    if next_name.is_empty() || next_name.chars().count() > 60 {
        return Err(ApiError::BadRequest("活动名称长度应为 1 至 60 个字符。".into()));
    }
    if next_location.is_empty() || next_location.chars().count() > 60 {
        return Err(ApiError::BadRequest("活动地点长度应为 1 至 60 个字符。".into()));
    }
    let status_changed = input
        .copy_status
        .as_deref()
        .map(|s| s != copy_status)
        .unwrap_or(false);
    let next_status = input.copy_status.unwrap_or(copy_status);
    let now = now_iso();

    let mut __tx_conn = state.pool.lock();
    let transaction = __tx_conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if status_changed {
        transaction.execute(
        "UPDATE activities
             SET name = ?, date = ?, location = ?, copy_status = ?, copy_status_updated_by = ?, copy_status_updated_at = ?
             WHERE id = ?",
        params![&next_name, &next_date, &next_location, &next_status, &user.member_id, &now, &activity_id],
    )?;
    } else {
        transaction.execute(
        "UPDATE activities SET name = ?, date = ?, location = ?, copy_status = ? WHERE id = ?",
        params![&next_name, &next_date, &next_location, &next_status, &activity_id],
    )?;
    }

    let mut newly_assigned = HashSet::new();
    let mut prev_all = previous_participants.clone();
    prev_all.extend(previous_crew);

    if let Some(crew) = &input.crew {
        let mut crew_check: HashSet<String> = HashSet::new();
        crew_check.extend(crew.photography.iter().cloned());
        crew_check.extend(crew.videography.iter().cloned());
        crew_check.extend(crew.drone.iter().cloned());
        validate_members_exist(&transaction, &crew_check)?;
        let crew_ids = save_activity_crew(&transaction, &activity_id, crew)?;
        for mid in crew_ids {
            transaction.execute(
        "INSERT OR IGNORE INTO activity_participants (activity_id, member_id, created_at) VALUES (?, ?, ?)",
        params![&activity_id, &mid, &now],
    )?;
            if !prev_all.contains(&mid) {
                newly_assigned.insert(mid);
            }
        }
    }

    if let Some(participants) = input.participant_ids {
        let existing_statuses: HashMap<String, String> = { let __conn = &transaction; let mut __stmt = __conn.prepare("SELECT member_id, copy_status FROM activity_participants WHERE activity_id = ?",)?; let __rows = __stmt.query_map(params![&activity_id], |row| Ok((row.get(0)?, row.get(1)?)))?; __rows.collect::<Result<Vec<_>, rusqlite::Error>>() }?
        .into_iter()
        .collect();
        let mut participant_set: HashSet<String> = participants.into_iter().collect();
        if let Some(crew) = &input.crew {
            participant_set.extend(crew.photography.iter().cloned());
            participant_set.extend(crew.videography.iter().cloned());
            participant_set.extend(crew.drone.iter().cloned());
        }
        validate_members_exist(&transaction, &participant_set)?;
        transaction.execute(
        "DELETE FROM activity_participants WHERE activity_id = ?",
        params![&activity_id],
    )?;
        for member_id in &participant_set {
            let member_status = existing_statuses
                .get(member_id)
                .map(String::as_str)
                .unwrap_or("pending");
            transaction.execute(
        "INSERT OR IGNORE INTO activity_participants (activity_id, member_id, created_at, copy_status) VALUES (?, ?, ?, ?)",
        params![&activity_id, member_id, &now, member_status],
    )?;
            if !prev_all.contains(member_id) {
                newly_assigned.insert(member_id.clone());
            }
        }
    }

    for member_id in newly_assigned {
        if member_id != user.member_id {
            insert_notification(
                &transaction,
                &member_id,
                &user.member_id,
                "activity-assignment",
                None,
                None,
                Some(&activity_id),
            )?;
        }
    }

    transaction.commit()?;
    Ok(Json(json!({ "ok": true })))
}

async fn toggle_activity_signup(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(activity_id): AxumPath<String>,
    Json(input): Json<ActivitySignupInput>,
) -> ApiResult<Json<Value>> {
    let user = require_auth(&state.pool, &headers)?;
    require_csrf(&headers, &user)?;
    if user.role == "guest" {
        return Err(ApiError::Forbidden);
    }
    if !valid_crew_role(&input.role) {
        return Err(ApiError::BadRequest("报名岗位不正确。".into()));
    }
    let mut __tx_conn = state.pool.lock();
    let transaction = __tx_conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let exists: Option<(String,)> = transaction.query_row(
        "SELECT id FROM activities WHERE id = ?",
        params![&activity_id],
        |row| Ok((row.get(0)?,)),
    ).optional()?;
    if exists.is_none() {
        return Err(ApiError::NotFound("活动不存在。".into()));
    }
    let existing: Option<(String,)> = transaction.query_row(
        "SELECT member_id FROM activity_crew WHERE activity_id = ? AND member_id = ? AND role = ?",
        params![&activity_id, &user.member_id, &input.role],
        |row| Ok((row.get(0)?,)),
    ).optional()?;

    let signed_up = if existing.is_some() {
        transaction.execute(
        "DELETE FROM activity_crew WHERE activity_id = ? AND member_id = ? AND role = ?",
        params![&activity_id, &user.member_id, &input.role],
    )?;
        false
    } else {
        transaction.execute(
        "INSERT INTO activity_crew (activity_id, member_id, role) VALUES (?, ?, ?)",
        params![&activity_id, &user.member_id, &input.role],
    )?;
        transaction.execute(
        "INSERT OR IGNORE INTO activity_participants (activity_id, member_id, created_at) VALUES (?, ?, ?)",
        params![&activity_id, &user.member_id, now_iso()],
    )?;
        true
    };
    transaction.commit()?;
    Ok(Json(json!({ "ok": true, "signedUp": signed_up })))
}

async fn update_member_copy_status(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath((activity_id, target_member_id)): AxumPath<(String, String)>,
    Json(input): Json<MemberCopyStatusInput>,
) -> ApiResult<Json<Value>> {
    let user = require_auth(&state.pool, &headers)?;
    require_csrf(&headers, &user)?;
    if !valid_copy_status(&input.copy_status) {
        return Err(ApiError::BadRequest("拷卡状态不正确。".into()));
    }
    let activity: Option<(String,)> =
        state.pool.lock().query_row(
        "SELECT id FROM activities WHERE id = ?",
        params![&activity_id],
        |row| Ok((row.get(0)?,)),
    ).optional()?;
    if activity.is_none() {
        return Err(ApiError::NotFound("活动不存在。".into()));
    }

    let participants: HashSet<String> = { let __conn = state.pool.lock(); let mut __stmt = __conn.prepare("SELECT member_id FROM activity_participants WHERE activity_id = ?",)?; let __rows = __stmt.query_map(params![&activity_id], |row| Ok((row.get(0)?,)))?; __rows.collect::<Result<Vec<_>, rusqlite::Error>>() }?
    .into_iter()
    .map(|(id,)| id)
    .collect();
    let crew_members: HashSet<String> =
        { let __conn = state.pool.lock(); let mut __stmt = __conn.prepare("SELECT member_id FROM activity_crew WHERE activity_id = ?")?; let __rows = __stmt.query_map(params![&activity_id], |row| Ok((row.get(0)?,)))?; __rows.collect::<Result<Vec<_>, rusqlite::Error>>() }?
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
    let mut __tx_conn = state.pool.lock();
    let transaction = __tx_conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if let Some(role) = role_opt {
        let updated = transaction.execute(
        "UPDATE activity_crew
             SET copy_status = ?
             WHERE activity_id = ? AND member_id = ? AND role = ?",
        params![&input.copy_status, &activity_id, &target_member_id, role],
    )?;
        if updated == 0 {
            return Err(ApiError::NotFound("该成员未认领此机位。".into()));
        }
    } else {
        transaction.execute(
        "INSERT INTO activity_participants (activity_id, member_id, created_at, copy_status)
             VALUES (?, ?, ?, ?)
             ON CONFLICT(activity_id, member_id) DO UPDATE SET copy_status = excluded.copy_status",
        params![&activity_id, &target_member_id, &now, &input.copy_status],
    )?;
    }

    // Recalculate aggregate activity copy_status across all per-role crew slots + unassigned participants
    let crew_status_rows: Vec<(String, String)> = { let __conn = &transaction; let mut __stmt = __conn.prepare("SELECT member_id, copy_status FROM activity_crew WHERE activity_id = ?",)?; let __rows = __stmt.query_map(params![&activity_id], |row| Ok((row.get(0)?, row.get(1)?)))?; __rows.collect::<Result<Vec<_>, rusqlite::Error>>() }?;
    let assigned_in_crew: HashSet<String> = crew_status_rows
        .iter()
        .map(|(mid, _)| mid.clone())
        .collect();
    let participant_status_rows: Vec<(String, String)> = { let __conn = &transaction; let mut __stmt = __conn.prepare("SELECT member_id, copy_status FROM activity_participants WHERE activity_id = ?",)?; let __rows = __stmt.query_map(params![&activity_id], |row| Ok((row.get(0)?, row.get(1)?)))?; __rows.collect::<Result<Vec<_>, rusqlite::Error>>() }?;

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

    transaction.execute(
        "UPDATE activities
         SET copy_status = ?, copy_status_updated_by = ?, copy_status_updated_at = ?
         WHERE id = ?",
        params![aggregate_status, &user.member_id, &now, &activity_id],
    )?;

    transaction.commit()?;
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
    let user = require_permission(&state.pool, &state.config, &headers, "activity.manage_all")?;
    require_csrf(&headers, &user)?;
    let res = state.pool.lock().execute(
        "DELETE FROM activities WHERE id = ?",
        params![&activity_id],
    )?;
    if res == 0 {
        return Err(ApiError::NotFound("活动不存在。".into()));
    }
    Ok(Json(json!({ "ok": true })))
}

async fn create_card(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<StorageCardInput>,
) -> ApiResult<Json<Value>> {
    let user = require_auth(&state.pool, &headers)?;
    require_csrf(&headers, &user)?;
    let can_manage_all = has_permission(&state.config, &user, "storage.manage_all");
    let can_manage_own = input.owner_id == user.member_id
        && has_permission(&state.config, &user, "storage.manage_own");
    if !can_manage_all && !can_manage_own {
        return Err(ApiError::Forbidden);
    }
    if !matches!(input.card_type.as_str(), "SD" | "TF") {
        return Err(ApiError::BadRequest("储存卡类型不正确。".into()));
    }
    if input.label.trim().is_empty() || input.capacity.trim().is_empty() {
        return Err(ApiError::BadRequest("请填写卡片备注和容量。".into()));
    }
    let front_image = input
        .front_image
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if let Some(url) = front_image {
        if url.len() > 800 || !is_allowed_media_url(&state, url) {
            return Err(ApiError::BadRequest("储存卡图片地址无效。".into()));
        }
    }
    let owner: Option<(String,)> = state.pool.lock().query_row(
        "SELECT id FROM members WHERE id = ?",
        params![&input.owner_id],
        |row| Ok((row.get(0)?,)),
    ).optional()?;
    if owner.is_none() {
        return Err(ApiError::BadRequest("储存卡持有人不存在。".into()));
    }
    if let Some(activity_id) = &input.activity_id {
        let exists: Option<(String,)> =
            state.pool.lock().query_row(
        "SELECT id FROM activities WHERE id = ?",
        params![activity_id],
        |row| Ok((row.get(0)?,)),
    ).optional()?;
        if exists.is_none() {
            return Err(ApiError::BadRequest("关联活动不存在。".into()));
        }
    }
    let id = new_id("card");
    state.pool.lock().execute(
        "INSERT INTO storage_cards
         (id, owner_id, label, type, capacity, front_image_url, activity_id, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        params![&id, &input.owner_id, input.label.trim(), &input.card_type, input.capacity.trim(), front_image, &input.activity_id, now_iso()],
    )?;
    Ok(Json(json!({ "id": id })))
}

async fn update_card(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(card_id): AxumPath<String>,
    Json(input): Json<StorageCardPatch>,
) -> ApiResult<Json<Value>> {
    let user = require_auth(&state.pool, &headers)?;
    require_csrf(&headers, &user)?;
    let owner: Option<(String,)> =
        state.pool.lock().query_row(
        "SELECT owner_id FROM storage_cards WHERE id = ?",
        params![&card_id],
        |row| Ok((row.get(0)?,)),
    ).optional()?;
    let Some((owner_id,)) = owner else {
        return Err(ApiError::NotFound("储存卡不存在。".into()));
    };
    let can_manage_all = has_permission(&state.config, &user, "storage.manage_all");
    let can_manage_own = owner_id == user.member_id
        && has_permission(&state.config, &user, "storage.manage_own");
    if !can_manage_all && !can_manage_own {
        return Err(ApiError::Forbidden);
    }
    if let Some(activity_id) = &input.activity_id {
        let exists: Option<(String,)> =
            state.pool.lock().query_row(
        "SELECT id FROM activities WHERE id = ?",
        params![activity_id],
        |row| Ok((row.get(0)?,)),
    ).optional()?;
        if exists.is_none() {
            return Err(ApiError::BadRequest("关联活动不存在。".into()));
        }
    }
    state.pool.lock().execute(
        "UPDATE storage_cards SET activity_id = ? WHERE id = ?",
        params![&input.activity_id, &card_id],
    )?;
    Ok(Json(json!({ "ok": true })))
}

async fn delete_card(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(card_id): AxumPath<String>,
) -> ApiResult<Json<Value>> {
    let user = require_auth(&state.pool, &headers)?;
    require_csrf(&headers, &user)?;
    let owner: Option<(String, Option<String>)> =
        state.pool.lock().query_row(
        "SELECT owner_id, front_image_url FROM storage_cards WHERE id = ?",
        params![&card_id],
        |row| Ok((row.get(0)?, row.get(1)?)),
    ).optional()?;
    let Some((owner_id, front_image_url)) = owner else {
        return Err(ApiError::NotFound("储存卡不存在。".into()));
    };
    let can_manage_all = has_permission(&state.config, &user, "storage.manage_all");
    let can_manage_own = owner_id == user.member_id
        && has_permission(&state.config, &user, "storage.manage_own");
    if !can_manage_all && !can_manage_own {
        return Err(ApiError::Forbidden);
    }
    state.pool.lock().execute(
        "DELETE FROM storage_cards WHERE id = ?",
        params![&card_id],
    )?;
    if let Some(img) = front_image_url {
        let _ = remove_media_if_unreferenced(&state.pool, &state.uploads_dir, &state.r2(), &img, &state.config.get_carousel_image_urls()).await;
    }
    Ok(Json(json!({ "ok": true })))
}

async fn create_station_gear(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<StationGearInput>,
) -> ApiResult<Json<Value>> {
    let user = require_permission(&state.pool, &state.config, &headers, "equipment.catalog.manage")?;
    require_csrf(&headers, &user)?;
    let name = input.name.trim();
    let category = input.category.trim();
    if name.is_empty() || category.is_empty() || name.chars().count() > 80 || category.chars().count() > 40 {
        return Err(ApiError::BadRequest("请填写有效的器材名称（≤80 字）与分类（≤40 字）。".into()));
    }
    let status = input.status.unwrap_or_else(|| "available".into());
    if !matches!(status.as_str(), "available" | "borrowed" | "maintenance") {
        return Err(ApiError::BadRequest("器材状态不正确。".into()));
    }
    let id = new_id("gear");
    state.pool.lock().execute(
        "INSERT INTO station_gear (id, name, category, asset_code, status, notes, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?)",
        params![&id, name, category, input.asset_code.unwrap_or_default().trim(), &status, input.notes.unwrap_or_default().trim(), now_iso()],
    )?;
    Ok(Json(json!({ "id": id })))
}

async fn update_station_gear(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(gear_id): AxumPath<String>,
    Json(input): Json<StationGearPatch>,
) -> ApiResult<Json<Value>> {
    let user = require_permission(&state.pool, &state.config, &headers, "equipment.catalog.manage")?;
    require_csrf(&headers, &user)?;
    let row: Option<(String, String, String, String, String)> = state.pool.lock().query_row(
        "SELECT name, category, asset_code, status, notes FROM station_gear WHERE id = ?",
        params![&gear_id],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?)),
    ).optional()?;
    let Some((name, category, asset_code, status, notes)) = row else {
        return Err(ApiError::NotFound("台内器材不存在。".into()));
    };
    let next_status = input.status.unwrap_or(status);
    if !matches!(next_status.as_str(), "available" | "borrowed" | "maintenance") {
        return Err(ApiError::BadRequest("器材状态不正确。".into()));
    }
    let next_name = input.name.unwrap_or(name).trim().to_string();
    let next_category = input.category.unwrap_or(category).trim().to_string();
    let next_asset_code = input.asset_code.unwrap_or(asset_code).trim().to_string();
    let next_notes = input.notes.unwrap_or(notes).trim().to_string();
    if next_name.is_empty() || next_category.is_empty() || next_name.chars().count() > 80 || next_category.chars().count() > 40 {
        return Err(ApiError::BadRequest("请填写有效的器材名称（≤80 字）与分类（≤40 字）。".into()));
    }
    if next_asset_code.chars().count() > 60 || next_notes.chars().count() > 500 {
        return Err(ApiError::BadRequest("资产编号或备注超出长度限制。".into()));
    }
    state.pool.lock().execute(
        "UPDATE station_gear SET name = ?, category = ?, asset_code = ?, status = ?, notes = ? WHERE id = ?",
        params![&next_name, &next_category, &next_asset_code, &next_status, &next_notes, &gear_id],
    )?;
    Ok(Json(json!({ "ok": true })))
}

async fn delete_station_gear(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(gear_id): AxumPath<String>,
) -> ApiResult<Json<Value>> {
    let user = require_permission(&state.pool, &state.config, &headers, "equipment.catalog.manage")?;
    require_csrf(&headers, &user)?;
    let res = state.pool.lock().execute(
        "DELETE FROM station_gear WHERE id = ?",
        params![&gear_id],
    )?;
    if res == 0 {
        return Err(ApiError::NotFound("台内器材不存在。".into()));
    }
    Ok(Json(json!({ "ok": true })))
}

async fn create_gear_loan(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<GearLoanInput>,
) -> ApiResult<Json<Value>> {
    let user = require_auth(&state.pool, &headers)?;
    require_csrf(&headers, &user)?;
    if user.role == "guest" {
        return Err(ApiError::Forbidden);
    }
    if input.purpose.trim().is_empty() {
        return Err(ApiError::BadRequest("请填写借用用途。".into()));
    }
    if !valid_date(&input.due_date) {
        return Err(ApiError::BadRequest("请选择正确的预计归还日期。".into()));
    }
    let mut __tx_conn = state.pool.lock();
    let transaction = __tx_conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let gear: Option<(String,)> =
        transaction.query_row(
        "SELECT status FROM station_gear WHERE id = ?",
        params![&input.gear_id],
        |row| Ok((row.get(0)?,)),
    ).optional()?;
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
            transaction.query_row(
        "SELECT id FROM activities WHERE id = ?",
        params![aid],
        |row| Ok((row.get(0)?,)),
    ).optional()?;
        if exists.is_none() {
            return Err(ApiError::BadRequest("关联活动不存在。".into()));
        }
    }
    let loan_id = new_id("loan");
    let now = now_iso();
    transaction.execute(
        "INSERT INTO gear_loans (id, gear_id, borrower_id, activity_id, purpose, borrowed_at, due_date, returned_at, status, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, NULL, 'borrowed', ?)",
        params![&loan_id, &input.gear_id, &user.member_id, &activity_id, input.purpose.trim(), &now, &input.due_date, &now],
    )?;
    transaction.execute(
        "UPDATE station_gear SET status = 'borrowed' WHERE id = ?",
        params![&input.gear_id],
    )?;

    // 器材借出广播：通知全体已通过审核的台员（借用人本人除外）
    let recipients: Vec<(String,)> = { let __conn = &transaction; let mut __stmt = __conn.prepare("SELECT id FROM members WHERE id != ? AND approval_status = 'approved' AND is_registered = 1",)?; let __rows = __stmt.query_map(params![&user.member_id], |row| Ok((row.get(0)?,)))?; __rows.collect::<Result<Vec<_>, rusqlite::Error>>() }?;
    for (recipient_id,) in recipients {
        transaction.execute(
        "INSERT INTO notifications
             (id, recipient_id, actor_id, type, note_id, comment_id, activity_id, gear_loan_id, is_read, created_at)
             VALUES (?, ?, ?, 'gear-loan', NULL, NULL, ?, ?, 0, ?)",
        params![new_id("notification"), &recipient_id, &user.member_id, &activity_id, &loan_id, &now],
    )?;
    }

    transaction.commit()?;
    Ok(Json(json!({ "id": loan_id })))
}

async fn return_gear_loan(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(loan_id): AxumPath<String>,
) -> ApiResult<Json<Value>> {
    let user = require_auth(&state.pool, &headers)?;
    require_csrf(&headers, &user)?;
    let is_admin = has_permission(&state.config, &user, "equipment.catalog.manage");
    let mut __tx_conn = state.pool.lock();
    let transaction = __tx_conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let row: Option<(String, String, String)> =
        transaction.query_row(
        "SELECT gear_id, borrower_id, status FROM gear_loans WHERE id = ?",
        params![&loan_id],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    ).optional()?;
    let Some((gear_id, borrower_id, status)) = row else {
        return Err(ApiError::NotFound("借用记录不存在。".into()));
    };
    if borrower_id != user.member_id && !is_admin {
        return Err(ApiError::Forbidden);
    }
    if status == "returned" {
        return Ok(Json(json!({ "ok": true })));
    }
    transaction.execute(
        "UPDATE gear_loans SET status = 'returned', returned_at = ? WHERE id = ?",
        params![now_iso(), &loan_id],
    )?;
    transaction.execute(
        "UPDATE station_gear SET status = 'available' WHERE id = ?",
        params![&gear_id],
    )?;
    transaction.commit()?;
    Ok(Json(json!({ "ok": true })))
}

async fn update_carousel(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(slide_id): AxumPath<String>,
    Json(input): Json<CarouselPatch>,
) -> ApiResult<Json<Value>> {
    let user = require_permission(&state.pool, &state.config, &headers, "carousel.manage")?;
    require_csrf(&headers, &user)?;
    let mut slides = state.config.get_carousel();
    let Some(slide) = slides.iter_mut().find(|s| s.id == slide_id) else {
        return Err(ApiError::NotFound("轮播图不存在。".into()));
    };
    let old_image = slide.image.clone();
    let next_image = input.image.clone().unwrap_or_else(|| old_image.clone()).trim().to_string();
    if !next_image.is_empty()
        && (next_image.len() > 800
            || (!next_image.starts_with('/') && !is_allowed_media_url(&state, &next_image)))
    {
        return Err(ApiError::BadRequest("轮播图图片地址无效。".into()));
    }
    let next_link = input.link.unwrap_or_else(|| slide.link.clone());
    let trimmed_link = next_link.trim();
    if !trimmed_link.is_empty()
        && !trimmed_link.starts_with('/')
        && !trimmed_link.starts_with("https://")
        && !trimmed_link.starts_with("http://")
    {
        return Err(ApiError::BadRequest("轮播图跳转链接必须为站内路径或 http(s) 地址。".into()));
    }
    if let Some(title) = input.title {
        let trimmed = title.trim();
        if trimmed.chars().count() > 80 {
            return Err(ApiError::BadRequest("轮播图标题不能超过 80 个字符。".into()));
        }
        slide.title = trimmed.to_string();
    }
    if let Some(summary) = input.summary {
        let trimmed = summary.trim();
        if trimmed.chars().count() > 300 {
            return Err(ApiError::BadRequest("轮播图摘要不能超过 300 个字符。".into()));
        }
        slide.summary = trimmed.to_string();
    }
    slide.image = next_image.clone();
    slide.link = trimmed_link.to_string();
    if let Some(online) = input.online {
        slide.online = online;
    }
    if let Some(order) = input.order {
        slide.order = order;
    }
    let saved = state
        .config
        .update_carousel(slides)
        .map_err(ApiError::BadRequest)?;
    if next_image != old_image {
        let extra: Vec<String> = saved.into_iter().map(|s| s.image).collect();
        let _ = remove_media_if_unreferenced(&state.pool, &state.uploads_dir, &state.r2(), &old_image, &extra).await;
    }
    Ok(Json(json!({ "ok": true })))
}

async fn create_carousel(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<CarouselPatch>,
) -> ApiResult<Json<Value>> {
    let user = require_permission(&state.pool, &state.config, &headers, "carousel.manage")?;
    require_csrf(&headers, &user)?;
    let mut slides = state.config.get_carousel();
    if slides.len() >= 12 {
        return Err(ApiError::BadRequest("首页轮播图最多支持 12 张。".into()));
    }
    let title = input
        .title
        .unwrap_or_else(|| "新轮播图".to_string())
        .trim()
        .to_string();
    if title.chars().count() > 80 {
        return Err(ApiError::BadRequest("轮播图标题不能超过 80 个字符。".into()));
    }
    let summary = input.summary.unwrap_or_default().trim().to_string();
    if summary.chars().count() > 300 {
        return Err(ApiError::BadRequest("轮播图摘要不能超过 300 个字符。".into()));
    }
    let image = input.image.unwrap_or_default().trim().to_string();
    if !image.is_empty()
        && (image.len() > 800 || (!image.starts_with('/') && !is_allowed_media_url(&state, &image)))
    {
        return Err(ApiError::BadRequest("轮播图图片地址无效。".into()));
    }
    let link = input.link.unwrap_or_default().trim().to_string();
    if !link.is_empty()
        && !link.starts_with('/')
        && !link.starts_with("https://")
        && !link.starts_with("http://")
    {
        return Err(ApiError::BadRequest("轮播图跳转链接必须为站内路径或 http(s) 地址。".into()));
    }
    let next_order = slides.iter().map(|s| s.order).max().unwrap_or(-1) + 1;
    let id = new_id("slide");
    slides.push(CarouselSlideDto {
        id: id.clone(),
        image,
        title,
        summary,
        link,
        online: input.online.unwrap_or(false),
        order: next_order,
    });
    state
        .config
        .update_carousel(slides)
        .map_err(ApiError::BadRequest)?;
    Ok(Json(json!({ "ok": true, "id": id })))
}

async fn delete_carousel(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(slide_id): AxumPath<String>,
) -> ApiResult<Json<Value>> {
    let user = require_permission(&state.pool, &state.config, &headers, "carousel.manage")?;
    require_csrf(&headers, &user)?;
    let mut slides = state.config.get_carousel();
    if slides.len() <= 1 {
        return Err(ApiError::BadRequest("至少保留一张首页轮播图。".into()));
    }
    let Some(pos) = slides.iter().position(|s| s.id == slide_id) else {
        return Err(ApiError::NotFound("轮播图不存在。".into()));
    };
    let removed = slides.remove(pos);
    for (idx, slide) in slides.iter_mut().enumerate() {
        slide.order = idx as i64;
    }
    let saved = state
        .config
        .update_carousel(slides)
        .map_err(ApiError::BadRequest)?;
    if !removed.image.is_empty() {
        let extra: Vec<String> = saved.into_iter().map(|s| s.image).collect();
        let _ = remove_media_if_unreferenced(
            &state.pool,
            &state.uploads_dir,
            &state.r2(),
            &removed.image,
            &extra,
        )
        .await;
    }
    Ok(Json(json!({ "ok": true })))
}

async fn reorder_carousel(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<CarouselOrderInput>,
) -> ApiResult<Json<Value>> {
    let user = require_permission(&state.pool, &state.config, &headers, "carousel.manage")?;
    require_csrf(&headers, &user)?;
    let mut slides = state.config.get_carousel();
    for (order, id) in input.ids.iter().enumerate() {
        if let Some(slide) = slides.iter_mut().find(|s| s.id == *id) {
            slide.order = order as i64;
        }
    }
    state
        .config
        .update_carousel(slides)
        .map_err(ApiError::BadRequest)?;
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
    let user = require_permission(&state.pool, &state.config, &headers, "role.manage")?;
    require_csrf(&headers, &user)?;
    let student_id = input.student_id.trim();
    if student_id.len() != 7 || !student_id.chars().all(|ch| ch.is_ascii_digit()) {
        return Err(ApiError::BadRequest("请输入 7 位数字学籍号。".into()));
    }
    let target: Option<(String, String, String, i64, String)> = state.pool.lock().query_row(
        "SELECT id, name, role, is_registered, approval_status FROM members WHERE student_id = ?",
        params![student_id],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?)),
    ).optional()?;
    let Some((member_id, name, current_role, is_registered, approval_status)) = target else {
        return Err(ApiError::NotFound("未找到该学籍号对应的已注册台员。".into()));
    };
    if is_registered == 0 || approval_status != "approved" {
        return Err(ApiError::BadRequest("只能指定已审核通过的在册台员为管理员。".into()));
    }
    if current_role == "super_admin" {
        return Err(ApiError::Conflict(format!("成员「{name}」已经是超级管理员。")));
    }
    state.pool.lock().execute(
        "UPDATE members SET role = 'super_admin' WHERE id = ?",
        params![&member_id],
    )?;
    Ok(Json(json!({ "ok": true, "id": member_id, "name": name })))
}

async fn update_member_role(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(member_id): AxumPath<String>,
    Json(input): Json<RolePatch>,
) -> ApiResult<Json<Value>> {
    let user = require_permission(&state.pool, &state.config, &headers, "role.manage")?;
    require_csrf(&headers, &user)?;
    if !matches!(input.role.as_str(), "super_admin" | "member" | "guest") {
        return Err(ApiError::BadRequest("角色不正确。".into()));
    }
    let mut __tx_conn = state.pool.lock();
    let transaction = __tx_conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let target: Option<(String, i64, String)> = transaction.query_row(
        "SELECT role, is_registered, approval_status FROM members WHERE id = ?",
        params![&member_id],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    ).optional()?;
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
        let admins: i64 = transaction.query_row(
        "SELECT COUNT(*) FROM members WHERE role = 'super_admin' AND is_registered = 1 AND approval_status = 'approved'",
        [],
        |row| row.get(0),
    )?;
        if admins <= 1 {
            return Err(ApiError::Conflict("至少需要保留一位超级管理员。".into()));
        }
    }
    transaction.execute(
        "UPDATE members SET role = ? WHERE id = ?",
        params![&input.role, &member_id],
    )?;
    transaction.commit()?;
    Ok(Json(json!({ "ok": true })))
}

async fn update_member_approval(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(member_id): AxumPath<String>,
    Json(input): Json<ApprovalPatch>,
) -> ApiResult<Json<Value>> {
    let user = require_permission(&state.pool, &state.config, &headers, "member.manage")?;
    require_csrf(&headers, &user)?;
    if !matches!(input.approval_status.as_str(), "approved" | "pending" | "rejected") {
        return Err(ApiError::BadRequest("审核状态不正确。".into()));
    }
    let target: Option<(String, String)> =
        state.pool.lock().query_row(
        "SELECT role, staff_application_status FROM members WHERE id = ?",
        params![&member_id],
        |row| Ok((row.get(0)?, row.get(1)?)),
    ).optional()?;
    let Some((target_role, staff_app_status)) = target else {
        return Err(ApiError::NotFound("成员不存在。".into()));
    };
    if staff_app_status == "pending" {
        // 台员升级申请审批：保持 approval_status='approved' 让游客可继续正常登录浏览与互动
        if input.approval_status == "approved" {
            let res = state.pool.lock().execute(
        "UPDATE members SET role = 'member', approval_status = 'approved', staff_application_status = 'approved' WHERE id = ? AND staff_application_status = 'pending'",
        params![&member_id],
    )?;
            if res == 0 {
                return Err(ApiError::Conflict("该申请已被其他管理员处理。".into()));
            }
        } else if input.approval_status == "rejected" {
            let res = state.pool.lock().execute(
        "UPDATE members SET approval_status = 'approved', staff_application_status = 'rejected' WHERE id = ? AND staff_application_status = 'pending'",
        params![&member_id],
    )?;
            if res == 0 {
                return Err(ApiError::Conflict("该申请已被其他管理员处理。".into()));
            }
        } else {
            state.pool.lock().execute(
        "UPDATE members SET staff_application_status = 'pending' WHERE id = ?",
        params![&member_id],
    )?;
        }
    } else {
        let mut __tx_conn = state.pool.lock();
    let transaction = __tx_conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        if input.approval_status != "approved" {
            if member_id == user.member_id {
                return Err(ApiError::Conflict("不能停用当前登录账号。".into()));
            }
            if target_role == "super_admin" {
                let admins: i64 = transaction.query_row(
        "SELECT COUNT(*) FROM members WHERE role = 'super_admin' AND is_registered = 1 AND approval_status = 'approved'",
        [],
        |row| row.get(0),
    )?;
                if admins <= 1 {
                    return Err(ApiError::Conflict("至少需要保留一位可用超级管理员。".into()));
                }
            }
        }
        transaction.execute(
        "UPDATE members SET approval_status = ? WHERE id = ?",
        params![&input.approval_status, &member_id],
    )?;
        if input.approval_status != "approved" {
            transaction.execute(
        "DELETE FROM sessions WHERE member_id = ?",
        params![&member_id],
    )?;
        }
        transaction.commit()?;
    }
    Ok(Json(json!({ "ok": true })))
}

async fn reset_member_password(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(member_id): AxumPath<String>,
    Json(input): Json<ResetPasswordInput>,
) -> ApiResult<Json<Value>> {
    let user = require_permission(&state.pool, &state.config, &headers, "member.manage")?;
    require_csrf(&headers, &user)?;
    let exists: Option<(String,)> =
        state.pool.lock().query_row(
        "SELECT id FROM members WHERE id = ? AND is_registered = 1",
        params![&member_id],
        |row| Ok((row.get(0)?,)),
    ).optional()?;
    if exists.is_none() {
        return Err(ApiError::NotFound("已注册成员不存在。".into()));
    }
    let temp_password = match input.new_password.as_deref() {
        Some(p) if !p.is_empty() => {
            validate_password(p)?;
            p.to_string()
        }
        _ => format!("Ymtv{}", random_hex(4)),
    };
    let password_hash = hash_password(&temp_password)?;
    let mut __tx_conn = state.pool.lock();
    let transaction = __tx_conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    transaction.execute(
        "UPDATE members SET password_hash = ? WHERE id = ?",
        params![password_hash, &member_id],
    )?;
    transaction.execute(
        "DELETE FROM sessions WHERE member_id = ?",
        params![&member_id],
    )?;
    transaction.commit()?;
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
    let user = require_permission(&state.pool, &state.config, &headers, "member.manage")?;
    require_csrf(&headers, &user)?;
    if member_id == user.member_id {
        return Err(ApiError::Conflict("不能删除当前登录账号。".into()));
    }
    type MemberDeleteTarget = (String, Option<String>, Option<String>, Option<String>);
    let target: Option<MemberDeleteTarget> = state.pool.lock().query_row(
        "SELECT role, avatar_url, banner_url, yunopass_id FROM members WHERE id = ?",
        params![&member_id],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
    ).optional()?;
    let Some((role, avatar_url, banner_url, yunopass_id)) = target else {
        return Err(ApiError::NotFound("成员不存在。".into()));
    };
    if role == "super_admin" {
        let admins: i64 = state.pool.lock().query_row(
        "SELECT COUNT(*) FROM members WHERE role = 'super_admin' AND is_registered = 1 AND approval_status = 'approved'",
        [],
        |row| row.get(0),
    )?;
        if admins <= 1 {
            return Err(ApiError::Conflict("至少需要保留一位超级管理员。".into()));
        }
    }

    // 同步删除 YunoPass 中对应的用户（在开启 SQLite 写事务前完成网络请求，避免长时间持锁）
    let mut synced_to_yunopass = false;
    if let Some(yp_id) = yunopass_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if !state.config.get_auth().client_secret.trim().is_empty() {
            let path = format!("/api/pool-admin/users/{}", percent_encode(yp_id));
            match yunopass_pool_admin_request(&state, reqwest::Method::DELETE, &path, None).await {
                Ok(_) => synced_to_yunopass = true,
                Err(ApiError::NotFound(_)) => {
                    // YunoPass 中已不存在时允许继续清理本地成员记录
                    synced_to_yunopass = true;
                }
                Err(err) => return Err(err),
            }
        }
    }

    {
        let mut tx_conn = state.pool.lock();
        let transaction = tx_conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let current_role: Option<(String,)> = transaction
            .query_row(
                "SELECT role FROM members WHERE id = ?",
                params![&member_id],
                |row| Ok((row.get(0)?,)),
            )
            .optional()?;
        let Some((current_role,)) = current_role else {
            return Err(ApiError::NotFound("成员不存在。".into()));
        };
        if current_role == "super_admin" {
            let admins: i64 = transaction.query_row(
                "SELECT COUNT(*) FROM members WHERE role = 'super_admin' AND is_registered = 1 AND approval_status = 'approved'",
                [],
                |row| row.get(0),
            )?;
            if admins <= 1 {
                return Err(ApiError::Conflict("至少需要保留一位超级管理员。".into()));
            }
        }
        transaction.execute("DELETE FROM members WHERE id = ?", params![&member_id])?;
        transaction.commit()?;
    }
    if let Some(url) = avatar_url {
        let _ = remove_media_if_unreferenced(&state.pool, &state.uploads_dir, &state.r2(), &url, &state.config.get_carousel_image_urls()).await;
    }
    if let Some(url) = banner_url {
        let _ = remove_media_if_unreferenced(&state.pool, &state.uploads_dir, &state.r2(), &url, &state.config.get_carousel_image_urls()).await;
    }
    Ok(Json(json!({ "ok": true, "syncedToYunoPass": synced_to_yunopass })))
}

async fn update_role_permissions(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(role): AxumPath<String>,
    Json(input): Json<PermissionIdsInput>,
) -> ApiResult<Json<Value>> {
    let user = require_permission(&state.pool, &state.config, &headers, "role.manage")?;
    require_csrf(&headers, &user)?;
    if !matches!(role.as_str(), "super_admin" | "member" | "guest") {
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
    let mut unique: Vec<String> = unique_set.into_iter().collect();
    unique.sort();
    state
        .config
        .update_role_permissions(&role, unique)
        .map_err(ApiError::BadRequest)?;
    Ok(Json(json!({ "ok": true })))
}

async fn update_equipment_catalog(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<EquipmentCatalogInput>,
) -> ApiResult<Json<Value>> {
    let user = require_permission(&state.pool, &state.config, &headers, "equipment.catalog.manage")?;
    require_csrf(&headers, &user)?;
    let old_brands = state.config.get_equipment_catalog();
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

    state
        .config
        .update_equipment_catalog(input.brands)
        .map_err(ApiError::BadRequest)?;

    if !removed.is_empty() {
        let mut __tx_conn = state.pool.lock();
    let transaction = __tx_conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let members: Vec<(String, String)> =
            { let __conn = &transaction; let mut __stmt = __conn.prepare("SELECT id, equipment_model_ids FROM members")?; let __rows = __stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?; __rows.collect::<Result<Vec<_>, rusqlite::Error>>() }?;
        for (member_id, raw) in members {
            let model_ids: Vec<String> = serde_json::from_str(&raw).unwrap_or_default();
            if model_ids.iter().any(|id| removed.contains(id)) {
                let next: Vec<String> = model_ids
                    .into_iter()
                    .filter(|id| !removed.contains(id))
                    .collect();
                transaction.execute(
        "UPDATE members SET equipment_model_ids = ? WHERE id = ?",
        params![serde_json::to_string(&next).unwrap_or_else(|_| "[]".into()), member_id],
    )?;
            }
        }
        transaction.commit()?;
    }
    Ok(Json(json!({ "ok": true })))
}

async fn update_registration_settings(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<RegistrationSettingsPatch>,
) -> ApiResult<Json<Value>> {
    let user = require_permission(&state.pool, &state.config, &headers, "member.manage")?;
    require_csrf(&headers, &user)?;
    let current = state.config.get_registration();
    let next_codes = match input.invite_codes {
        Some(codes) => codes,
        None => current.invite_codes.clone(),
    };
    let next = RegistrationSettings {
        mode: input.mode,
        invite_code: input.invite_code.unwrap_or(current.invite_code),
        invite_codes: next_codes,
    };
    let saved = state
        .config
        .update_registration_settings(next)
        .map_err(ApiError::BadRequest)?;
    Ok(Json(json!({
        "ok": true,
        "registrationSettings": {
            "mode": saved.mode,
            "inviteCode": saved.invite_code,
            "inviteCodes": saved.effective_invite_codes()
        }
    })))
}

async fn update_forum_taxonomy(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<ForumTaxonomyInput>,
) -> ApiResult<Json<Value>> {
    let user = require_permission(&state.pool, &state.config, &headers, "note.manage_all")?;
    require_csrf(&headers, &user)?;

    let saved = state
        .config
        .update_forum_settings(ForumSettings {
            boards: input.boards,
            categories: input.categories,
        })
        .map_err(ApiError::BadRequest)?;

    Ok(Json(json!({
        "ok": true,
        "forumBoards": saved.boards,
        "forumCategories": saved.categories
    })))
}

// ============================================================================
// 在线配置管理与热重载接口（仿照 YunoPass /api/admin/config 设计）
// ============================================================================

fn dir_size_and_count(path: &std::path::Path) -> (u64, u64) {
    let mut total_bytes: u64 = 0;
    let mut file_count: u64 = 0;
    let mut stack = vec![path.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if meta.is_dir() {
                stack.push(entry.path());
            } else if meta.is_file() {
                total_bytes = total_bytes.saturating_add(meta.len());
                file_count = file_count.saturating_add(1);
            }
        }
    }
    (total_bytes, file_count)
}

async fn get_admin_config(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    let _user = require_permission(&state.pool, &state.config, &headers, "admin.access")?;
    let site = state.config.get_site();
    let cors = state.config.get_cors();
    let storage = state.config.get_storage();
    let auth_cfg = state.config.get_auth();
    let registration = state.config.get_registration();
    let forum = state.config.get_forum();
    let carousel = state.config.get_carousel();
    let role_permissions = state.config.get_role_permissions();

    let db_path_str = &state.config.server.database_path;
    let db_file_bytes = std::fs::metadata(db_path_str).map(|m| m.len()).unwrap_or(0);
    let db_wal_bytes = std::fs::metadata(format!("{db_path_str}-wal"))
        .map(|m| m.len())
        .unwrap_or(0)
        .saturating_add(
            std::fs::metadata(format!("{db_path_str}-shm"))
                .map(|m| m.len())
                .unwrap_or(0),
        );
    let db_total_bytes = db_file_bytes.saturating_add(db_wal_bytes);
    let (uploads_bytes, uploads_file_count) = dir_size_and_count(&state.uploads_dir);
    let (uploads_db_bytes, uploads_db_count): (i64, i64) =
        state.read_pool.lock().query_row(
        "SELECT COALESCE(SUM(size), 0), COUNT(*) FROM uploads",
        [],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
            .unwrap_or((0, 0));

    Ok(Json(json!({
        "configPath": state.config.config_path().to_string_lossy(),
        "site": {
            "name": site.name,
            "description": site.description,
            "faviconUrl": site.favicon_url,
            "logoUrl": site.logo_url,
        },
        "server": {
            "listenAddr": state.config.server.listen_addr,
            "publicUrl": state.config.server.public_url,
            "dataDir": state.config.server.data_dir,
            "databasePath": state.config.server.database_path,
            "secureCookies": state.config.server.secure_cookies,
            "devMode": state.config.server.dev_mode,
            "version": env!("CARGO_PKG_VERSION"),
            "os": std::env::consts::OS,
            "arch": std::env::consts::ARCH,
        },
        "metrics": {
            "dbFileBytes": db_file_bytes,
            "dbWalBytes": db_wal_bytes,
            "dbTotalBytes": db_total_bytes,
            "uploadsBytes": uploads_bytes,
            "uploadsFileCount": uploads_file_count,
            "uploadsDbBytes": uploads_db_bytes.max(0),
            "uploadsDbCount": uploads_db_count.max(0),
        },
        "cors": {
            "allowedOrigins": cors.allowed_origins,
        },
        "storage": {
            "mode": storage.mode,
            "endpoint": storage.endpoint,
            "region": storage.region,
            "bucket": storage.bucket,
            "siteResourceBucket": storage.site_resource_bucket,
            "accessKeyId": storage.access_key_id,
            "secretAccessKeySet": !storage.secret_access_key.trim().is_empty(),
            "publicUrl": storage.public_url,
            "presignPutTtlSecs": storage.presign_put_ttl_secs,
            "presignGetTtlSecs": storage.presign_get_ttl_secs,
            "maxUploadMb": storage.max_upload_mb,
            "maxImageMb": storage.max_image_mb,
            "maxVideoMb": storage.max_video_mb,
            "configured": storage.is_s3_configured(),
        },
        "auth": {
            "baseUrl": auth_cfg.base_url,
            "clientId": auth_cfg.client_id,
            "clientSecretSet": !auth_cfg.client_secret.trim().is_empty(),
            "poolId": auth_cfg.pool_id,
            "turnstileSiteKey": auth_cfg.turnstile_site_key,
        },
        "registration": {
            "mode": registration.mode,
            "inviteCode": registration.invite_code,
            "inviteCodes": registration.effective_invite_codes(),
        },
        "forum": {
            "boards": forum.boards,
            "categories": forum.categories,
        },
        "carousel": carousel,
        "rolePermissions": role_permissions,
    })))
}

async fn update_site_config(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<SiteSettings>,
) -> ApiResult<Json<Value>> {
    let user = require_permission(&state.pool, &state.config, &headers, "admin.access")?;
    require_csrf(&headers, &user)?;
    let saved = state
        .config
        .update_site_settings(input)
        .map_err(ApiError::BadRequest)?;
    Ok(Json(json!({
        "ok": true,
        "site": {
            "name": saved.name,
            "description": saved.description,
            "faviconUrl": saved.favicon_url,
            "logoUrl": saved.logo_url,
        }
    })))
}

async fn update_cors_config(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<CorsSettings>,
) -> ApiResult<Json<Value>> {
    let user = require_permission(&state.pool, &state.config, &headers, "admin.access")?;
    require_csrf(&headers, &user)?;
    let saved = state
        .config
        .update_cors_settings(input)
        .map_err(ApiError::BadRequest)?;
    Ok(Json(json!({
        "ok": true,
        "cors": { "allowedOrigins": saved.allowed_origins }
    })))
}

async fn update_storage_config(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(mut input): Json<StorageSettings>,
) -> ApiResult<Json<Value>> {
    let user = require_permission(&state.pool, &state.config, &headers, "admin.access")?;
    require_csrf(&headers, &user)?;
    // 留空 secret_access_key 时保留当前已配置的密钥，避免后台保存其他字段时误清
    if input.secret_access_key.trim().is_empty() {
        input.secret_access_key = state.config.get_storage().secret_access_key;
    }
    let saved = state
        .config
        .update_storage_settings(input)
        .map_err(ApiError::BadRequest)?;
    state.reload_r2();
    Ok(Json(json!({
        "ok": true,
        "mode": saved.mode,
        "configured": saved.is_s3_configured(),
    })))
}

async fn test_storage_config(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Option<Json<StorageSettings>>,
) -> ApiResult<Json<Value>> {
    let user = require_permission(&state.pool, &state.config, &headers, "admin.access")?;
    require_csrf(&headers, &user)?;
    let mut settings = body
        .map(|Json(s)| s)
        .unwrap_or_else(|| state.config.get_storage());
    if settings.secret_access_key.trim().is_empty() {
        settings.secret_access_key = state.config.get_storage().secret_access_key;
    }
    if !settings.is_s3_configured() {
        return Err(ApiError::BadRequest(
            "S3/R2 配置不完整，请填写 Endpoint、Bucket、Access Key ID 与 Secret Access Key。".into(),
        ));
    }
    let endpoint_lower = settings.endpoint.trim().to_ascii_lowercase();
    if !(endpoint_lower.starts_with("https://") || endpoint_lower.starts_with("http://")) {
        return Err(ApiError::BadRequest("Endpoint 必须以 http:// 或 https:// 开头。".into()));
    }
    let host_part = endpoint_lower
        .split("://")
        .nth(1)
        .unwrap_or("")
        .split('/')
        .next()
        .unwrap_or("")
        .split(':')
        .next()
        .unwrap_or("");
    if host_part == "169.254.169.254"
        || host_part.starts_with("169.254.")
        || (!state.config.server.dev_mode
            && (host_part == "localhost"
                || host_part == "127.0.0.1"
                || host_part == "[::1]"
                || host_part == "0.0.0.0"))
    {
        return Err(ApiError::BadRequest("不允许向内网元数据或回环地址发起存储测试请求。".into()));
    }
    let probe_client = R2Storage::from_settings(&settings);
    let probe_key = "SiteResource/.healthcheck";
    let payload = format!("ymtv-healthcheck-{}", Utc::now().timestamp()).into_bytes();
    probe_client
        .put_bytes(probe_key, "text/plain", payload)
        .await?;
    let _ = probe_client.delete_object(probe_key).await;
    Ok(Json(json!({
        "ok": true,
        "bucket": settings.bucket,
        "key": probe_key,
        "message": "S3/R2 连通性与读写权限测试通过"
    })))
}

async fn update_auth_config(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(mut input): Json<AuthSettings>,
) -> ApiResult<Json<Value>> {
    let user = require_permission(&state.pool, &state.config, &headers, "admin.access")?;
    require_csrf(&headers, &user)?;
    if input.client_secret.trim().is_empty() {
        input.client_secret = state.config.get_auth().client_secret;
    }
    let saved = state
        .config
        .update_auth_settings(input)
        .map_err(ApiError::BadRequest)?;
    Ok(Json(json!({
        "ok": true,
        "auth": {
            "baseUrl": saved.base_url,
            "clientId": saved.client_id,
            "clientSecretSet": !saved.client_secret.trim().is_empty(),
            "poolId": saved.pool_id,
            "turnstileSiteKey": saved.turnstile_site_key,
        }
    })))
}

async fn reload_config(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    let user = require_permission(&state.pool, &state.config, &headers, "admin.access")?;
    require_csrf(&headers, &user)?;
    state
        .config
        .reload_from_disk()
        .map_err(ApiError::BadRequest)?;
    state.reload_r2();
    Ok(Json(json!({
        "ok": true,
        "message": "已从 config.yaml 重新加载并热生效"
    })))
}

async fn backup_database(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let _user = require_permission(&state.pool, &state.config, &headers, "admin.access")?;
    let temp_path = std::env::temp_dir().join(format!("ymtv-backup-{}.sqlite", Uuid::new_v4()));
    let temp_path_str = temp_path.to_string_lossy().to_string();

    let snapshot_res = {
        let conn = state.pool.lock();
        if let Err(err) = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);") {
            tracing::warn!("WAL checkpoint before backup returned error: {}", err);
        }
        conn.execute("VACUUM INTO ?", params![&temp_path_str])
    };
    if let Err(err) = snapshot_res {
        let _ = std::fs::remove_file(&temp_path);
        return Err(ApiError::Internal(format!("生成数据库快照失败：{err}")));
    }

    let bytes = std::fs::read(&temp_path).map_err(|err| {
        let _ = std::fs::remove_file(&temp_path);
        ApiError::Internal(format!("读取数据库快照失败：{err}"))
    })?;
    let _ = std::fs::remove_file(&temp_path);

    let filename = format!("ymtv-backup-{}.sqlite", Utc::now().format("%Y%m%d-%H%M%S"));
    let disposition = format!("attachment; filename=\"{filename}\"");
    let mut response = Response::new(axum::body::Body::from(bytes));
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/x-sqlite3"),
    );
    if let Ok(val) = HeaderValue::from_str(&disposition) {
        response
            .headers_mut()
            .insert(header::CONTENT_DISPOSITION, val);
    }
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-store"),
    );
    Ok(response)
}

async fn backup_config(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let _user = require_permission(&state.pool, &state.config, &headers, "admin.access")?;
    let config_path = state.config.config_path();
    let bytes = std::fs::read(config_path)
        .map_err(|err| ApiError::Internal(format!("读取配置文件失败：{err}")))?;

    let filename = format!("config-backup-{}.yaml", Utc::now().format("%Y%m%d-%H%M%S"));
    let disposition = format!("attachment; filename=\"{filename}\"");
    let mut response = Response::new(axum::body::Body::from(bytes));
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/x-yaml; charset=utf-8"),
    );
    if let Ok(val) = HeaderValue::from_str(&disposition) {
        response
            .headers_mut()
            .insert(header::CONTENT_DISPOSITION, val);
    }
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-store"),
    );
    Ok(response)
}

async fn cleanup_uploads(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    let user = require_permission(&state.pool, &state.config, &headers, "admin.access")?;
    require_csrf(&headers, &user)?;
    let (removed_files, freed_bytes) =
        cleanup_all_orphan_media(&state.pool, &state.uploads_dir, &state.config.get_carousel_image_urls()).await?;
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
    let user = require_auth(&state.pool, &headers)?;
    Ok(Json(load_notifications(&state.pool, &user.member_id)?))
}

async fn unread_notification_count(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    let auth = current_auth(&state.pool, &headers)?;
    let unread_count: i64 = if let Some(user) = auth {
        state.pool.lock().query_row(
        "SELECT COUNT(*) FROM notifications WHERE recipient_id = ? AND is_read = 0",
        params![&user.member_id],
        |row| row.get(0),
    )?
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
    let user = require_auth(&state.pool, &headers)?;
    require_csrf(&headers, &user)?;
    state.pool.lock().execute(
        "UPDATE notifications SET is_read = 1 WHERE id = ? AND recipient_id = ?",
        params![&notification_id, &user.member_id],
    )?;
    Ok(Json(json!({ "ok": true })))
}

async fn mark_all_notifications(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    let user = require_auth(&state.pool, &headers)?;
    require_csrf(&headers, &user)?;
    state.pool.lock().execute(
        "UPDATE notifications SET is_read = 1 WHERE recipient_id = ? AND is_read = 0",
        params![&user.member_id],
    )?;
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

fn media_size_limit(state: &AppState, mime: &str) -> usize {
    let storage = state.config.get_storage();
    if mime.starts_with("video/") {
        storage.max_video_mb.max(1) * 1024 * 1024
    } else {
        storage.max_image_mb.max(1) * 1024 * 1024
    }
}

fn is_allowed_media_url(state: &AppState, url: &str) -> bool {
    if url.starts_with("/media/") || url.starts_with("/api/media/") || url.starts_with("/api/site-resource/") {
        return true;
    }
    if url.starts_with("https://assets.yunoi.online/") {
        return true;
    }
    if let Some(base) = state.r2().public_base_url() {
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
    let user = require_auth(&state.pool, &headers)?;
    require_csrf(&headers, &user)?;

    if !state.r2().is_configured() {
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
    let limit = media_size_limit(&state, &content_type);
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
    if matches!(kind, "carousel" | "site-resource" | "SiteResource")
        && !has_permission(&state.config, &user, "carousel.manage")
    {
        return Err(ApiError::Forbidden);
    }
    let key = R2Storage::build_object_key(kind, &user.member_id, extension);
    let upload_url = state.r2().presign_put(&key, &content_type).await?;
    let media_url = state.r2().canonical_media_url(&key);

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
    let user = require_auth(&state.pool, &headers)?;
    require_csrf(&headers, &user)?;

    let key = R2Storage::sanitize_object_key(&input.key)?;
    let expected_user_prefix = format!("userData/{}/", user.member_id);
    let is_site_resource = key.starts_with("SiteResource/");
    if is_site_resource {
        if !has_permission(&state.config, &user, "carousel.manage") {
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
    let limit = media_size_limit(&state, &content_type) as i64;
    if input.size <= 0 || input.size > limit {
        return Err(ApiError::BadRequest("文件大小超出限制。".into()));
    }

    let media_url = state.r2().canonical_media_url(&key);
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

    state.pool.lock().execute(
        "INSERT INTO uploads (id, member_id, filename, mime, size, media_url, original_media_url, transcode_status, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        params![Uuid::new_v4().to_string(), &user.member_id, &filename, &content_type, input.size, &media_url, &original_media_url, transcode_status, now_iso()],
    )?;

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
    if !state.r2().is_configured() && state.r2().public_base_url().is_none() {
        return Err(ApiError::NotFound("对象存储未配置。".into()));
    }
    let target = state.r2().presign_get(&key).await?;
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
    let row: Option<MediaInfoRow> = state.read_pool.lock().query_row(
        "SELECT original_media_url, transcode_status, transcode_error, variants_json
         FROM uploads
         WHERE media_url = ?
         ORDER BY created_at DESC
         LIMIT 1",
        params![url],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
    ).optional()?;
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
    if !state.r2().is_configured() && state.r2().public_base_url().is_none() {
        return Err(ApiError::NotFound("SiteResource 对象存储未配置。".into()));
    }
    let target = state.r2().presign_get(&key).await?;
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
    let user = require_auth(&state.pool, &headers)?;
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
                let limit = media_size_limit(&state, &content_type);
                let mut field = field;
                let mut bytes: Vec<u8> = Vec::new();
                while let Some(chunk) = field
                    .chunk()
                    .await
                    .map_err(|error| ApiError::BadRequest(error.to_string()))?
                {
                    if bytes.len().saturating_add(chunk.len()) > limit {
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
                    bytes.extend_from_slice(&chunk);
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

    if matches!(kind.as_str(), "carousel" | "site-resource" | "SiteResource")
        && !has_permission(&state.config, &user, "carousel.manage")
    {
        return Err(ApiError::Forbidden);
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

    let media_url = if state.r2().is_configured() {
        let key = R2Storage::build_object_key(&kind, &user.member_id, extension);
        state.r2().put_bytes(&key, &content_type, bytes).await?;
        state.r2().canonical_media_url(&key)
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

    state.pool.lock().execute(
        "INSERT INTO uploads (id, member_id, filename, mime, size, media_url, original_media_url, transcode_status, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        params![Uuid::new_v4().to_string(), &user.member_id, &original_name, &content_type, size, &media_url, &original_url, transcode_status, now_iso()],
    )?;

    Ok(Json(json!({
        "url": media_url,
        "originalUrl": original_url,
        "transcodeStatus": transcode_status
    })))
}
