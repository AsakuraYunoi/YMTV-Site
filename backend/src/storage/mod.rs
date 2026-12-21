//! Cloudflare R2 (S3 兼容) 对象存储客户端与预签名 URL 生成器

use std::time::Duration;

use aws_sdk_s3::{
    config::{Builder as S3ConfigBuilder, Credentials, Region},
    presigning::PresigningConfig,
    primitives::ByteStream,
    Client,
};
use chrono::Utc;
use uuid::Uuid;

use crate::{config::StorageSettings, error::ApiError};

#[derive(Clone)]
pub struct R2Storage {
    client: Option<Client>,
    bucket: String,
    site_resource_bucket: String,
    public_base_url: Option<String>,
    presign_put_ttl: Duration,
    presign_get_ttl: Duration,
}

impl R2Storage {
    pub fn from_settings(settings: &StorageSettings) -> Self {
        let endpoint = settings.endpoint.trim().trim_end_matches('/').to_string();
        let access_key = settings.access_key_id.trim().to_string();
        let secret_key = settings.secret_access_key.trim().to_string();
        let region = if settings.region.trim().is_empty() {
            "auto".to_string()
        } else {
            settings.region.trim().to_string()
        };
        let bucket = if settings.bucket.trim().is_empty() {
            "ymtv-data".to_string()
        } else {
            settings.bucket.trim().to_string()
        };
        let site_resource_bucket = if settings.site_resource_bucket.trim().is_empty() {
            bucket.clone()
        } else {
            settings.site_resource_bucket.trim().to_string()
        };
        let public_base_url = {
            let trimmed = settings.public_url.trim().trim_end_matches('/');
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            }
        };

        let client = if settings.is_s3_enabled()
            && !endpoint.is_empty()
            && !access_key.is_empty()
            && !secret_key.is_empty()
        {
            let creds = Credentials::new(access_key, secret_key, None, None, "r2");
            let s3_cfg = S3ConfigBuilder::new()
                .behavior_version_latest()
                .region(Region::new(region))
                .endpoint_url(&endpoint)
                .force_path_style(true)
                .credentials_provider(creds)
                .build();
            Some(Client::from_conf(s3_cfg))
        } else {
            if settings.is_s3_enabled() {
                tracing::warn!("S3/R2 storage mode is enabled but credentials/endpoint are incomplete; falling back to local disk");
            }
            None
        };

