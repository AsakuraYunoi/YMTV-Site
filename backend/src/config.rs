//! 配置管理模块：多路径加载 config.yaml、环境变量覆盖、运行时热重载及带注释原子落盘（仿照 YunoPass 设计）

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    sync::{Arc, RwLock},
};

use serde::{Deserialize, Serialize};

use crate::models::{CarouselSlideDto, EquipmentBrand, ForumBoardDef};

fn default_site_name() -> String {
    "育明电视台 YMTV".to_string()
}

fn default_site_description() -> String {
    "育明电视台 YMTV 是大连育明高级中学的校园媒体实践平台，记录校园重要时刻，分享影像作品。".to_string()
}

fn default_site_favicon() -> String {
    "/api/site-resource/favicon.png".to_string()
}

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

fn default_storage_mode() -> String {
    "s3".to_string()
}

fn default_storage_region() -> String {
    "auto".to_string()
}

fn default_storage_bucket() -> String {
    "ymtv-data".to_string()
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

fn default_presign_put_ttl() -> u64 {
    600
}

fn default_presign_get_ttl() -> u64 {
    900
}

fn default_auth_base_url() -> String {
    "https://account.yunoi.online".to_string()
}

fn default_auth_client_id() -> String {
    "YMTV-web".to_string()
}

fn default_auth_pool_id() -> String {
    "YMTV".to_string()
}

fn default_turnstile_site_key() -> String {
    "0x4AAAAAAG3ZZxwz4JVsfHbH".to_string()
}

fn default_registration_mode() -> String {
    "open".to_string()
}

fn default_invite_code() -> String {
    "YMTV2026".to_string()
}

pub fn default_forum_boards() -> Vec<ForumBoardDef> {
    vec![
        ForumBoardDef {
            name: "公告与版规".into(),
            description: "台内通知、招新公告与规范".into(),
        },
        ForumBoardDef {
            name: "成片展映".into(),
            description: "校园摄影、微电影与短片作品".into(),
        },
        ForumBoardDef {
            name: "活动筹备".into(),
            description: "策划讨论、机位招募与返图".into(),
        },
        ForumBoardDef {
            name: "技术交流".into(),
            description: "剪辑调色、灯光收音与航拍".into(),
        },
        ForumBoardDef {
            name: "器材讨论".into(),
            description: "相机镜头、稳定器与配装交流".into(),
        },
        ForumBoardDef {
            name: "台内灌水".into(),
            description: "幕后花絮与校园日常交流".into(),
        },
    ]
}

pub fn default_forum_categories() -> Vec<String> {
    vec![
        "风光",
        "夜景",
        "植物",
        "动物",
        "Vlog",
        "航拍",
        "视频",
        "采访",
        "文案",
        "剪辑",
        "趣闻",
        "延时摄影",
    ]
    .into_iter()
    .map(str::to_string)
    .collect()
}

/// 站点基础品牌与静态资源配置（支持后台热更新）
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SiteSettings {
    #[serde(default = "default_site_name")]
    pub name: String,
    #[serde(default = "default_site_description")]
    pub description: String,
    #[serde(default = "default_site_favicon", alias = "faviconUrl")]
    pub favicon_url: String,
    #[serde(default, alias = "logoUrl")]
    pub logo_url: String,
}

impl Default for SiteSettings {
    fn default() -> Self {
        Self {
            name: default_site_name(),
            description: default_site_description(),
            favicon_url: default_site_favicon(),
            logo_url: String::new(),
        }
    }
}

/// 服务监听地址、公网域名、数据目录与安全选项（修改需重启生效）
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

/// 跨域访问白名单配置（支持后台热更新，无需重启）
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct CorsSettings {
    #[serde(default, alias = "allowedOrigins")]
    pub allowed_origins: Vec<String>,
}

/// 对象存储（local / S3 兼容，如 Cloudflare R2）与上传大小限制
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct StorageSettings {
    #[serde(default = "default_storage_mode")]
    pub mode: String,
    #[serde(default, alias = "r2_endpoint")]
    pub endpoint: String,
    #[serde(default = "default_storage_region", alias = "r2_region")]
    pub region: String,
    #[serde(default = "default_storage_bucket", alias = "r2_bucket")]
    pub bucket: String,
    #[serde(default, alias = "r2_site_resource_bucket", alias = "siteResourceBucket")]
    pub site_resource_bucket: String,
    #[serde(default, alias = "r2_access_key_id", alias = "accessKeyId")]
    pub access_key_id: String,
    #[serde(default, alias = "r2_secret_access_key", alias = "secretAccessKey")]
    pub secret_access_key: String,
    #[serde(default, alias = "r2_public_base_url", alias = "publicUrl")]
    pub public_url: String,
    #[serde(default = "default_presign_put_ttl", alias = "presignPutTtlSecs")]
    pub presign_put_ttl_secs: u64,
    #[serde(default = "default_presign_get_ttl", alias = "presignGetTtlSecs")]
    pub presign_get_ttl_secs: u64,
    #[serde(default = "default_max_upload_mb", alias = "maxUploadMb")]
    pub max_upload_mb: usize,
    #[serde(default = "default_max_image_mb", alias = "maxImageMb")]
    pub max_image_mb: usize,
    #[serde(default = "default_max_video_mb", alias = "maxVideoMb")]
    pub max_video_mb: usize,
}

impl StorageSettings {
    pub fn is_s3_enabled(&self) -> bool {
        matches!(
            self.mode.trim().to_ascii_lowercase().as_str(),
            "s3" | "r2"
        )
    }

    pub fn is_s3_configured(&self) -> bool {
        self.is_s3_enabled()
            && !self.endpoint.trim().is_empty()
            && !self.bucket.trim().is_empty()
            && !self.access_key_id.trim().is_empty()
            && !self.secret_access_key.trim().is_empty()
    }
}

impl Default for StorageSettings {
    fn default() -> Self {
        Self {
            mode: default_storage_mode(),
            endpoint: String::new(),
            region: default_storage_region(),
            bucket: default_storage_bucket(),
            site_resource_bucket: String::new(),
            access_key_id: String::new(),
            secret_access_key: String::new(),
            public_url: String::new(),
            presign_put_ttl_secs: default_presign_put_ttl(),
            presign_get_ttl_secs: default_presign_get_ttl(),
            max_upload_mb: default_max_upload_mb(),
            max_image_mb: default_max_image_mb(),
            max_video_mb: default_max_video_mb(),
        }
    }
}

/// 统一身份认证服务配置（生产连 https://account.yunoi.online，本地开发填 http://127.0.0.1:1314）
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AuthSettings {
    #[serde(default = "default_auth_base_url", alias = "baseUrl")]
    pub base_url: String,
    #[serde(default = "default_auth_client_id", alias = "clientId")]
    pub client_id: String,
    #[serde(default, alias = "clientSecret")]
    pub client_secret: String,
    #[serde(default = "default_auth_pool_id", alias = "poolId")]
    pub pool_id: String,
    #[serde(default = "default_turnstile_site_key", alias = "turnstileSiteKey")]
    pub turnstile_site_key: String,
}

impl Default for AuthSettings {
    fn default() -> Self {
        Self {
            base_url: default_auth_base_url(),
            client_id: default_auth_client_id(),
            client_secret: String::new(),
            pool_id: default_auth_pool_id(),
            turnstile_site_key: default_turnstile_site_key(),
        }
    }
}

/// 成员注册策略配置
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct RegistrationSettings {
    /// open: 自由注册 | invite: 邀请码注册 | approval: 注册需管理员审核
    #[serde(default = "default_registration_mode")]
    pub mode: String,
    /// 兼容旧版单邀请码字段（优先使用 invite_codes）
    #[serde(default = "default_invite_code")]
    pub invite_code: String,
    /// 多个预配置入台邀请码（任意匹配即可直接成为电视台成员）
    #[serde(default)]
    pub invite_codes: Vec<String>,
}

impl RegistrationSettings {
    pub fn effective_invite_codes(&self) -> Vec<String> {
        let mut codes: Vec<String> = Vec::new();
        for raw in self.invite_codes.iter().chain(std::iter::once(&self.invite_code)) {
            let trimmed = raw.trim();
            if !trimmed.is_empty() && !codes.iter().any(|c| c == trimmed) {
                codes.push(trimmed.to_string());
            }
        }
        codes
    }

    pub fn matches_invite_code(&self, provided: &str) -> bool {
        let trimmed = provided.trim().as_bytes();
        if trimmed.is_empty() {
            return false;
        }
        let mut matched = false;
        for code in self.effective_invite_codes() {
            let expected = code.as_bytes();
            if expected.len() == trimmed.len() {
                let mut diff = 0_u8;
                for (a, b) in expected.iter().zip(trimmed.iter()) {
                    diff |= a ^ b;
                }
                if diff == 0 {
                    matched = true;
                }
            }
        }
        matched
    }
}

impl Default for RegistrationSettings {
    fn default() -> Self {
        Self {
            mode: default_registration_mode(),
            invite_code: default_invite_code(),
            invite_codes: vec![default_invite_code()],
        }
    }
}

/// 论坛板块与标签分类配置
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ForumSettings {
    #[serde(default = "default_forum_boards")]
    pub boards: Vec<ForumBoardDef>,
    #[serde(default = "default_forum_categories")]
    pub categories: Vec<String>,
}

impl Default for ForumSettings {
    fn default() -> Self {
        Self {
            boards: default_forum_boards(),
            categories: default_forum_categories(),
        }
    }
}

#[derive(Debug, Clone, Default)]
struct RuntimeState {
    config_path: PathBuf,
    site: Option<SiteSettings>,
    cors: Option<CorsSettings>,
    storage: Option<StorageSettings>,
    auth: Option<AuthSettings>,
    registration: Option<RegistrationSettings>,
    forum: Option<ForumSettings>,
    carousel: Option<Vec<CarouselSlideDto>>,
    role_permissions: Option<HashMap<String, Vec<String>>>,
    equipment_catalog: Option<Vec<EquipmentBrand>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub site: SiteSettings,
    pub server: ServerSettings,
    pub cors: CorsSettings,
    pub storage: StorageSettings,
    #[serde(alias = "yunopass")]
    pub auth: AuthSettings,
    pub registration: RegistrationSettings,
    pub forum: ForumSettings,
    /// 首页轮播图配置（留空时回退内置 seed.json 默认轮播）
    #[serde(default)]
    pub carousel: Vec<CarouselSlideDto>,
    /// 角色权限映射（留空时回退内置 seed.json 默认权限表）
    #[serde(default)]
    pub role_permissions: HashMap<String, Vec<String>>,
    /// 可选：自定义器材目录（留空或省略时自动使用内置 seed/equipment.json 默认目录）
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub equipment_catalog: Vec<EquipmentBrand>,
    #[serde(skip)]
    runtime_state: Option<Arc<RwLock<RuntimeState>>>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            site: SiteSettings::default(),
            server: ServerSettings::default(),
            cors: CorsSettings {
                allowed_origins: vec![
                    "http://localhost:8192".to_string(),
                    "https://ymtv.yunoi.online".to_string(),
                ],
            },
            storage: StorageSettings::default(),
            auth: AuthSettings::default(),
            registration: RegistrationSettings::default(),
            forum: ForumSettings::default(),
            carousel: crate::seed::default_carousel(),
            role_permissions: crate::seed::default_role_permissions(),
            equipment_catalog: Vec::new(),
            runtime_state: Some(Arc::new(RwLock::new(RuntimeState {
                config_path: PathBuf::from("config.yaml"),
                ..Default::default()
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
                match serde_yaml::from_str::<AppConfig>(&raw) {
                    Ok(c) => Some(c),
                    Err(err) => {
                        tracing::warn!("Failed to parse YAML {:?}: {}", candidate, err);
                        None
                    }
                }
            };
            if let Some(cfg) = parsed {
                tracing::info!("Loaded configuration from {:?}", candidate);
                loaded = Some((cfg, candidate));
                break;
            }
        }

        let (mut config, resolved_path) = loaded.unwrap_or_else(|| {
            let cfg = AppConfig::default();
            let target = preferred_buf;
            if let Ok(yaml) = render_commented_yaml(&cfg) {
                let _ = write_yaml_with_mount_fallback(&target, yaml.as_bytes());
                tracing::info!("Created default configuration at {:?}", target);
            }
            (cfg, target)
        });

        config.runtime_state = Some(Arc::new(RwLock::new(RuntimeState {
            config_path: resolved_path,
            ..Default::default()
        })));
        config.apply_env_overrides();
        config.normalize_defaults();
        config
    }

    fn normalize_defaults(&mut self) {
        if self.site.name.trim().is_empty() {
            self.site.name = default_site_name();
        }
        if !matches!(
            self.registration.mode.as_str(),
            "open" | "invite" | "approval"
        ) {
            self.registration.mode = default_registration_mode();
        }
        if self.forum.boards.is_empty() {
            self.forum.boards = default_forum_boards();
        }
        if self.forum.categories.is_empty() {
            self.forum.categories = default_forum_categories();
        }
        if self.carousel.is_empty() {
            self.carousel = crate::seed::default_carousel();
        }
        self.carousel.sort_by_key(|s| s.order);
        if self.role_permissions.is_empty() {
            self.role_permissions = crate::seed::default_role_permissions();
        }
        self.storage.mode = match self.storage.mode.trim().to_ascii_lowercase().as_str() {
            "local" => "local".to_string(),
            _ => "s3".to_string(),
        };
        if self.storage.region.trim().is_empty() {
            self.storage.region = default_storage_region();
        }
    }

    pub fn config_path(&self) -> PathBuf {
        self.runtime_state
            .as_ref()
            .and_then(|rt| rt.read().ok().map(|g| g.config_path.clone()))
            .unwrap_or_else(|| PathBuf::from("config.yaml"))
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
        } else if let (Some(host), Some(port)) =
            (non_empty_env("APP_HOST"), non_empty_env("APP_PORT"))
        {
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
        if let Some(v) = non_empty_env("STORAGE_MODE") {
            self.storage.mode = v;
        }
        if let Some(v) = non_empty_env("R2_ENDPOINT") {
            self.storage.endpoint = v;
        }
        if let Some(v) = non_empty_env("R2_BUCKET_NAME") {
            self.storage.bucket = v;
        }
        if let Some(v) = non_empty_env("R2_SITE_RESOURCE_BUCKET") {
            self.storage.site_resource_bucket = v;
        }
        if let Some(v) = non_empty_env("R2_REGION") {
            self.storage.region = v;
        }
        if let Some(v) = non_empty_env("R2_ACCESS_KEY_ID") {
            self.storage.access_key_id = v;
        }
        if let Some(v) = non_empty_env("R2_SECRET_ACCESS_KEY") {
            self.storage.secret_access_key = v;
        }
        if let Some(v) = non_empty_env("R2_PUBLIC_BASE_URL") {
            self.storage.public_url = v;
        }
        // 新命名 AUTH_* 优先，兼容旧版 YUNOPASS_*
        if let Some(v) = non_empty_env("AUTH_BASE_URL").or_else(|| non_empty_env("YUNOPASS_BASE_URL")) {
            self.auth.base_url = v.trim_end_matches('/').to_string();
        }
        if let Some(v) = non_empty_env("AUTH_CLIENT_ID").or_else(|| non_empty_env("YUNOPASS_CLIENT_ID")) {
            self.auth.client_id = v;
        }
        if let Some(v) = non_empty_env("AUTH_CLIENT_SECRET").or_else(|| non_empty_env("YUNOPASS_CLIENT_SECRET")) {
            self.auth.client_secret = v;
        }
        if let Some(v) = non_empty_env("AUTH_POOL_ID").or_else(|| non_empty_env("YUNOPASS_POOL_ID")) {
            self.auth.pool_id = v;
        }
        if let Some(v) = non_empty_env("TURNSTILE_SITE_KEY") {
            self.auth.turnstile_site_key = v;
        }
    }

    // ------------------------------------------------------------------------
    // 热重载运行时读取
    // ------------------------------------------------------------------------

    pub fn get_site(&self) -> SiteSettings {
        if let Some(ref rt) = self.runtime_state {
            if let Ok(guard) = rt.read() {
                if let Some(ref s) = guard.site {
                    return s.clone();
                }
            }
        }
        self.site.clone()
    }

    pub fn get_cors(&self) -> CorsSettings {
        if let Some(ref rt) = self.runtime_state {
            if let Ok(guard) = rt.read() {
                if let Some(ref c) = guard.cors {
                    return c.clone();
                }
            }
        }
        self.cors.clone()
    }

    pub fn get_storage(&self) -> StorageSettings {
        if let Some(ref rt) = self.runtime_state {
            if let Ok(guard) = rt.read() {
                if let Some(ref s) = guard.storage {
                    return s.clone();
                }
            }
        }
        self.storage.clone()
    }

    pub fn get_auth(&self) -> AuthSettings {
        if let Some(ref rt) = self.runtime_state {
            if let Ok(guard) = rt.read() {
                if let Some(ref a) = guard.auth {
                    return a.clone();
                }
            }
        }
        self.auth.clone()
    }

    pub fn get_registration(&self) -> RegistrationSettings {
        if let Some(ref rt) = self.runtime_state {
            if let Ok(guard) = rt.read() {
                if let Some(ref r) = guard.registration {
                    return r.clone();
                }
            }
        }
        self.registration.clone()
    }

    pub fn get_forum(&self) -> ForumSettings {
        if let Some(ref rt) = self.runtime_state {
            if let Ok(guard) = rt.read() {
                if let Some(ref f) = guard.forum {
                    return f.clone();
                }
            }
        }
        self.forum.clone()
    }

    pub fn get_carousel(&self) -> Vec<CarouselSlideDto> {
        let list = if let Some(ref rt) = self.runtime_state {
            rt.read().ok().and_then(|guard| guard.carousel.clone())
        } else {
            None
        };
        let mut slides = list.unwrap_or_else(|| self.carousel.clone());
        if slides.is_empty() {
            slides = crate::seed::default_carousel();
        }
        slides.sort_by_key(|s| s.order);
        slides
    }

    pub fn get_carousel_image_urls(&self) -> Vec<String> {
        self.get_carousel()
            .into_iter()
            .map(|s| s.image)
            .filter(|u| !u.trim().is_empty())
            .collect()
    }

    pub fn get_role_permissions(&self) -> HashMap<String, Vec<String>> {
        let map = if let Some(ref rt) = self.runtime_state {
            rt.read()
                .ok()
                .and_then(|guard| guard.role_permissions.clone())
        } else {
            None
        };
        let mut resolved = crate::seed::default_role_permissions();
        for (role, perms) in map.unwrap_or_else(|| self.role_permissions.clone()) {
            resolved.insert(role, perms);
        }
        resolved
    }

    pub fn get_equipment_catalog(&self) -> Vec<EquipmentBrand> {
        let custom = if let Some(ref rt) = self.runtime_state {
            rt.read()
                .ok()
                .and_then(|guard| guard.equipment_catalog.clone())
        } else {
            None
        };
        let list = custom.unwrap_or_else(|| self.equipment_catalog.clone());
        if list.is_empty() {
            crate::seed::default_equipment()
        } else {
            list
        }
    }

    pub fn allowed_cors_origins(&self) -> Vec<String> {
        let mut origins: Vec<String> = Vec::new();
        let cors = self.get_cors();
        for raw in std::iter::once(&self.server.public_url).chain(cors.allowed_origins.iter()) {
            let norm = raw.trim().trim_end_matches('/').to_ascii_lowercase();
            if !norm.is_empty() && !origins.contains(&norm) {
                origins.push(norm);
            }
        }
        origins
    }

    // ------------------------------------------------------------------------
    // 带注释原子持久化 & 热更新
    // ------------------------------------------------------------------------

    fn persist_locked(&self, state_snapshot: &RuntimeState) -> Result<(), String> {
        let path = &state_snapshot.config_path;

        let mut to_save = self.clone();
        to_save.site = state_snapshot
            .site
            .clone()
            .unwrap_or_else(|| self.site.clone());
        to_save.cors = state_snapshot
            .cors
            .clone()
            .unwrap_or_else(|| self.cors.clone());
        to_save.storage = state_snapshot
            .storage
            .clone()
            .unwrap_or_else(|| self.storage.clone());
        to_save.auth = state_snapshot
            .auth
            .clone()
            .unwrap_or_else(|| self.auth.clone());
        to_save.registration = state_snapshot
            .registration
            .clone()
            .unwrap_or_else(|| self.registration.clone());
        to_save.forum = state_snapshot
            .forum
            .clone()
            .unwrap_or_else(|| self.forum.clone());
        to_save.carousel = state_snapshot
            .carousel
            .clone()
            .unwrap_or_else(|| self.carousel.clone());
        to_save.role_permissions = state_snapshot
            .role_permissions
            .clone()
            .unwrap_or_else(|| self.role_permissions.clone());
        to_save.equipment_catalog = state_snapshot
            .equipment_catalog
            .clone()
            .unwrap_or_else(|| self.equipment_catalog.clone());
        to_save.runtime_state = None;

        let yaml = render_commented_yaml(&to_save)?;
        write_yaml_with_mount_fallback(path, yaml.as_bytes()).map_err(|e| e.to_string())?;
        tracing::info!("Persisted updated configuration to {:?}", path);
        Ok(())
    }

    pub fn update_site_settings(&self, mut site: SiteSettings) -> Result<SiteSettings, String> {
        site.name = site.name.trim().to_string();
        site.description = site.description.trim().to_string();
        site.favicon_url = site.favicon_url.trim().to_string();
        site.logo_url = site.logo_url.trim().to_string();

        if site.name.is_empty() || site.name.chars().count() > 60 {
            return Err("站点名称长度应为 1 至 60 个字符".to_string());
        }
        if site.description.chars().count() > 300 {
            return Err("站点简介不能超过 300 个字符".to_string());
        }
        for (label, url) in [("站点图标地址", site.favicon_url.as_str()), ("站点 Logo 地址", site.logo_url.as_str())] {
            if !url.is_empty()
                && (url.len() > 800
                    || !(url.starts_with('/')
                        || url.starts_with("https://")
                        || url.starts_with("http://")))
            {
                return Err(format!("{label}无效，仅支持站内路径或 http(s) 地址"));
            }
        }

        let Some(ref rt) = self.runtime_state else {
            return Err("No runtime state available".to_string());
        };
        let mut guard = rt.write().map_err(|e| e.to_string())?;
        let mut next = guard.clone();
        next.site = Some(site.clone());
        self.persist_locked(&next)?;
        *guard = next;
        Ok(site)
    }

    pub fn update_cors_settings(&self, mut cors: CorsSettings) -> Result<CorsSettings, String> {
        let mut cleaned = Vec::new();
        for raw in cors.allowed_origins {
            let trimmed = raw.trim().trim_end_matches('/').to_string();
            if trimmed.is_empty() {
                continue;
            }
            if trimmed.len() > 512
                || trimmed.contains('#')
                || trimmed.chars().any(|c| c.is_control())
            {
                return Err(format!("允许的跨域源 '{}' 格式非法", trimmed));
            }
            let lower = trimmed.to_ascii_lowercase();
            if !(lower.starts_with("http://") || lower.starts_with("https://")) {
                return Err(format!(
                    "允许的跨域源 '{}' 必须以 http:// 或 https:// 开头",
                    trimmed
                ));
            }
            if !cleaned.contains(&trimmed) {
                cleaned.push(trimmed);
            }
        }
        cors.allowed_origins = cleaned;

        let Some(ref rt) = self.runtime_state else {
            return Err("No runtime state available".to_string());
        };
        let mut guard = rt.write().map_err(|e| e.to_string())?;
        let mut next = guard.clone();
        next.cors = Some(cors.clone());
        self.persist_locked(&next)?;
        *guard = next;
        Ok(cors)
    }

    pub fn update_storage_settings(
        &self,
        mut storage: StorageSettings,
    ) -> Result<StorageSettings, String> {
        storage.mode = match storage.mode.trim().to_ascii_lowercase().as_str() {
            "local" => "local".to_string(),
            _ => "s3".to_string(),
        };
        storage.bucket = storage.bucket.trim().to_string();
        storage.site_resource_bucket = storage.site_resource_bucket.trim().to_string();
        storage.endpoint = storage.endpoint.trim().trim_end_matches('/').to_string();
        if !storage.bucket.is_empty() {
            let suffix = format!("/{}", storage.bucket);
            if storage.endpoint.ends_with(&suffix) {
                storage.endpoint = storage.endpoint[..storage.endpoint.len() - suffix.len()]
                    .trim_end_matches('/')
                    .to_string();
            }
        }
        storage.region = storage.region.trim().to_string();
        if storage.region.is_empty() {
            storage.region = default_storage_region();
        }
        storage.access_key_id = storage.access_key_id.trim().to_string();
        storage.secret_access_key = storage.secret_access_key.trim().to_string();
        storage.public_url = storage.public_url.trim().trim_end_matches('/').to_string();

        if storage.presign_put_ttl_secs < 60 || storage.presign_put_ttl_secs > 3600 {
            return Err("上传预签名有效期必须在 60 到 3600 秒之间".to_string());
        }
        if storage.presign_get_ttl_secs < 60 || storage.presign_get_ttl_secs > 3600 {
            return Err("读取预签名有效期必须在 60 到 3600 秒之间".to_string());
        }
        if storage.max_upload_mb == 0 || storage.max_upload_mb > 500 {
            return Err("单次请求体上限 (max_upload_mb) 必须在 1 到 500 MB 之间".to_string());
        }
        if storage.max_image_mb == 0 || storage.max_image_mb > 100 {
            return Err("单张图片上限 (max_image_mb) 必须在 1 到 100 MB 之间".to_string());
        }
        if storage.max_video_mb == 0 || storage.max_video_mb > 500 {
            return Err("单个视频上限 (max_video_mb) 必须在 1 到 500 MB 之间".to_string());
        }

        if storage.mode == "s3" {
            if storage.endpoint.is_empty()
                || !(storage.endpoint.starts_with("http://")
                    || storage.endpoint.starts_with("https://"))
            {
                return Err(
                    "启用 S3/R2 存储时，请填写以 http:// 或 https:// 开头的 Endpoint 地址"
                        .to_string(),
                );
            }
            if storage.bucket.is_empty() {
                return Err("启用 S3/R2 存储时，请填写 Bucket 名称".to_string());
            }
            if storage.access_key_id.is_empty() || storage.secret_access_key.is_empty() {
                return Err(
                    "启用 S3/R2 存储时，请填写 Access Key ID 与 Secret Access Key".to_string(),
                );
            }
        }
        if !storage.public_url.is_empty()
            && !(storage.public_url.starts_with("http://")
                || storage.public_url.starts_with("https://"))
        {
            return Err("对象存储自定义访问域名须以 http:// 或 https:// 开头".to_string());
        }

        let Some(ref rt) = self.runtime_state else {
            return Err("No runtime state available".to_string());
        };
        let mut guard = rt.write().map_err(|e| e.to_string())?;
        let mut next = guard.clone();
        next.storage = Some(storage.clone());
        self.persist_locked(&next)?;
        *guard = next;
        Ok(storage)
    }

    pub fn update_auth_settings(&self, mut auth: AuthSettings) -> Result<AuthSettings, String> {
        auth.base_url = auth.base_url.trim().trim_end_matches('/').to_string();
        auth.client_id = auth.client_id.trim().to_string();
        auth.client_secret = auth.client_secret.trim().to_string();
        auth.pool_id = auth.pool_id.trim().to_string();
        auth.turnstile_site_key = auth.turnstile_site_key.trim().to_string();

        if auth.base_url.is_empty()
            || !(auth.base_url.starts_with("http://") || auth.base_url.starts_with("https://"))
        {
            return Err("认证服务地址须以 http:// 或 https:// 开头".to_string());
        }
        if auth.client_id.is_empty() {
            return Err("认证服务 client_id 不能为空".to_string());
        }
        if auth.pool_id.is_empty() {
            return Err("认证服务 pool_id 不能为空".to_string());
        }

        let Some(ref rt) = self.runtime_state else {
            return Err("No runtime state available".to_string());
        };
        let mut guard = rt.write().map_err(|e| e.to_string())?;
        let mut next = guard.clone();
        next.auth = Some(auth.clone());
        self.persist_locked(&next)?;
        *guard = next;
        Ok(auth)
    }

    pub fn update_registration_settings(
        &self,
        mut registration: RegistrationSettings,
    ) -> Result<RegistrationSettings, String> {
        registration.mode = registration.mode.trim().to_ascii_lowercase();
        if !matches!(registration.mode.as_str(), "open" | "invite" | "approval") {
            return Err("注册模式仅支持 open / invite / approval".to_string());
        }
        let mut normalized_codes: Vec<String> = Vec::new();
        for raw in registration.invite_codes.into_iter() {
            let trimmed = raw.trim().to_string();
            if trimmed.is_empty() {
                continue;
            }
            if trimmed.len() < 4 || trimmed.len() > 32 {
                return Err(format!("邀请码 '{}' 长度应为 4 至 32 个字符", trimmed));
            }
            if !normalized_codes.iter().any(|c| c == &trimmed) {
                normalized_codes.push(trimmed);
            }
        }
        let legacy_single = registration.invite_code.trim().to_string();
        if !legacy_single.is_empty() && normalized_codes.is_empty() {
            if legacy_single.len() < 4 || legacy_single.len() > 32 {
                return Err("邀请码长度应为 4 至 32 个字符".to_string());
            }
            normalized_codes.push(legacy_single);
        }
        registration.invite_code = normalized_codes.first().cloned().unwrap_or_default();
        registration.invite_codes = normalized_codes;
        if registration.mode == "invite" && registration.invite_codes.is_empty() {
            return Err("邀请码模式下请至少配置一个入台邀请码".to_string());
        }

        let Some(ref rt) = self.runtime_state else {
            return Err("No runtime state available".to_string());
        };
        let mut guard = rt.write().map_err(|e| e.to_string())?;
        let mut next = guard.clone();
        next.registration = Some(registration.clone());
        self.persist_locked(&next)?;
        *guard = next;
        Ok(registration)
    }

    pub fn update_forum_settings(&self, forum: ForumSettings) -> Result<ForumSettings, String> {
        let mut seen_boards = HashSet::new();
        let mut boards = Vec::new();
        for item in forum.boards {
            let name = item.name.trim().to_string();
            let description = item.description.trim().to_string();
            if name.is_empty() || name.chars().count() > 20 {
                return Err("板块名称长度应为 1 至 20 字".to_string());
            }
            if description.chars().count() > 80 {
                return Err("板块简介不能超过 80 字".to_string());
            }
            if seen_boards.insert(name.clone()) {
                boards.push(ForumBoardDef { name, description });
            }
        }
        if boards.is_empty() || boards.len() > 20 {
            return Err("论坛板块数量需在 1 至 20 个之间".to_string());
        }

        let mut seen_cats = HashSet::new();
        let mut categories = Vec::new();
        for raw in forum.categories {
            let tag = raw.trim().to_string();
            if tag.is_empty() || tag.chars().count() > 16 {
                return Err("标签长度应为 1 至 16 字".to_string());
            }
            if seen_cats.insert(tag.clone()) {
                categories.push(tag);
            }
        }
        if categories.is_empty() || categories.len() > 30 {
            return Err("内容标签数量需在 1 至 30 个之间".to_string());
        }

        let normalized = ForumSettings { boards, categories };
        let Some(ref rt) = self.runtime_state else {
            return Err("No runtime state available".to_string());
        };
        let mut guard = rt.write().map_err(|e| e.to_string())?;
        let mut next = guard.clone();
        next.forum = Some(normalized.clone());
        self.persist_locked(&next)?;
        *guard = next;
        Ok(normalized)
    }

    pub fn update_carousel(
        &self,
        mut slides: Vec<CarouselSlideDto>,
    ) -> Result<Vec<CarouselSlideDto>, String> {
        slides.sort_by_key(|s| s.order);
        let Some(ref rt) = self.runtime_state else {
            return Err("No runtime state available".to_string());
        };
        let mut guard = rt.write().map_err(|e| e.to_string())?;
        let mut next = guard.clone();
        next.carousel = Some(slides.clone());
        self.persist_locked(&next)?;
        *guard = next;
        Ok(slides)
    }

    pub fn update_role_permissions(
        &self,
        role: &str,
        permission_ids: Vec<String>,
    ) -> Result<HashMap<String, Vec<String>>, String> {
        let Some(ref rt) = self.runtime_state else {
            return Err("No runtime state available".to_string());
        };
        let mut guard = rt.write().map_err(|e| e.to_string())?;
        let mut next = guard.clone();
        // 注意：此处已持有 rt 写锁，绝不可再调用 self.get_role_permissions()（会重复获取读锁导致自死锁）
        let mut map = crate::seed::default_role_permissions();
        let source = next
            .role_permissions
            .as_ref()
            .unwrap_or(&self.role_permissions);
        for (k, v) in source {
            map.insert(k.clone(), v.clone());
        }
        map.insert(role.to_string(), permission_ids);
        next.role_permissions = Some(map.clone());
        self.persist_locked(&next)?;
        *guard = next;
        Ok(map)
    }

    pub fn update_equipment_catalog(
        &self,
        brands: Vec<EquipmentBrand>,
    ) -> Result<Vec<EquipmentBrand>, String> {
        if brands.is_empty() {
            return Err("设备目录不能为空".to_string());
        }
        let Some(ref rt) = self.runtime_state else {
            return Err("No runtime state available".to_string());
        };
        let mut guard = rt.write().map_err(|e| e.to_string())?;
        let mut next = guard.clone();
        next.equipment_catalog = Some(brands.clone());
        self.persist_locked(&next)?;
        *guard = next;
        Ok(brands)
    }

    /// 从磁盘重新读取 config.yaml 并热更新所有可热重载配置项
    pub fn reload_from_disk(&self) -> Result<(), String> {
        let Some(ref rt) = self.runtime_state else {
            return Err("No runtime state available".to_string());
        };
        let path = rt.read().map_err(|e| e.to_string())?.config_path.clone();
        let raw = fs::read_to_string(&path)
            .map_err(|e| format!("读取配置文件 {:?} 失败: {}", path, e))?;
        let mut parsed: AppConfig = serde_yaml::from_str(&raw)
            .map_err(|e| format!("解析配置文件 {:?} 失败: {}", path, e))?;
        parsed.apply_env_overrides();
        parsed.normalize_defaults();

        let mut guard = rt.write().map_err(|e| e.to_string())?;
        guard.site = Some(parsed.site);
        guard.cors = Some(parsed.cors);
        guard.storage = Some(parsed.storage);
        guard.auth = Some(parsed.auth);
        guard.registration = Some(parsed.registration);
        guard.forum = Some(parsed.forum);
        guard.carousel = Some(parsed.carousel);
        guard.role_permissions = Some(parsed.role_permissions);
        guard.equipment_catalog = Some(parsed.equipment_catalog);
        tracing::info!("Hot-reloaded configuration from {:?}", path);
        Ok(())
    }
}

fn non_empty_env(key: &str) -> Option<String> {
    std::env::var(key)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn section_yaml<T: Serialize>(name: &str, value: &T) -> Result<String, String> {
    let raw = serde_yaml::to_string(value).map_err(|e| e.to_string())?;
    let trimmed = raw.trim();
    if trimmed == "[]" || trimmed == "{}" {
        return Ok(format!("{name}: {trimmed}\n"));
    }
    let mut out = format!("{name}:\n");
    for line in trimmed.lines() {
        out.push_str("  ");
        out.push_str(line);
        out.push('\n');
    }
    Ok(out)
}

/// 生成带清晰中文分段注释的 YAML，避免热重载写回后注释丢失
pub fn render_commented_yaml(cfg: &AppConfig) -> Result<String, String> {
    let mut out = String::new();
    out.push_str("# YMTV 站点与后端配置文件（支持后台在线修改与热重载）\n");
    out.push_str("# 数据库仅保存持续更新的业务数据：用户、帖子、评论、活动、借用记录、通知与会话。\n");
    out.push_str("# 除 server.* 与 storage.max_upload_mb 需重启生效外，其余配置修改后即时生效。\n\n");

    out.push_str("# 站点品牌与静态资源配置\n");
    out.push_str(&section_yaml("site", &cfg.site)?);
    out.push('\n');

    out.push_str("# 服务监听、公网域名与数据目录（修改后需重启生效）\n");
    out.push_str(&section_yaml("server", &cfg.server)?);
    out.push('\n');

    out.push_str("# 跨域 Origin 白名单（热重载即时生效）\n");
    out.push_str(&section_yaml("cors", &cfg.cors)?);
    out.push('\n');

    out.push_str("# 对象存储（mode: \"s3\" 使用 R2/S3；\"local\" 使用本地磁盘）\n");
    out.push_str("# 注：max_upload_mb 限制单次 HTTP 请求体（需重启），max_image_mb / max_video_mb 即时生效\n");
    out.push_str(&section_yaml("storage", &cfg.storage)?);
    out.push('\n');

    out.push_str("# 统一身份认证服务（生产: https://account.yunoi.online | 本地开发: http://127.0.0.1:1314）\n");
    out.push_str(&section_yaml("auth", &cfg.auth)?);
    out.push('\n');

    out.push_str("# 成员注册策略（mode: \"open\" | \"invite\" | \"approval\"）\n");
    out.push_str(&section_yaml("registration", &cfg.registration)?);
    out.push('\n');

    out.push_str("# 论坛板块与内容标签\n");
    out.push_str(&section_yaml("forum", &cfg.forum)?);
    out.push('\n');

    out.push_str("# 首页轮播图配置\n");
    out.push_str(&section_yaml("carousel", &cfg.carousel)?);
    out.push('\n');

    out.push_str("# 角色权限表\n");
    let ordered_roles: BTreeMap<&String, &Vec<String>> = cfg.role_permissions.iter().collect();
    out.push_str(&section_yaml("role_permissions", &ordered_roles)?);

    if !cfg.equipment_catalog.is_empty() {
        out.push('\n');
        out.push_str("# 自定义器材目录（省略时自动使用内置 backend/seed/equipment.json）\n");
        out.push_str(&section_yaml("equipment_catalog", &cfg.equipment_catalog)?);
    } else {
        out.push_str("\n# 可选：自定义器材目录（留空或省略时自动使用内置 backend/seed/equipment.json）\n");
        out.push_str("# equipment_catalog: []\n");
    }

    Ok(out)
}

/// 原子写回配置文件；若遇到单文件 Docker bind mount 的 EBUSY/EXDEV，则回退为同 inode 截断覆写
pub fn write_yaml_with_mount_fallback(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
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
        let mut options = OpenOptions::new();
        options.create(true).write(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut tmp = options.open(&tmp_path)?;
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
                tracing::warn!(
                    "Atomic rename to {:?} blocked ({}); falling back to in-place write",
                    path,
                    err
                );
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_legacy_aliases_deserialize() {
        let yaml = r#"
yunopass:
  base_url: "http://127.0.0.1:1314"
  client_id: "YMTV-web"
  pool_id: "YMTV"
storage:
  r2_endpoint: "https://example.r2.cloudflarestorage.com"
  r2_bucket: "legacy-bucket"
  r2_region: "auto"
  r2_access_key_id: "ak"
  r2_secret_access_key: "sk"
  r2_public_base_url: "https://cdn.example.com"
"#;
        let cfg: AppConfig = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(cfg.auth.base_url, "http://127.0.0.1:1314");
        assert_eq!(cfg.storage.endpoint, "https://example.r2.cloudflarestorage.com");
        assert_eq!(cfg.storage.bucket, "legacy-bucket");
        assert_eq!(cfg.storage.access_key_id, "ak");
        assert_eq!(cfg.storage.secret_access_key, "sk");
        assert_eq!(cfg.storage.public_url, "https://cdn.example.com");
    }

    #[test]
    fn test_hot_update_preserves_comments_and_reloads() {
        let tmp_dir = std::env::temp_dir().join(format!("ymtv_cfg_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&tmp_dir).unwrap();
        let cfg_path = tmp_dir.join("config.yaml");

        let mut cfg = AppConfig::default();
        cfg.set_config_path(&cfg_path);
        let reg = cfg
            .update_registration_settings(RegistrationSettings {
                mode: "invite".to_string(),
                invite_code: "TEST2026".to_string(),
                invite_codes: vec!["TEST2026".to_string()],
            })
            .unwrap();
        assert_eq!(reg.mode, "invite");
        assert_eq!(cfg.get_registration().invite_code, "TEST2026");

        let raw = fs::read_to_string(&cfg_path).unwrap();
        assert!(raw.contains("# 统一身份认证服务"));
        assert!(raw.contains("# 首页轮播图配置"));
        let updated = raw.replace("TEST2026", "RELOADED99");
        fs::write(&cfg_path, updated).unwrap();
        cfg.reload_from_disk().unwrap();
        assert_eq!(cfg.get_registration().invite_code, "RELOADED99");

        let _ = fs::remove_dir_all(&tmp_dir);
    }
}
