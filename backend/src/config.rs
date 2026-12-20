//! 配置管理模块：多路径搜索 YAML/TOML、环境变量覆盖及原子落盘

use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    sync::{Arc, RwLock},
};

use serde::{Deserialize, Serialize};

fn default_listen_addr() -> String {
    "0.0.0.0:8192".to_string()
}

fn default_public_url() -> String {
    "http://localhost:8192".to_string()
}

fn default_data_dir() -> String {
    "./data".to_string()
}

fn default_database_path() -> String {
    "./data/ymtv.sqlite".to_string()
}

fn default_max_upload_mb() -> usize {
    60
}

fn default_max_image_mb() -> usize {
    12
}

fn default_max_video_mb() -> usize {
    50
}

fn default_r2_bucket() -> String {
    "ymtv-data".to_string()
}

fn default_r2_region() -> String {
    "auto".to_string()
}

fn default_presign_put_ttl() -> u64 {
    600
}

fn default_presign_get_ttl() -> u64 {
    900
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ServerSettings {
    #[serde(default = "default_listen_addr")]
    pub listen_addr: String,
    #[serde(default = "default_public_url")]
    pub public_url: String,
    #[serde(default = "default_data_dir")]
    pub data_dir: String,
    #[serde(default = "default_database_path")]
    pub database_path: String,
    #[serde(default)]
    pub secure_cookies: bool,
    #[serde(default)]
    pub dev_mode: bool,
}

impl Default for ServerSettings {
    fn default() -> Self {
        Self {
            listen_addr: default_listen_addr(),
            public_url: default_public_url(),
            data_dir: default_data_dir(),
            database_path: default_database_path(),
            secure_cookies: false,
            dev_mode: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct CorsSettings {
    #[serde(default)]
    pub allowed_origins: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct StorageSettings {
    #[serde(default = "default_max_upload_mb")]
    pub max_upload_mb: usize,
    #[serde(default = "default_max_image_mb")]
    pub max_image_mb: usize,
    #[serde(default = "default_max_video_mb")]
    pub max_video_mb: usize,
    #[serde(default)]
    pub r2_endpoint: String,
    #[serde(default = "default_r2_bucket")]
    pub r2_bucket: String,
    #[serde(default)]
    pub r2_site_resource_bucket: String,
    #[serde(default = "default_r2_region")]
    pub r2_region: String,
    #[serde(default)]
    pub r2_access_key_id: String,
    #[serde(default)]
    pub r2_secret_access_key: String,
    #[serde(default)]
    pub r2_public_base_url: String,
    #[serde(default = "default_presign_put_ttl")]
    pub presign_put_ttl_secs: u64,
    #[serde(default = "default_presign_get_ttl")]
    pub presign_get_ttl_secs: u64,
}

impl Default for StorageSettings {
    fn default() -> Self {
        Self {
            max_upload_mb: default_max_upload_mb(),
            max_image_mb: default_max_image_mb(),
            max_video_mb: default_max_video_mb(),
            r2_endpoint: String::new(),
            r2_bucket: default_r2_bucket(),
            r2_site_resource_bucket: String::new(),
            r2_region: default_r2_region(),
            r2_access_key_id: String::new(),
            r2_secret_access_key: String::new(),
            r2_public_base_url: String::new(),
            presign_put_ttl_secs: default_presign_put_ttl(),
            presign_get_ttl_secs: default_presign_get_ttl(),
        }
    }
}

fn default_yunopass_base_url() -> String {
    "https://account.yunoi.online".to_string()
}

fn default_yunopass_client_id() -> String {
    "YMTV-web".to_string()
}

fn default_yunopass_pool_id() -> String {
    "YMTV".to_string()
}

fn default_turnstile_site_key() -> String {
    "0x4AAAAAAG3ZZxwz4JVsfHbH".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct YunoPassSettings {
    #[serde(default = "default_yunopass_base_url")]
    pub base_url: String,
    #[serde(default = "default_yunopass_client_id")]
    pub client_id: String,
    #[serde(default)]
    pub client_secret: String,
    #[serde(default = "default_yunopass_pool_id")]
    pub pool_id: String,
    #[serde(default = "default_turnstile_site_key")]
    pub turnstile_site_key: String,
}

impl Default for YunoPassSettings {
    fn default() -> Self {
        Self {
            base_url: default_yunopass_base_url(),
            client_id: default_yunopass_client_id(),
            client_secret: String::new(),
            pool_id: default_yunopass_pool_id(),
            turnstile_site_key: default_turnstile_site_key(),
        }
    }
}

#[derive(Debug, Clone)]
struct RuntimeState {
    config_path: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub server: ServerSettings,
    pub cors: CorsSettings,
    pub storage: StorageSettings,
    pub yunopass: YunoPassSettings,
    #[serde(skip)]
    runtime_state: Option<Arc<RwLock<RuntimeState>>>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            server: ServerSettings::default(),
            cors: CorsSettings {
                allowed_origins: vec![
                    "http://localhost:8192".to_string(),
                    "https://ymtv.yunoi.online".to_string(),
                ],
            },
            storage: StorageSettings::default(),
            yunopass: YunoPassSettings::default(),
            runtime_state: Some(Arc::new(RwLock::new(RuntimeState {
                config_path: PathBuf::from("config.yaml"),
            }))),
        }
    }
}

/// 兼容旧版 ymtv.toml 结构
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct LegacyTomlConfig {
    server: LegacyServerConfig,
    paths: LegacyPathsConfig,
}

#[derive(Debug, Deserialize)]
#[serde(default)]
struct LegacyServerConfig {
    host: String,
    port: u16,
    secure_cookies: bool,
}

impl Default for LegacyServerConfig {
    fn default() -> Self {
        Self {
            host: "0.0.0.0".to_string(),
            port: 8192,
            secure_cookies: false,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(default)]
struct LegacyPathsConfig {
    database: String,
}

impl Default for LegacyPathsConfig {
    fn default() -> Self {
        Self {
            database: "./data/ymtv.sqlite".to_string(),
        }
    }
}

impl AppConfig {
    pub fn load_from_file<P: AsRef<Path>>(preferred_path: P) -> Self {
        let preferred_buf = preferred_path.as_ref().to_path_buf();
        let candidate_paths = [
            std::env::var("CONFIG_PATH").ok().map(PathBuf::from),
            Some(preferred_buf.clone()),
            Some(PathBuf::from("config.yaml")),
            Some(PathBuf::from("../config.yaml")),
            Some(PathBuf::from("ymtv.toml")),
            Some(PathBuf::from("../ymtv.toml")),
        ];

        let mut loaded: Option<(AppConfig, PathBuf)> = None;
        for candidate in candidate_paths.into_iter().flatten() {
            if !candidate.is_file() {
                continue;
            }
            let Ok(raw) = fs::read_to_string(&candidate) else {
                continue;
            };
            let ext = candidate
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let parsed = if ext == "toml" {
                toml::from_str::<LegacyTomlConfig>(&raw).ok().map(|legacy| {
                    let mut cfg = AppConfig::default();
                    cfg.server.listen_addr = format!("{}:{}", legacy.server.host, legacy.server.port);
                    cfg.server.secure_cookies = legacy.server.secure_cookies;
                    cfg.server.database_path = legacy.paths.database;
                    cfg
                })
            } else {
                serde_yaml::from_str::<AppConfig>(&raw).ok()
            };
            if let Some(mut cfg) = parsed {
                cfg.runtime_state = Some(Arc::new(RwLock::new(RuntimeState {
                    config_path: candidate.clone(),
                })));
                loaded = Some((cfg, candidate));
                break;
            }
        }

        let (mut config, resolved_path) = loaded.unwrap_or_else(|| {
            let cfg = AppConfig::default();
            let target = preferred_buf;
            if let Ok(yaml) = serde_yaml::to_string(&cfg) {
                let _ = write_file_atomic(&target, yaml.as_bytes());
            }
            (cfg, target)
        });

        config.set_config_path(&resolved_path);
        config.apply_env_overrides();
        config
    }

    pub fn set_config_path<P: AsRef<Path>>(&mut self, path: P) {
        if let Some(ref rt) = self.runtime_state {
            if let Ok(mut guard) = rt.write() {
                guard.config_path = path.as_ref().to_path_buf();
            }
        }
    }

    pub fn apply_env_overrides(&mut self) {
        if let Some(v) = non_empty_env("LISTEN_ADDR") {
            self.server.listen_addr = v;
        } else if let (Some(host), Some(port)) = (non_empty_env("APP_HOST"), non_empty_env("APP_PORT")) {
            self.server.listen_addr = format!("{}:{}", host, port);
        }
        if let Some(v) = non_empty_env("PUBLIC_URL") {
            self.server.public_url = v;
        } else if let Some(v) = non_empty_env("FRONTEND_ORIGIN") {
            self.server.public_url = v;
        }
        if let Some(v) = non_empty_env("DATA_DIR") {
            self.server.data_dir = v.clone();
            if self.server.database_path == "./data/ymtv.sqlite" {
                self.server.database_path = format!("{}/ymtv.sqlite", v.trim_end_matches('/'));
            }
        }
        if let Some(v) = non_empty_env("DATABASE_PATH") {
            self.server.database_path = v;
        }
        if let Some(v) = non_empty_env("DEV_MODE") {
            self.server.dev_mode = matches!(v.to_ascii_lowercase().as_str(), "1" | "true" | "yes");
        }
        if let Some(v) = non_empty_env("SECURE_COOKIES") {
            self.server.secure_cookies =
                matches!(v.to_ascii_lowercase().as_str(), "1" | "true" | "yes");
        }
        if let Some(v) = non_empty_env("CORS_ALLOWED_ORIGINS") {
            self.cors.allowed_origins = v
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
        }
        if let Some(v) = non_empty_env("R2_ENDPOINT") {
            self.storage.r2_endpoint = v;
        }
        if let Some(v) = non_empty_env("R2_BUCKET_NAME") {
            self.storage.r2_bucket = v;
        }
        if let Some(v) = non_empty_env("R2_SITE_RESOURCE_BUCKET") {
            self.storage.r2_site_resource_bucket = v;
        }
        if let Some(v) = non_empty_env("R2_REGION") {
            self.storage.r2_region = v;
        }
        if let Some(v) = non_empty_env("R2_ACCESS_KEY_ID") {
            self.storage.r2_access_key_id = v;
        }
        if let Some(v) = non_empty_env("R2_SECRET_ACCESS_KEY") {
            self.storage.r2_secret_access_key = v;
        }
        if let Ok(v) = std::env::var("R2_PUBLIC_BASE_URL") {
            let trimmed = v.trim().to_string();
            if !trimmed.is_empty() {
                self.storage.r2_public_base_url = trimmed;
            }
        }
        if let Some(v) = non_empty_env("YUNOPASS_BASE_URL") {
            self.yunopass.base_url = v.trim_end_matches('/').to_string();
        }
        if let Some(v) = non_empty_env("YUNOPASS_CLIENT_ID") {
            self.yunopass.client_id = v;
        }
        if let Some(v) = non_empty_env("YUNOPASS_CLIENT_SECRET") {
            self.yunopass.client_secret = v;
        }
        if let Some(v) = non_empty_env("YUNOPASS_POOL_ID") {
            self.yunopass.pool_id = v;
        }
        if let Some(v) = non_empty_env("TURNSTILE_SITE_KEY") {
            self.yunopass.turnstile_site_key = v;
        }
    }

    pub fn allowed_cors_origins(&self) -> Vec<String> {
        let mut origins: Vec<String> = Vec::new();
        for raw in std::iter::once(&self.server.public_url).chain(self.cors.allowed_origins.iter())
        {
            let norm = raw.trim().trim_end_matches('/').to_ascii_lowercase();
            if !norm.is_empty() && !origins.contains(&norm) {
                origins.push(norm);
            }
        }
        origins
    }

    pub fn save_atomic(&self) -> std::io::Result<()> {
        let path = self
            .runtime_state
            .as_ref()
            .and_then(|rt| rt.read().ok().map(|g| g.config_path.clone()))
            .unwrap_or_else(|| PathBuf::from("config.yaml"));
        let yaml = serde_yaml::to_string(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        write_file_atomic(&path, yaml.as_bytes())
    }
}

fn non_empty_env(key: &str) -> Option<String> {
    std::env::var(key)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// 原子写回配置文件；若遇到单文件 Docker bind mount 的 EBUSY/EXDEV，则回退为同 inode 截断覆写
pub fn write_file_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let tmp_path = path.with_file_name(format!(
        "{}.tmp.{}",
        path.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("config.yaml"),
        uuid::Uuid::new_v4()
    ));
    {
        let mut tmp = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&tmp_path)?;
        tmp.write_all(bytes)?;
        tmp.sync_all()?;
    }

    match fs::rename(&tmp_path, path) {
        Ok(()) => Ok(()),
        Err(err) => {
            let _ = fs::remove_file(&tmp_path);
            let raw_os = err.raw_os_error();
            // EBUSY (16) or EXDEV (18) on Docker single-file bind mount
            if matches!(raw_os, Some(16) | Some(18)) {
                let mut file = OpenOptions::new()
                    .create(true)
                    .write(true)
                    .truncate(true)
                    .open(path)?;
                file.write_all(bytes)?;
                file.sync_all()?;
                Ok(())
            } else {
                Err(err)
            }
        }
    }
}
