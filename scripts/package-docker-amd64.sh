#!/usr/bin/env bash
# ==============================================================================
# YMTV - 打包源码为 zip 上传至服务器构建并部署 (含交互式配置 TUI)
# 上传到服务器解压后执行 ./deploy.sh 或 docker compose up -d --build 即可运行
# ==============================================================================

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
if [ -f "$SCRIPT_DIR/Cargo.toml" ]; then
    PROJECT_DIR="$SCRIPT_DIR"
else
    PROJECT_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
fi

OUTPUT_DIR="$PROJECT_DIR/release-docker"
STAGE_DIR="$OUTPUT_DIR/ymtv-web"
ZIP_FILE="$OUTPUT_DIR/ymtv-web-src.zip"

GREEN='\033[0;32m'
CYAN='\033[0;36m'
YELLOW='\033[1;33m'
RED='\033[0;31m'
BOLD='\033[1m'
NC='\033[0m'

read_env_default() {
    local key="$1"
    local fallback="$2"
    local env_file="$PROJECT_DIR/.env"
    if [ -f "$env_file" ]; then
        local line
        line="$(grep -E "^${key}=" "$env_file" | tail -n 1 || true)"
        if [ -n "$line" ]; then
            local val="${line#*=}"
            val="${val#\"}"
            val="${val%\"}"
            val="${val#\'}"
            val="${val%\'}"
            if [ -n "$val" ]; then
                printf '%s' "$val"
                return
            fi
        fi
    fi
    printf '%s' "$fallback"
}

