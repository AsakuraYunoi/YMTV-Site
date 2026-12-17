# READFORME — 运维与本地部署手册

## 1. 初始化配置

```bash
cp config.example.yaml config.yaml
cp .env.example .env
```

> **安全提醒**：根目录若仍存在旧版 `ymtv.toml`，其中包含历史弱密码，请尽快迁移至 `config.yaml` / `.env` 并删除旧文件。

## 2. 本地开发与构建

```bash
# 前端构建（产物输出至 frontend/dist）
npm --prefix frontend install
npm --prefix frontend run build

# 后端校验与构建（需本机安装 Rust 工具链）
cargo test
cargo clippy --all-targets -- -D warnings
cargo build --release --bin ymtv-server
```

## 3. Docker 编排与打包

```bash
# 一键构建 linux/amd64 镜像归档至 release-docker/
./package-docker-amd64.sh

# 使用 Docker Compose 启动
docker compose up -d --build

# 健康检查
curl -fsS http://127.0.0.1:8192/api/health
```

## 4. `.env` 核心变量

| 变量名 | 默认值 | 说明 |
| --- | --- | --- |
| `LISTEN_ADDR` | `0.0.0.0:8192` | 容器内监听地址 |
| `APP_HOST_PORT` | `127.0.0.1:8192` | 宿主机映射地址（建议仅绑回环交由反代） |
| `PUBLIC_URL` | `https://ymtv.yunoi.online` | 对外域名 |
| `CORS_ALLOWED_ORIGINS` | `http://localhost:8192,https://ymtv.yunoi.online` | CORS 白名单（逗号分隔） |
| `DATA_DIR` | `/app/data` | 持久化数据目录 |
| `CONFIG_PATH` | `/app/config.yaml` | 配置文件挂载路径（读写挂载） |
| `SECURE_COOKIES` | `true` | 生产 HTTPS 环境保持开启 |
| `R2_*` | 占位符 | Cloudflare R2 对象存储凭证（`ymtv-data`） |

## 5. 数据库备份

```bash
# 在线安全备份 SQLite WAL 数据库
sqlite3 ./data/ymtv.sqlite ".backup ./data/ymtv-backup-$(date +%F).sqlite"
```
