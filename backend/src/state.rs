//! 应用共享状态（AppState）与内存态视图计数/登录限流容器

use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Instant,
};

use sqlx::SqlitePool;

use crate::{config::AppConfig, storage::R2Storage};

#[derive(Debug, Clone)]
pub struct LoginAttempt {
    pub failures: u32,
    pub first_failure: Instant,
}

#[derive(Clone)]
pub struct AppState {
    pub pool: SqlitePool,
    pub read_pool: SqlitePool,
    pub frontend_dir: PathBuf,
    pub uploads_dir: PathBuf,
    pub secure_cookies: bool,
    pub config: AppConfig,
    pub r2: R2Storage,
    pub login_attempts: Arc<Mutex<HashMap<String, LoginAttempt>>>,
    pending_views: Arc<Mutex<HashMap<String, i64>>>,
}

impl AppState {
    pub fn new(
        pool: SqlitePool,
        read_pool: SqlitePool,
        frontend_dir: PathBuf,
        uploads_dir: PathBuf,
        config: AppConfig,
    ) -> Self {
        let secure_cookies = config.server.secure_cookies;
        let r2 = R2Storage::from_settings(&config.storage);
        Self {
            pool,
            read_pool,
            frontend_dir,
            uploads_dir,
            secure_cookies,
            config,
            r2,
            login_attempts: Arc::new(Mutex::new(HashMap::new())),
            pending_views: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// 记录帖子浏览量增量（内存中聚合，定时刷盘以减少 SQLite 写锁争用）
    pub fn record_note_view(&self, note_id: &str) -> i64 {
        let mut views = self.pending_views.lock().unwrap_or_else(|p| p.into_inner());
        let entry = views.entry(note_id.to_string()).or_insert(0);
        *entry += 1;
        *entry
    }

    /// 将内存中累计的浏览量增量批量写入 SQLite
    pub async fn flush_view_counts(&self) {
        let snapshot: Vec<(String, i64)> = {
            let mut views = self.pending_views.lock().unwrap_or_else(|p| p.into_inner());
            if views.is_empty() {
                return;
            }
            views.drain().collect()
        };

        for (note_id, delta) in snapshot {
            if delta <= 0 {
                continue;
            }
            if let Err(err) = sqlx::query("UPDATE notes SET view_count = view_count + ? WHERE id = ?")
                .bind(delta)
                .bind(&note_id)
                .execute(&self.pool)
                .await
            {
                tracing::warn!(note_id = %note_id, delta, error = %err, "flush view count failed");
            }
        }
    }
}