        Self {
            client,
            bucket,
            site_resource_bucket,
            public_base_url,
            presign_put_ttl: Duration::from_secs(settings.presign_put_ttl_secs.clamp(60, 3600)),
            presign_get_ttl: Duration::from_secs(settings.presign_get_ttl_secs.clamp(60, 3600)),
        }
    }

    pub fn is_configured(&self) -> bool {
        self.client.is_some()
    }

    pub fn public_base_url(&self) -> Option<&str> {
        self.public_base_url.as_deref()
    }

    /// 根据业务分类与用户 ID 生成规范的 R2 Object Key：
    /// - 站点可变更资源统一放入 `SiteResource/`
    /// - 用户数据统一放入 `userData/{member_id}/`
    pub fn build_object_key(kind: &str, member_id: &str, extension: &str) -> String {
        let now = Utc::now();
        let yyyy = now.format("%Y");
        let mm = now.format("%m");
        let id = Uuid::new_v4();
        let safe_member = sanitize_key_segment(member_id);
        let safe_ext = sanitize_key_segment(extension);
        match kind {
            "avatars" | "avatar" | "banner" => {
                format!("userData/{}/{}/{}.{}", safe_member, "avatars", id, safe_ext)
            }
            "originals" | "original" => {
                format!("userData/{}/originals/{}/{}/{}.{}", safe_member, yyyy, mm, id, safe_ext)
            }
            "variants" | "variant" => {
                format!("userData/{}/variants/{}/{}/{}.{}", safe_member, yyyy, mm, id, safe_ext)
            }
            "storage-cards" => {
                format!("userData/{}/storage-cards/{}/{}/{}.{}", safe_member, yyyy, mm, id, safe_ext)
            }
            "carousel" => format!("SiteResource/carousel/{}/{}/{}.{}", yyyy, mm, id, safe_ext),
            "site-resource" | "SiteResource" => format!("SiteResource/{}/{}.{}", yyyy, id, safe_ext),
            _ => format!("userData/{}/posts/{}/{}/{}.{}", safe_member, yyyy, mm, id, safe_ext),
        }
    }

    /// 校验并提取合法的 Object Key（禁止路径穿越）
    pub fn sanitize_object_key(raw: &str) -> Result<String, ApiError> {
        let key = raw.trim().trim_start_matches('/');
        if key.is_empty()
            || key.len() > 512
            || key.contains("..")
            || key.contains('\\')
            || key.chars().any(|c| c.is_control() || c.is_whitespace())
        {
            return Err(ApiError::BadRequest("非法的对象存储键".into()));
        }
        let allowed_prefix = key.starts_with("userData/")
            || key.starts_with("SiteResource/")
            // 兼容旧版前缀，便于迁移过渡期内正常读取
            || key.starts_with("posts/")
            || key.starts_with("avatars/")
            || key.starts_with("carousel/")
            || key.starts_with("storage-cards/")
            || key.starts_with("originals/");
        if !allowed_prefix {
            return Err(ApiError::BadRequest("对象键前缀不被允许".into()));
        }
        Ok(key.to_string())
    }

    /// 从规范 media_url（`/api/media/{key}` 或 `/media/{key}`）提取 Object Key
    pub fn key_from_media_url(media_url: &str) -> Option<String> {
        let trimmed = media_url.trim();
        let raw = trimmed
            .strip_prefix("/api/media/")
            .or_else(|| trimmed.strip_prefix("/media/"))?;
        Self::sanitize_object_key(raw).ok()
    }

    pub fn canonical_media_url(&self, object_key: &str) -> String {
        if let Some(base) = &self.public_base_url {
            format!("{}/{}", base, object_key.trim_start_matches('/'))
        } else {
            format!("/api/media/{}", object_key.trim_start_matches('/'))
        }
    }

    pub async fn presign_put(
        &self,
        object_key: &str,
        content_type: &str,
    ) -> Result<String, ApiError> {
        let client = self
            .client
            .as_ref()
            .ok_or_else(|| ApiError::Internal("R2 存储未配置".into()))?;
        let presign_cfg = PresigningConfig::expires_in(self.presign_put_ttl)
            .map_err(|e| ApiError::Internal(format!("预签名配置失败: {e}")))?;
        let req = client
            .put_object()
            .bucket(self.bucket_for_key(object_key))
            .key(object_key)
            .content_type(content_type)
            .presigned(presign_cfg)
            .await
            .map_err(|e| ApiError::Internal(format!("生成 R2 上传预签名失败: {e}")))?;
        Ok(req.uri().to_string())
    }

    fn bucket_for_key(&self, object_key: &str) -> &str {
        if object_key.starts_with("SiteResource/") {
            &self.site_resource_bucket
        } else {
            &self.bucket
        }
    }

    pub async fn presign_get(&self, object_key: &str) -> Result<String, ApiError> {
        if let Some(base) = &self.public_base_url {
            return Ok(format!("{}/{}", base, object_key.trim_start_matches('/')));
        }
        let client = self
            .client
            .as_ref()
            .ok_or_else(|| ApiError::Internal("R2 存储未配置".into()))?;
        let presign_cfg = PresigningConfig::expires_in(self.presign_get_ttl)
            .map_err(|e| ApiError::Internal(format!("预签名配置失败: {e}")))?;
        let req = client
            .get_object()
            .bucket(self.bucket_for_key(object_key))
            .key(object_key)
            .presigned(presign_cfg)
            .await
            .map_err(|e| ApiError::Internal(format!("生成 R2 读取预签名失败: {e}")))?;
        Ok(req.uri().to_string())
    }

    pub async fn put_bytes(
        &self,
        object_key: &str,
        content_type: &str,
        bytes: Vec<u8>,
    ) -> Result<(), ApiError> {
        let client = self
            .client
            .as_ref()
            .ok_or_else(|| ApiError::Internal("R2 存储未配置".into()))?;
        client
            .put_object()
            .bucket(self.bucket_for_key(object_key))
            .key(object_key)
            .content_type(content_type)
            .body(ByteStream::from(bytes))
            .send()
            .await
            .map_err(|e| ApiError::Internal(format!("写入 R2 失败: {e}")))?;
        Ok(())
    }

    pub async fn get_bytes(&self, object_key: &str) -> Result<Vec<u8>, ApiError> {
        let client = self
            .client
            .as_ref()
            .ok_or_else(|| ApiError::Internal("R2 存储未配置".into()))?;
        let resp = client
            .get_object()
            .bucket(self.bucket_for_key(object_key))
            .key(object_key)
            .send()
            .await
            .map_err(|e| ApiError::Internal(format!("读取 R2 对象失败: {e}")))?;
        let collected = resp
            .body
            .collect()
            .await
            .map_err(|e| ApiError::Internal(format!("读取 R2 数据流失败: {e}")))?;
        Ok(collected.into_bytes().to_vec())
    }

    pub async fn delete_object(&self, object_key: &str) -> Result<(), ApiError> {
        let Some(client) = self.client.as_ref() else {
            return Ok(());
        };
        client
            .delete_object()
            .bucket(self.bucket_for_key(object_key))
            .key(object_key)
            .send()
            .await
            .map_err(|e| ApiError::Internal(format!("删除 R2 对象失败: {e}")))?;
        Ok(())
    }
}

fn sanitize_key_segment(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    if cleaned.is_empty() {
        "default".to_string()
    } else {
        cleaned
    }
}