mask_secret() {
    local val="$1"
    if [ -z "$val" ]; then
        printf '(未设置)'
    elif [ ${#val} -le 8 ]; then
        printf '****'
    else
        printf '%s****%s' "${val:0:4}" "${val: -4}"
    fi
}

CFG_CONTAINER_NAME="$(read_env_default APP_CONTAINER_NAME "ymtv-web")"
CFG_HOST_PORT="$(read_env_default APP_HOST_PORT "127.0.0.1:8192")"
CFG_CONTAINER_PORT="$(read_env_default APP_CONTAINER_PORT "8192")"
CFG_PUBLIC_URL="$(read_env_default PUBLIC_URL "https://ymtv.yunoi.online")"
CFG_CORS_ORIGINS="$(read_env_default CORS_ALLOWED_ORIGINS "http://localhost:8192,https://ymtv.yunoi.online")"
CFG_SECURE_COOKIES="$(read_env_default SECURE_COOKIES "true")"
CFG_R2_ACCOUNT_ID="$(read_env_default R2_ACCOUNT_ID "")"
CFG_R2_ENDPOINT="$(read_env_default R2_ENDPOINT "")"
CFG_R2_BUCKET_NAME="$(read_env_default R2_BUCKET_NAME "ymtv-data")"
CFG_R2_SITE_BUCKET="$(read_env_default R2_SITE_RESOURCE_BUCKET "ymtv-data")"
CFG_R2_REGION="$(read_env_default R2_REGION "auto")"
CFG_R2_ACCESS_KEY="$(read_env_default R2_ACCESS_KEY_ID "")"
CFG_R2_SECRET_KEY="$(read_env_default R2_SECRET_ACCESS_KEY "")"
CFG_R2_PUBLIC_BASE="$(read_env_default R2_PUBLIC_BASE_URL "")"
CFG_ADMIN_STUDENT_ID="0000001"
CFG_ADMIN_NAME="小六子"
CFG_ADMIN_PASSWORD=""
CFG_INCLUDE_SQLITE="yes"

run_config_tui() {
    if [ ! -t 0 ]; then
        echo -e "${YELLOW}检测到非交互终端，将直接使用当前 .env 默认值打包。${NC}"
        return
    fi

    while true; do
        clear 2>/dev/null || true
        echo -e "${CYAN}================================================================${NC}"
        echo -e "${BOLD}${CYAN}        YMTV 源码部署包 (.zip) 配置向导 (交互式 TUI)            ${NC}"
        echo -e "${CYAN}================================================================${NC}"
        echo -e "输入编号修改对应项，输入 ${GREEN}c${NC} 或直接回车开始打包，输入 ${RED}q${NC} 退出。\n"
        printf "  ${YELLOW}1)${NC} 容器名称           : %s\n" "$CFG_CONTAINER_NAME"
        printf "  ${YELLOW}2)${NC} 宿主机绑定端口     : %s\n" "$CFG_HOST_PORT"
        printf "  ${YELLOW}3)${NC} 容器监听端口       : %s\n" "$CFG_CONTAINER_PORT"
        printf "  ${YELLOW}4)${NC} 站点公网 URL       : %s\n" "$CFG_PUBLIC_URL"
        printf "  ${YELLOW}5)${NC} CORS 允许来源      : %s\n" "$CFG_CORS_ORIGINS"
        printf "  ${YELLOW}6)${NC} SECURE_COOKIES     : %s\n" "$CFG_SECURE_COOKIES"
        printf "  ${YELLOW}7)${NC} R2 Account ID      : %s\n" "${CFG_R2_ACCOUNT_ID:-(未设置)}"
        printf "  ${YELLOW}8)${NC} R2 Endpoint        : %s\n" "${CFG_R2_ENDPOINT:-(未设置)}"
        printf "  ${YELLOW}9)${NC} 用户数据桶名       : %s\n" "$CFG_R2_BUCKET_NAME"
        printf " ${YELLOW}10)${NC} SiteResource 桶名  : %s\n" "$CFG_R2_SITE_BUCKET"
        printf " ${YELLOW}11)${NC} R2 Access Key ID   : %s\n" "$(mask_secret "$CFG_R2_ACCESS_KEY")"
        printf " ${YELLOW}12)${NC} R2 Secret Key      : %s\n" "$(mask_secret "$CFG_R2_SECRET_KEY")"
        printf " ${YELLOW}13)${NC} R2 公开域名(可选)  : %s\n" "${CFG_R2_PUBLIC_BASE:-(未设置)}"
        printf " ${YELLOW}14)${NC} 打包本地 SQLite    : %s (data/ymtv.sqlite)\n" "$CFG_INCLUDE_SQLITE"
        printf " ${YELLOW}15)${NC} 管理员密码覆盖     : %s (留空则不改动现有管理员)\n" "$(mask_secret "$CFG_ADMIN_PASSWORD")"
        echo ""
        read -r -p "请选择操作 [回车=开始打包 / 1-15=修改 / q=取消]: " choice
        case "${choice:-c}" in
            1) read -r -p "容器名称 [$CFG_CONTAINER_NAME]: " v; [ -n "$v" ] && CFG_CONTAINER_NAME="$v" ;;
            2) read -r -p "宿主机绑定端口 (如 127.0.0.1:8192) [$CFG_HOST_PORT]: " v; [ -n "$v" ] && CFG_HOST_PORT="$v" ;;
            3) read -r -p "容器监听端口 [$CFG_CONTAINER_PORT]: " v; [ -n "$v" ] && CFG_CONTAINER_PORT="$v" ;;
            4) read -r -p "站点公网 URL [$CFG_PUBLIC_URL]: " v; [ -n "$v" ] && CFG_PUBLIC_URL="$v" ;;
            5) read -r -p "CORS 允许来源 (逗号分隔) [$CFG_CORS_ORIGINS]: " v; [ -n "$v" ] && CFG_CORS_ORIGINS="$v" ;;
            6) read -r -p "SECURE_COOKIES (true/false) [$CFG_SECURE_COOKIES]: " v; [ -n "$v" ] && CFG_SECURE_COOKIES="$v" ;;
            7)
                read -r -p "R2 Account ID [$CFG_R2_ACCOUNT_ID]: " v
                if [ -n "$v" ]; then
                    CFG_R2_ACCOUNT_ID="$v"
                    if [ -z "$CFG_R2_ENDPOINT" ]; then
                        CFG_R2_ENDPOINT="https://${v}.r2.cloudflarestorage.com"
                    fi
                fi
                ;;
            8) read -r -p "R2 Endpoint (勿带桶名) [$CFG_R2_ENDPOINT]: " v; [ -n "$v" ] && CFG_R2_ENDPOINT="$v" ;;
            9) read -r -p "用户数据桶名 [$CFG_R2_BUCKET_NAME]: " v; [ -n "$v" ] && CFG_R2_BUCKET_NAME="$v" ;;
            10) read -r -p "SiteResource 桶名 [$CFG_R2_SITE_BUCKET]: " v; [ -n "$v" ] && CFG_R2_SITE_BUCKET="$v" ;;
            11) read -r -s -p "R2 Access Key ID (留空保持不变): " v; echo ""; [ -n "$v" ] && CFG_R2_ACCESS_KEY="$v" ;;
            12) read -r -s -p "R2 Secret Access Key (留空保持不变): " v; echo ""; [ -n "$v" ] && CFG_R2_SECRET_KEY="$v" ;;
            13) read -r -p "R2 公开访问域名 (可选, 输入 - 清空) [$CFG_R2_PUBLIC_BASE]: " v; if [ "$v" = "-" ]; then CFG_R2_PUBLIC_BASE=""; elif [ -n "$v" ]; then CFG_R2_PUBLIC_BASE="$v"; fi ;;
            14)
                if [ "$CFG_INCLUDE_SQLITE" = "yes" ]; then
                    CFG_INCLUDE_SQLITE="no"
                else
                    CFG_INCLUDE_SQLITE="yes"
                fi
                ;;
            15) read -r -s -p "管理员密码覆盖 (留空则跳过修改): " v; echo ""; [ -n "$v" ] && CFG_ADMIN_PASSWORD="$v" ;;
            c|C)
                break
                ;;
            q|Q)
                echo -e "${YELLOW}已取消打包。${NC}"
                exit 0
                ;;
            *)
                echo -e "${RED}无效选项，请重新输入。${NC}"
                sleep 1
                ;;
        esac
    done
}

