# YMTV Web

育明电视台（YMTV）校园媒体平台与内部交流论坛。后端基于 Rust（Axum + SQLite），前端基于 Vue 3 + Vite + Tailwind CSS，支持 Cloudflare R2 对象存储与本地存储双模式。

## 重要变更说明（面向所有人）

### 媒体处理策略：全面改为用户本地处理，已移除云端转码

为降低服务器 CPU / 内存占用、缩短上传等待时间并精简 Docker 镜像体积，本项目已**彻底移除**服务端云端转码组件（`ffmpeg`、`ffprobe`、`libwebp-tools` / `cwebp` 以及后端 `transcode` 模块）。

所有媒体预处理均在**用户浏览器本地**完成：

- **图片压缩与 WebP 编码**：上传前由浏览器本地 Canvas 自动完成缩放与 WebP 压缩（`frontend/src/lib/media.ts`）。若个别旧浏览器不支持 Canvas 导出 WebP，会在本地自动回退为 JPEG，**不再回退至服务器转码**。
- **原图保留（可选）**：发帖时勾选「保留原图」会分别直传原图与本地压缩图，默认展示压缩图，大图预览可按需查看原图。
- **视频处理与播放**：视频封面截取（`createVideoPosterFile`）与时长读取（`readVideoDuration`）均在浏览器本地完成；视频上传后直接以原视频直放，**不再触发后端异步多码流 WebM 转码**。
- **上传链路**：无论图片（含 JPEG / PNG 回退）还是视频，在配置了 Cloudflare R2 时均优先走预签名直传 R2，仅在未配置 R2 或浏览器 CORS 受限时回退后端中转写入。

### 对不同角色的说明

- **普通用户**：上传前无需等待服务器转码，发帖后即可直接播放视频或查看图片。建议使用现代浏览器（Chrome / Edge / Safari / Firefox 最新版）以获得最佳的本地 WebP 压缩与视频播放兼容性；如需更高压缩率或特定格式，可在本地导出为 WebP / MP4（H.264）后再上传。
- **开发者**：
  - 后端已删除 `backend/src/transcode.rs` 及 `pub mod transcode;`，`confirm_upload` 与 `upload_file` 均直接写入 `transcode_status = 'none'`。
  - 历史数据库中若仍存在 `uploads.variants_json` 字段，`/api/media-info` 与孤儿文件清理逻辑仍保持兼容读取，不会误删历史变体文件。
  - 请勿重新引入 `ffmpeg`、`ffprobe`、`cwebp` 等服务端二进制转码依赖。
- **运维与部署人员**：
  - `Dockerfile` 与 `Dockerfile.local` 已移除 `ffmpeg` 与 `libwebp-tools`，基础镜像仅保留 `ca-certificates`、`tzdata` 与 `curl`。
  - 生产服务器不再需要为后台转码预留额外 CPU / 临时磁盘空间。

## 目录结构

- `backend/`：Rust Axum 后端服务、SQLite 迁移与接口实现
- `frontend/`：Vue 3 + Vite + Tailwind CSS 前端应用
- `DevTools/package/`：面向 Linux (`amd64`) 的 Docker 部署包打包工具（详见 `DevTools/package/README.md`）
- `config.example.yaml`：后端配置示例

## 打包与部署

```bash
./DevTools/package/package.sh
```

Windows PowerShell：

```powershell
.\DevTools\package\package.ps1
```
