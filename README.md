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

## 近期功能更新（2026-12-21）

### 1. 账号体系与 YunoPass 升级

- **身份与学籍号解耦**：仅按 `yunopass_id` 精确匹配已绑定账号，不再通过 `username == student_id` 自动绑定；7 位数字学籍号改由 YMTV 独立保存。
- **对外昵称与资料核对**：新增 `members.nickname` 与 `members.profile_reviewed` 字段。对未登录访客及游客（`guest`）展示昵称，台员及本人仍可见真实姓名；未核对资料或未绑定真实邮箱的 YunoPass 用户会在首次进入时通过 `EmailBindModal` 完成用户名、昵称、学籍号与邮箱验证（支持 Turnstile 人机验证）。
- **YunoPass 管理员池管理接口**：后端新增 `/api/admin/yunopass/status` 及 `/api/admin/yunopass/users`（增删改查、本地资料同步与解绑）；同步时使用两阶段事务处理 UID 互换，避免触发 `UNIQUE` 冲突。

### 2. 游客注册、台员申请与多邀请码

- **游客优先注册流程**：新用户通过 YunoPass 注册默认成为 `guest`（游客）。注册页（`RegisterPage.vue`）提供「申请成为台员」勾选项，需填写 7 位学籍号、真实姓名、届数与岗位；已登录游客也可通过 `/api/profile/apply-staff` 提交申请。
- **多邀请码支持**：注册配置新增 `invite_codes` 数组（兼容旧版单字段 `invite_code`）。申请台员时命中任意预配置邀请码可直接成为 `member`；未填邀请码则保持 `guest` 并进入 `staff_application_status = 'pending'` 审核队列，驳回或审核期间不影响游客正常浏览与互动。

### 3. 帖子对游客可见性控制

- 数据库新增 `notes.is_public` 字段及索引（`backend/migrations/0015_guest_visibility_nickname.sql`），默认 `0`（仅台员可见）。
- 发帖页（`PublishNotePage.vue`）与帖子编辑弹窗（`NoteDetailPage.vue`）支持勾选「对游客公开」；未登录访客及 `guest` 账号仅返回且仅允许互动 `is_public = 1` 的帖子，访问内部帖子返回 `403`。

### 4. 同风格布局与交互对比原型（内测）

- `DevTools/UI Design/` 新增 `ymtv-ui-themes-prototype.html` 与 `CHANGELOG.md`，在保留现网视觉风格与对照基准的前提下，提供「双栏工作台」「分栏阅读器」「焦点速览流」3 版布局与交互对比方案，并附带内测切换与反馈组件。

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
