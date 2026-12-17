//! 服务端媒体转码模块：
//! - 图片回退转码：当浏览器不支持 WebP 编码时，通过 cwebp 或 ffmpeg 转为 WebP
//! - 视频异步转码：通过 ffmpeg/ffprobe 后台生成多码流 WebM（1080p / 720p / 480p）并写入 R2/本地

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tokio::process::Command;
use uuid::Uuid;

use crate::{state::AppState, storage::R2Storage};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaVariant {
    pub label: String,
    pub url: String,
    pub mime: String,
    pub height: u32,
    pub size: i64,
}

/// 将 JPEG/PNG 字节流尝试转为 WebP。若服务器未安装 cwebp/ffmpeg 或失败则返回 None，保留原文件上传。
pub async fn transcode_image_to_webp(bytes: &[u8], input_ext: &str) -> Option<Vec<u8>> {
    let tmp_dir = std::env::temp_dir().join(format!("ymtv-img-{}", Uuid::new_v4()));
    if tokio::fs::create_dir_all(&tmp_dir).await.is_err() {
        return None;
    }
    let in_path = tmp_dir.join(format!("input.{input_ext}"));
    let out_path = tmp_dir.join("output.webp");

    let result = async {
        tokio::fs::write(&in_path, bytes).await.ok()?;

        // 优先使用 cwebp
        let cwebp_ok = Command::new("cwebp")
            .args(["-quiet", "-q", "84"])
            .arg(&in_path)
            .arg("-o")
            .arg(&out_path)
            .status()
            .await
            .map(|s| s.success())
            .unwrap_or(false);

        if cwebp_ok && out_path.is_file() {
            return tokio::fs::read(&out_path).await.ok();
        }

        // 回退 ffmpeg libwebp
        let ffmpeg_ok = Command::new("ffmpeg")
            .args(["-y", "-loglevel", "error", "-i"])
            .arg(&in_path)
            .args(["-c:v", "libwebp", "-q:v", "82"])
            .arg(&out_path)
            .status()
            .await
            .map(|s| s.success())
            .unwrap_or(false);

        if ffmpeg_ok && out_path.is_file() {
            return tokio::fs::read(&out_path).await.ok();
        }

        tracing::warn!("cwebp and ffmpeg unavailable; skipping server-side image WebP fallback");
        None
    }
    .await;

    let _ = tokio::fs::remove_dir_all(&tmp_dir).await;
    result.filter(|v| !v.is_empty())
}

/// 异步派发视频多码流 WebM 转码任务（不阻塞上传接口响应）
pub fn spawn_video_transcode_job(
    state: AppState,
    member_id: String,
    media_url: String,
    source_key: Option<String>,
    local_path: Option<PathBuf>,
    input_ext: String,
) {
    tokio::spawn(async move {
        if let Err(err) = run_video_transcode_job(
            &state,
            &member_id,
            &media_url,
            source_key.as_deref(),
            local_path.as_deref(),
            &input_ext,
        )
        .await
        {
            tracing::warn!(media_url = %media_url, error = %err, "video transcode job failed");
            let _ = sqlx::query(
                "UPDATE uploads SET transcode_status = 'failed', transcode_error = ? WHERE media_url = ?",
            )
            .bind(err)
            .bind(&media_url)
            .execute(&state.pool)
            .await;
        }
    });
}

async fn probe_video_height(input: &Path) -> Option<u32> {
    let output = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=height",
            "-of",
            "csv=p=0",
        ])
        .arg(input)
        .output()
        .await
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    text.trim().lines().next()?.trim().parse::<u32>().ok()
}

