# YMTV Web

育明电视台（YMTV）校园媒体实践平台与内部协作系统。后端基于 **Rust（Axum + SQLite）**，前端基于 **Vue 3 + Vite + Tailwind CSS**，支持 Cloudflare R2 / S3 与本地磁盘双模式对象存储。

## 核心特性

- **统一身份认证与权限体系**：基于 `@asakurayunoi/yunopass-sdk` 对接统一认证服务，支持邮箱登录/注册/找回密码、Turnstile 人机验证与细粒度 RBAC 角色权限（`super_admin`、`member`、`guest`）。
- **游客注册与台员申请**：新注册账号默认成为游客（`guest`），支持通过多邀请码直接升级或提交台员申请进入后台审核队列。
- **帖子与媒体可见性控制**：支持按帖子配置「对游客公开」，未登录访客与游客仅能浏览和互动公开内容；对访客展示昵称，台员及本人可见真实姓名。
- **纯浏览器端媒体处理**：已彻底移除服务端 `ffmpeg`、`ffprobe`、`cwebp` 等转码依赖。图片缩放/WebP 压缩（不支持时自动回退 JPEG）、可选原图保留、视频封面截取与时长读取均在浏览器本地完成，上传优先走对象存储预签名直传。
- **热重载 YAML 配置**：用户、帖子、评论、活动、借用记录等动态业务数据存入 SQLite；站点品牌、存储、CORS、板块、轮播图与权限表放在带注释的 `config.yaml` 中，支持后台在线修改与原子回写热重载。
- **后台运营与器材管理**：内置成员与认证池管理、台员申请审核、器材目录与借用管理、活动筹备与存储空间统计。

## 技术栈

| 层级 | 技术 |
| --- | --- |
| 后端 | Rust 2021 (`>= 1.85`)、Axum 0.8、Tokio、rusqlite (bundled)、aws-sdk-s3 |
| 前端 | Vue 3、TypeScript、Vite 7、Pinia、Vue Router、Tailwind CSS、Reka UI |
| 认证 SDK | `@asakurayunoi/yunopass-sdk`（通过 GitHub Packages 分发） |
| 存储 | SQLite（业务数据）+ Cloudflare R2 / S3 或本地磁盘（媒体资源） |
| 部署 | Docker / Docker Compose（Alpine 轻量镜像，无服务端转码组件） |

## 目录结构

```text
ymtv-web/
├── backend/              # Rust Axum 后端源码、数据库迁移与种子数据
├── frontend/             # Vue 3 + Vite 前端应用
│   ├── .npmrc            # @asakurayunoi 作用域 registry 配置
│   └── src/lib/          # 含 yunopass.ts（统一封装 SDK）与 media.ts（本地媒体处理）
├── DevTools/package/     # Linux (amd64) Docker 离线镜像打包脚本（详见其 README）
├── config.example.yaml   # 后端配置模板（脱敏）
├── Dockerfile            # 多阶段完整构建镜像
├── Dockerfile.local      # 基于预编译二进制与 frontend/dist 的快速打包镜像
├── docker-compose.yml    # 容器编排配置
└── deploy.sh             # 部署脚本
```

## 快速开始

### 环境要求

- **Rust** `>= 1.85`（后端开发）
- **Node.js** `>= 20` 与 **pnpm**（前端开发，仓库 `frontend/package.json` 已锁定包管理器为 `pnpm`）
- **GitHub Packages 拉取令牌**（安装 `@asakurayunoi/yunopass-sdk` 必需）

### 1. 配置 GitHub Packages 认证（8 小时临时令牌）

通过 GitHub CLI（`gh`）获取带 `read:packages` 权限的临时令牌（有效期约 8 小时，过期后重新执行即可）。以下整行命令在**仓库根目录**直接复制运行，会自动从 `frontend/.npmrc` 读取 registry 并写入（或替换）用户级 `~/.npmrc`，无需手动编辑文件：

**macOS / Linux（Bash / Zsh）：**

```bash
gh auth refresh -s read:packages && REG=$(sed -n 's|^@asakurayunoi:registry=.*//||p' frontend/.npmrc | tr -d '/\r\n') && TOKEN=$(gh auth token) && touch ~/.npmrc && (grep -v "^//${REG}/:_authToken=" ~/.npmrc || true) > ~/.npmrc.tmp && mv ~/.npmrc.tmp ~/.npmrc && printf '//%s/:_authToken=%s\n' "$REG" "$TOKEN" >> ~/.npmrc
```