echo -e "${CYAN}================================================================${NC}"
echo -e "${CYAN}          YMTV 源码打包工具（上传至服务器构建部署）              ${NC}"
echo -e "${CYAN}================================================================${NC}"
echo -e "项目目录: ${YELLOW}$PROJECT_DIR${NC}"
echo -e "输出文件: ${YELLOW}$ZIP_FILE${NC}"

run_config_tui

rm -rf "$STAGE_DIR" "$ZIP_FILE"
mkdir -p "$STAGE_DIR/data"

echo -e "\n${CYAN}>>> [1/3] 复制前后端构建所需源码（跳过 target/node_modules/.venv）...${NC}"
cp -f "$PROJECT_DIR/Cargo.toml" "$STAGE_DIR/"
[ -f "$PROJECT_DIR/Cargo.lock" ] && cp -f "$PROJECT_DIR/Cargo.lock" "$STAGE_DIR/"
cp -f "$PROJECT_DIR/Dockerfile" "$STAGE_DIR/"
cp -f "$PROJECT_DIR/config.example.yaml" "$STAGE_DIR/"
[ -f "$PROJECT_DIR/.dockerignore" ] && cp -f "$PROJECT_DIR/.dockerignore" "$STAGE_DIR/"

# 复制 backend（仅源码、迁移、种子、测试）
mkdir -p "$STAGE_DIR/backend"
cp -f "$PROJECT_DIR/backend/Cargo.toml" "$STAGE_DIR/backend/"
for d in src migrations seed tests; do
    if [ -d "$PROJECT_DIR/backend/$d" ]; then
        cp -R "$PROJECT_DIR/backend/$d" "$STAGE_DIR/backend/$d"
    fi
