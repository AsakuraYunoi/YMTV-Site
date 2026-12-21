//! 应用共享状态（AppState）与内存态视图计数/登录限流/可热重载对象存储容器

use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex, RwLock},
    time::Instant,
};

use crate::{config::AppConfig, db::SqliteDb, storage::R2Storage};

#[derive(Debug, Clone)]
pub struct LoginAttempt {
    pub failures: u32,
    pub first_failure: Instant,
}

#[derive(Clone)]
pub struct AppState {
    pub pool: SqliteDb,
    pub read_pool: SqliteDb,
    pub frontend_dir: PathBuf,
    pub uploads_dir: PathBuf,
    pub secure_cookies: bool,
    pub config: AppConfig,
    r2: Arc<RwLock<R2Storage>>,
    pub login_attempts: Arc<Mutex<HashMap<String, LoginAttempt>>>,
    pending_views: Arc<Mutex<HashMap<String, i64>>>,
}

impl AppState {
    pub fn new(
        pool: SqliteDb,
        read_pool: SqliteDb,
        frontend_dir: PathBuf,
        uploads_dir: PathBuf,
        config: AppConfig,
    ) -> Self {
        let secure_cookies = config.server.secure_cookies;
        let r2 = R2Storage::from_settings(&config.get_storage());
        Self {
            pool,
            read_pool,
            frontend_dir,
            uploads_dir,
            secure_cookies,
            config,
            r2: Arc::new(RwLock::new(r2)),
            login_attempts: Arc::new(Mutex::new(HashMap::new())),
            pending_views: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// 获取当前活跃的对象存储客户端（支持后台热更新后立即生效）
    pub fn r2(&self) -> R2Storage {
        self.r2
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }

    /// 根据最新 config.storage 重建并热替换对象存储客户端
    pub fn reload_r2(&self) {
        let next = R2Storage::from_settings(&self.config.get_storage());
        let mut guard = self.r2.write().unwrap_or_else(|p| p.into_inner());
        *guard = next;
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

        let result = {
            let mut conn = self.pool.lock();
            let outcome = match conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate) {
                Ok(tx) => {
                    let mut applied = Vec::with_capacity(snapshot.len());
                    let mut failed = Vec::new();
                    for (note_id, delta) in snapshot {
                        if delta <= 0 {
                            continue;
                        }
                        if let Err(err) = tx.execute(
                            "UPDATE notes SET view_count = view_count + ? WHERE id = ?",
                            rusqlite::params![delta, &note_id],
                        ) {
                            tracing::warn!(note_id = %note_id, delta, error = %err, "flush view count failed");
                            failed.push((note_id, delta));
                        } else {
                            applied.push((note_id, delta));
                        }
                    }
                    Ok((applied, failed, tx.commit().err()))
                }
                Err(err) => Err((err, snapshot)),
            };
            outcome
        };

        match result {
            Ok((applied, failed, Some(err))) => {
                tracing::warn!(error = %err, "flush view counts commit failed; restoring pending counts");
                self.restore_pending_views(applied);
                self.restore_pending_views(failed);
            }
            Ok((_, failed, None)) if !failed.is_empty() => {
                self.restore_pending_views(failed);
            }
            Ok(_) => {}
            Err((err, snapshot)) => {
                tracing::warn!(error = %err, "flush view counts begin tx failed; restoring pending counts");
                self.restore_pending_views(snapshot);
            }
        }
    }

    fn restore_pending_views(&self, items: Vec<(String, i64)>) {
        if items.is_empty() {
            return;
        }
        let mut views = self.pending_views.lock().unwrap_or_else(|p| p.into_inner());
        for (note_id, delta) in items {
            if delta > 0 {
                *views.entry(note_id).or_insert(0) += delta;
            }
        }
    }
}