**Windows（PowerShell）：**

```powershell
gh auth refresh -s read:packages; $reg = (((@(Get-Content frontend\.npmrc) -match '^@asakurayunoi:registry=') | Select-Object -First 1) -replace '^.*//','').Trim().TrimEnd('/'); $token = (gh auth token).Trim(); $npmrc = "$env:USERPROFILE\.npmrc"; $lines = @(if (Test-Path $npmrc) { Get-Content $npmrc | Where-Object { $_ -notlike "//$reg/:_authToken=*" -and $_ -notlike "//True/:_authToken=*" } }); Set-Content -Path $npmrc -Value ($lines + "//$reg/:_authToken=$token")
```

> 每次令牌过期（约 8 小时）或报 `401 Unauthorized` 时，重新复制对应平台的整行命令执行一次即可。

### 2. 复制配置文件&数据库（可选）

在服务器后端下载 **当期配置文件（config.yaml）** ，置于 `./config.yaml`

下载 **当期数据库（ymtv.sqlite）** ，置于 `./data/ymtv.sqlite`

### 3. 启动前端

请使用 **`pnpm`**

```bash
cd frontend && pnpm install
pnpm run build
```

### 4. 启动后端

```bash
cargo run
```

默认监听 `0.0.0.0:8192`，健康检查端点为 `GET /api/health`。

## 构建与部署

### Linux服务端 (`amd64`) 镜像构建打包脚本

本项目在 `DevTools/package/` 下提供了一键构建与导出镜像包的工具（详情见 `DevTools/package/README.md`）：

```bash
./DevTools/package/package.sh
```

Windows PowerShell：

```powershell
.\DevTools\package\package.ps1
```

## 开发规范（协作必读）

### 1. YunoPass 前端认证必须使用 SDK

- **唯一入口**：`frontend/src/lib/yunopass.ts` 中所有认证、资料更新、邮箱验证与参数校验必须通过 `@asakurayunoi/yunopass-sdk` 调用。
- **禁止行为**：
  - 禁止从 `frontend/package.json` 或 lockfile 中移除 `@asakurayunoi/yunopass-sdk`。
  - 禁止将 SDK 调用替换为原生 `fetch` / HTTP API 直连，或在业务仓库中复制 `validateEmail`、`validatePassword`、`YunoPassError` 等逻辑。
  - 若 SDK 存在接口缺失或行为缺陷，应在 **YunoPass 仓库的 `sdk/`** 修复并发版，再在本仓库升级依赖版本。

### 2. 媒体处理坚持浏览器本地完成

- 禁止重新引入 `ffmpeg`、`ffprobe`、`cwebp` 等服务端二进制转码依赖。
- 后端写入上传记录时保持 `transcode_status = 'none'`，同时保留对历史数据库中 `uploads.variants_json` 字段的兼容读取。

### 3. 包管理器与提交前自检

- 前端依赖统一使用 `pnpm`，提交代码前确认：
  - 未提交 `.env`、`config.yaml`、个人 `~/.npmrc` 或任何包含密钥/Token 的文件；
  - `frontend/package.json` 仍保留 `"@asakurayunoi/yunopass-sdk"`；
  - 已通过 `pnpm run build` 类型检查与打包验证。

## 常见问题

**`[ERR_PNPM_FETCH_401] GET .../@asakurayunoi%2Fyunopass-sdk: Unauthorized - 401`**  
本地 `~/.npmrc` 中缺失令牌、使用了无 `read:packages` 权限的令牌，或 `gho_...` 临时令牌已过期。请按「快速开始 → 1. 配置 GitHub Packages 认证」更换为带 `read:packages` 的 Classic PAT（`ghp_...`）。

**`vue-tsc: command not found`（伴随 `Moving ... to "node_modules/.ignored"`）**  
此前使用 `npm` 安装过依赖，切换为 `pnpm` 后触发了安装前校验并将旧依赖移走。配置好令牌后执行：

```bash
cd frontend
rm -rf node_modules/.ignored
pnpm install && pnpm run build
```

**安装依赖时出现 `ECONNRESET` 或 `UND_ERR_CONNECT_TIMEOUT`**  
属于访问包仓库时的网络抖动或代理超时，检查本地代理状态后重试 `pnpm install`。

## 安全说明

- 切勿在公开仓库、Issue 或 PR 中粘贴 `config.yaml`、`.env`、R2 凭证、Client Secret 或 GitHub Token。
- 若发现令牌意外泄露，请立即在 GitHub 或对应云平台吊销并重新签发。