done

# 复制 frontend（排除 node_modules、dist、.DS_Store）
mkdir -p "$STAGE_DIR/frontend"
for f in package.json package-lock.json index.html vite.config.ts tailwind.config.ts tsconfig.json; do
    [ -f "$PROJECT_DIR/frontend/$f" ] && cp -f "$PROJECT_DIR/frontend/$f" "$STAGE_DIR/frontend/"
done
cp -R "$PROJECT_DIR/frontend/src" "$STAGE_DIR/frontend/src"

# 清理隐藏垃圾文件
find "$STAGE_DIR" -name ".DS_Store" -delete 2>/dev/null || true

# 可选打包本地 SQLite 数据库（使用在线备份 API 自动合并 WAL，确保数据完整）
if [ "$CFG_INCLUDE_SQLITE" = "yes" ] && [ -f "$PROJECT_DIR/data/ymtv.sqlite" ]; then
    python3 - "$PROJECT_DIR/data/ymtv.sqlite" "$STAGE_DIR/data/ymtv.sqlite" <<'PYBACKUP'
import sqlite3, sys
src_path, dst_path = sys.argv[1], sys.argv[2]
src = sqlite3.connect(src_path)
dst = sqlite3.connect(dst_path)
with dst:
    src.backup(dst)
dst.close()
src.close()
PYBACKUP
    echo -e "${GREEN}✓ 已包含本地 SQLite 完整快照（已合并 WAL）: data/ymtv.sqlite${NC}"
fi

echo -e "\n${CYAN}>>> [2/3] 生成服务器端配置文件 (.env / config.yaml / docker-compose.yml / deploy.sh)...${NC}"

cat > "$STAGE_DIR/.env" <<EOF
APP_CONTAINER_NAME=${CFG_CONTAINER_NAME}
APP_HOST_PORT=${CFG_HOST_PORT}
APP_CONTAINER_PORT=${CFG_CONTAINER_PORT}
LISTEN_ADDR=0.0.0.0:${CFG_CONTAINER_PORT}
DATA_DIR=/app/data
CONFIG_PATH=/app/config.yaml
FRONTEND_DIST=/app/frontend/dist
PUBLIC_URL=${CFG_PUBLIC_URL}
FRONTEND_ORIGIN=${CFG_PUBLIC_URL}
CORS_ALLOWED_ORIGINS=${CFG_CORS_ORIGINS}
DEV_MODE=false
SECURE_COOKIES=${CFG_SECURE_COOKIES}
R2_ACCOUNT_ID=${CFG_R2_ACCOUNT_ID}
R2_ENDPOINT=${CFG_R2_ENDPOINT}
R2_BUCKET_NAME=${CFG_R2_BUCKET_NAME}
R2_SITE_RESOURCE_BUCKET=${CFG_R2_SITE_BUCKET}
R2_REGION=${CFG_R2_REGION}
R2_ACCESS_KEY_ID=${CFG_R2_ACCESS_KEY}
R2_SECRET_ACCESS_KEY=${CFG_R2_SECRET_KEY}
R2_PUBLIC_BASE_URL=${CFG_R2_PUBLIC_BASE}
EOF
chmod 600 "$STAGE_DIR/.env"

cat > "$STAGE_DIR/config.yaml" <<EOF
server:
  listen_addr: "0.0.0.0:${CFG_CONTAINER_PORT}"
  public_url: "${CFG_PUBLIC_URL}"
  data_dir: "/app/data"
  database_path: "/app/data/ymtv.sqlite"
  secure_cookies: ${CFG_SECURE_COOKIES}
  dev_mode: false

cors:
  allowed_origins:
$(printf '%s' "$CFG_CORS_ORIGINS" | tr ',' '\n' | sed 's/^ *//;s/ *$//' | sed '/^$/d' | sed 's/^/    - "/;s/$/"/')

