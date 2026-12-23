use std::{net::SocketAddr, path::Path, time::Duration};

use anyhow::Context;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};
use ymtv_server_lib::{config::AppConfig, create_app, db, seed, AppState};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // 1. 初始化结构化日志
    tracing_subscriber::registry()
        .with(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "ymtv_server=info,ymtv_server_lib=info,tower_http=warn".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    // 2. 加载配置（CONFIG_PATH -> config.yaml -> ../config.yaml -> ymtv.toml -> ../ymtv.toml）
    let config = AppConfig::load_from_file("config.yaml");

    // 3. 确保数据目录、数据库父目录与媒体目录就绪
    let data_dir = Path::new(&config.server.data_dir);
    std::fs::create_dir_all(data_dir)?;
    let db_path = Path::new(&config.server.database_path);
    if let Some(parent) = db_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    let uploads_dir = data_dir.join("userdata");
    std::fs::create_dir_all(&uploads_dir)?;

    // 4. 初始化 SQLite WAL 数据库连接与种子数据
    let pools = db::connect(db_path)?;
    seed::ensure_seed(&pools.write)?;

    let admin_count: i64 = pools.read.lock().query_row(
        "SELECT COUNT(*) FROM members WHERE role = 'super_admin' AND is_registered = 1 AND approval_status = 'approved'",
        [],
        |row| row.get(0),
    )?;

    // 5. 探测前端静态资源目录（支持 FRONTEND_DIST 覆盖，缺失时自动降级为纯 API 模式）
    let env_dist = std::env::var("FRONTEND_DIST").ok();
    let candidate_dist_paths = [
        env_dist.as_deref(),
        Some("frontend/dist"),
        Some("../frontend/dist"),
        Some("backend/dist"),
        Some("dist"),
    ];
    let dist_path = candidate_dist_paths
        .iter()
        .flatten()
        .find(|p| Path::new(p).join("index.html").is_file())
        .map(Path::new)
        .unwrap_or_else(|| Path::new("frontend/dist"))
        .to_path_buf();

    let state = AppState::new(
        pools.write,
        pools.read,
        dist_path.clone(),
        uploads_dir.clone(),
        config.clone(),
    );

    // 6. 定时将内存浏览量增量刷盘
    let flush_state = state.clone();
    let flush_handle = tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(30));
        interval.tick().await;
        loop {
            interval.tick().await;
            flush_state.flush_view_counts().await;
        }
    });

    let shutdown_state = state.clone();
    let app = create_app(state, &dist_path);

    let addr: SocketAddr = config
        .server
        .listen_addr
        .parse()
        .with_context(|| format!("非法的监听地址: {}", config.server.listen_addr))?;

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .with_context(|| format!("无法监听 {addr}"))?;

    tracing::info!("YMTV listening on http://{}", addr);
    tracing::info!("public_url: {}", config.server.public_url);
    tracing::info!("frontend: {}", dist_path.display());
    tracing::info!("database: {}", db_path.display());
    tracing::info!("userdata: {}", uploads_dir.display());
    if admin_count == 0 {
        tracing::warn!("当前没有可用的超级管理员，请通过 YunoPass 登录并在数据库中赋予 super_admin 角色");
    }

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    flush_handle.abort();
    shutdown_state.flush_view_counts().await;
    if let Err(err) = shutdown_state
        .pool
        .lock()
        .execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")
    {
        tracing::warn!(error = %err, "WAL checkpoint on shutdown failed");
    } else {
        tracing::info!("flushed pending view counts and checkpointed WAL, shutdown complete");
    }
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut sigterm) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            sigterm.recv().await;
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    tracing::info!("shutting down");
}