fn select_target_tiers(source_height: Option<u32>) -> Vec<(String, u32, &'static str)> {
    const ALL_TIERS: [(u32, &str, &str); 3] = [
        (1080, "1080p", "30"),
        (720, "720p", "33"),
        (480, "480p", "36"),
    ];
    let Some(h) = source_height else {
        return vec![
            ("720p".to_string(), 720, "33"),
            ("480p".to_string(), 480, "36"),
        ];
    };
    let mut tiers: Vec<(String, u32, &'static str)> = ALL_TIERS
        .iter()
        .filter(|(tier_h, _, _)| *tier_h <= h)
        .map(|(tier_h, label, crf)| (label.to_string(), *tier_h, *crf))
        .collect();
    if tiers.is_empty() {
        let even_h = (h / 2 * 2).max(240);
        tiers.push((format!("{even_h}p"), even_h, "35"));
    }
    tiers
}

async fn run_video_transcode_job(
    state: &AppState,
    member_id: &str,
    media_url: &str,
    source_key: Option<&str>,
    local_path: Option<&Path>,
    input_ext: &str,
) -> Result<(), String> {
    let _ = sqlx::query("UPDATE uploads SET transcode_status = 'processing' WHERE media_url = ?")
        .bind(media_url)
        .execute(&state.pool)
        .await;

    // 检查 ffmpeg 是否可用
    let has_ffmpeg = Command::new("ffmpeg")
        .arg("-version")
        .output()
        .await
        .map(|o| o.status.success())
        .unwrap_or(false);
    if !has_ffmpeg {
        return Err("服务端未安装 ffmpeg，暂无法生成多码流 WebM".to_string());
    }

    let tmp_dir = std::env::temp_dir().join(format!("ymtv-vid-{}", Uuid::new_v4()));
    tokio::fs::create_dir_all(&tmp_dir)
        .await
        .map_err(|e| format!("创建临时目录失败: {e}"))?;

    let result = async {
        let input_path = tmp_dir.join(format!("source.{input_ext}"));
        if let Some(key) = source_key {
            let bytes = state
                .r2
                .get_bytes(key)
                .await
                .map_err(|e| format!("读取源视频失败: {e:?}"))?;
            tokio::fs::write(&input_path, bytes)
                .await
                .map_err(|e| format!("写入临时源视频失败: {e}"))?;
        } else if let Some(path) = local_path {
            tokio::fs::copy(path, &input_path)
                .await
                .map_err(|e| format!("复制本地源视频失败: {e}"))?;
        } else {
            return Err("缺少源视频路径".to_string());
        }

        let source_height = probe_video_height(&input_path).await;
        let tiers = select_target_tiers(source_height);
        let mut variants = Vec::new();

        for (label, target_h, crf) in tiers {
            let out_path = tmp_dir.join(format!("out-{target_h}.webm"));
            let scale_filter = format!("scale=-2:{target_h}");
            let status = Command::new("ffmpeg")
                .args(["-y", "-loglevel", "error", "-i"])
                .arg(&input_path)
                .args([
                    "-vf",
                    &scale_filter,
                    "-c:v",
                    "libvpx-vp9",
                    "-crf",
                    crf,
                    "-b:v",
                    "0",
                    "-row-mt",
                    "1",
                    "-deadline",
                    "good",
                    "-cpu-used",
                    "4",
                    "-c:a",
                    "libopus",
                    "-b:a",
                    "96k",
                    "-f",
                    "webm",
                ])
                .arg(&out_path)
                .status()
                .await
                .map_err(|e| format!("执行 ffmpeg 失败: {e}"))?;

            if !status.success() || !out_path.is_file() {
                tracing::warn!(media_url = %media_url, tier = %label, "ffmpeg tier failed");
                continue;
            }

            let out_bytes = tokio::fs::read(&out_path)
                .await
                .map_err(|e| format!("读取转码产物失败: {e}"))?;
            let size = out_bytes.len() as i64;
            if size <= 0 {
                continue;
            }

            let variant_url = if state.r2.is_configured() {
                let key = R2Storage::build_object_key("variants", member_id, "webm");
                state
                    .r2
                    .put_bytes(&key, "video/webm", out_bytes)
                    .await
                    .map_err(|e| format!("上传 WebM 码流至 R2 失败: {e:?}"))?;
                state.r2.canonical_media_url(&key)
            } else {
                let member_dir = state.uploads_dir.join(member_id);
                tokio::fs::create_dir_all(&member_dir)
                    .await
                    .map_err(|e| format!("创建本地转码目录失败: {e}"))?;
                let filename = format!("{}-{}.webm", Uuid::new_v4(), label);
                let dst = member_dir.join(&filename);
                tokio::fs::write(&dst, out_bytes)
                    .await
                    .map_err(|e| format!("保存本地 WebM 码流失败: {e}"))?;
                format!("/media/{member_id}/{filename}")
            };

            variants.push(MediaVariant {
                label,
                url: variant_url,
                mime: "video/webm".to_string(),
                height: target_h,
                size,
            });
        }

        if variants.is_empty() {
            return Err("所有清晰度 WebM 转码均失败".to_string());
        }

        let variants_json = serde_json::to_string(&variants)
            .map_err(|e| format!("序列化转码变体失败: {e}"))?;

        sqlx::query(
            "UPDATE uploads
             SET transcode_status = 'ready',
                 transcode_error = NULL,
                 variants_json = ?,
                 original_media_url = COALESCE(original_media_url, media_url)
             WHERE media_url = ?",
        )
        .bind(variants_json)
        .bind(media_url)
        .execute(&state.pool)
        .await
        .map_err(|e| format!("更新数据库转码结果失败: {e}"))?;

        tracing::info!(media_url = %media_url, count = variants.len(), "video transcode ready");
        Ok(())
    }
    .await;

    let _ = tokio::fs::remove_dir_all(&tmp_dir).await;
    result
}