storage:
  max_upload_mb: 60
  max_image_mb: 12
  max_video_mb: 50
  r2_endpoint: "${CFG_R2_ENDPOINT}"
  r2_bucket: "${CFG_R2_BUCKET_NAME}"
  r2_site_resource_bucket: "${CFG_R2_SITE_BUCKET}"
  r2_region: "${CFG_R2_REGION}"
  r2_access_key_id: "${CFG_R2_ACCESS_KEY}"
  r2_secret_access_key: "${CFG_R2_SECRET_KEY}"
  r2_public_base_url: "${CFG_R2_PUBLIC_BASE}"
  presign_put_ttl_secs: 600
  presign_get_ttl_secs: 900

admin:
  student_id: "${CFG_ADMIN_STUDENT_ID}"
  name: "${CFG_ADMIN_NAME}"
  password: "${CFG_ADMIN_PASSWORD}"
EOF
chmod 600 "$STAGE_DIR/config.yaml"

cat > "$STAGE_DIR/docker-compose.yml" <<'EOF'
services:
  ymtv-web:
    build:
      context: .
      dockerfile: Dockerfile
    image: ymtv-web:latest
    container_name: ${APP_CONTAINER_NAME:-ymtv-web}
    restart: unless-stopped
    ports:
      - "${APP_HOST_PORT:-127.0.0.1:8192}:${APP_CONTAINER_PORT:-8192}"
    env_file:
      - .env
    volumes:
      - ./data:/app/data
      - ./config.yaml:/app/config.yaml:ro
    stop_grace_period: 15s
    healthcheck:
      test: ["CMD", "curl", "-fsS", "http://127.0.0.1:${APP_CONTAINER_PORT:-8192}/api/health"]
      interval: 30s
      timeout: 5s
      retries: 3
      start_period: 15s
EOF

cat > "$STAGE_DIR/deploy.sh" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
chmod 600 .env config.yaml 2>/dev/null || true
echo ">>> 在服务器上构建并启动 ymtv-web（含 ffmpeg / libwebp-tools）..."
docker compose up -d --build
echo ">>> 完成！查看状态: docker compose ps | 查看日志: docker compose logs -f"
EOF
chmod +x "$STAGE_DIR/deploy.sh"

echo -e "\n${CYAN}>>> [3/3] 压缩生成 zip 部署包...${NC}"
python3 - "$OUTPUT_DIR" "$STAGE_DIR" "$ZIP_FILE" <<'PY'
import os, sys, zipfile
from pathlib import Path

output_dir = Path(sys.argv[1])
stage_dir = Path(sys.argv[2])
zip_path = Path(sys.argv[3])

with zipfile.ZipFile(zip_path, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=6) as zf:
    for path in sorted(stage_dir.rglob("*")):
        arcname = path.relative_to(output_dir).as_posix()
        if path.is_dir():
            continue
        info = zipfile.ZipInfo.from_file(path, arcname)
        mode = os.stat(path).st_mode & 0o777
        info.external_attr = (mode | 0o100000) << 16
        info.compress_type = zipfile.ZIP_DEFLATED
        zf.writestr(info, path.read_bytes())

size_mb = zip_path.stat().st_size / 1024 / 1024
print(f"Created {zip_path} ({size_mb:.2f} MB)")
PY

rm -rf "$STAGE_DIR"

echo -e "\n${GREEN}================================================================${NC}"
echo -e "${GREEN}🎉 源码部署包已生成！${NC}"
echo -e "文件位置: ${YELLOW}$ZIP_FILE${NC}"
echo -e "\n上传到服务器后执行:"
echo -e "  ${CYAN}unzip -o ymtv-web-src.zip && cd ymtv-web && chmod +x deploy.sh && ./deploy.sh${NC}"
echo -e "${GREEN}================================================================${NC}"
