//! YMTV 核心库：导出应用状态与路由装配函数（供二进制与集成测试复用）

pub mod auth;
pub mod config;
pub mod db;
pub mod error;
pub mod handlers;
pub mod middleware;
pub mod models;
pub mod seed;
pub mod state;
pub mod storage;

use std::path::Path;

use axum::{
    extract::DefaultBodyLimit,
    http::{header, HeaderName, HeaderValue, Method, StatusCode},
    middleware::{from_fn, from_fn_with_state},
    response::{Html, IntoResponse},
    routing::get,
    Router,
};
use tower_http::{
    compression::CompressionLayer,
    cors::{AllowOrigin, CorsLayer},
    services::{ServeDir, ServeFile},
    set_header::SetResponseHeaderLayer,
    trace::TraceLayer,
};

pub use state::AppState;

pub fn create_app(state: AppState, dist_path: &Path) -> Router {
    let cors_config = state.config.clone();
    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::predicate(move |origin: &HeaderValue, _parts| {
            let Ok(origin_str) = origin.to_str() else {
                return false;
            };
            let normalized = origin_str.trim().trim_end_matches('/').to_ascii_lowercase();
            cors_config
                .allowed_cors_origins()
                .iter()
                .any(|allowed| allowed == &normalized)
        }))
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([
            header::AUTHORIZATION,
            header::CONTENT_TYPE,
            header::ACCEPT,
            header::ORIGIN,
            HeaderName::from_static("x-csrf-token"),
        ])
        .allow_credentials(true);

    let media_router = Router::new()
        .nest_service("/media", ServeDir::new(&state.uploads_dir))
        .layer(SetResponseHeaderLayer::if_not_present(
            HeaderName::from_static("cache-control"),
            HeaderValue::from_static("public, max-age=31536000, immutable"),
        ));

    let body_limit_bytes = state.config.get_storage().max_upload_mb.max(1) * 1024 * 1024;
    let dist_index = dist_path.join("index.html");

    let api_limiter = middleware::RateLimiter::new(120, 60);
    let api_router = handlers::router().layer(from_fn_with_state(
        api_limiter,
        middleware::rate_limit_middleware,
    ));

    let base_router = if dist_index.is_file() {
        let static_service = ServeDir::new(dist_path).fallback(ServeFile::new(dist_index));
        Router::new()
            .nest("/api", api_router)
            .merge(media_router)
            .fallback_service(static_service)
    } else {
        Router::new()
            .route("/", get(standalone_fallback))
            .nest("/api", api_router)
            .merge(media_router)
            .fallback(standalone_fallback)
    };

    base_router
        .with_state(state)
        .layer(from_fn(middleware::security_headers_middleware))
        .layer(cors)
        .layer(DefaultBodyLimit::max(body_limit_bytes))
        .layer(CompressionLayer::new())
        .layer(TraceLayer::new_for_http())
}

async fn standalone_fallback() -> impl IntoResponse {
    (
        StatusCode::OK,
        Html(
            "<!doctype html><html><head><meta charset=\"utf-8\"><title>YMTV API</title></head>\
             <body><h1>YMTV API Ready</h1><p>Frontend bundle not detected. Query <code>/api/health</code> for service status.</p></body></html>",
        ),
    )
}
