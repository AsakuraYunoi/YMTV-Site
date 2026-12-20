#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
chmod 600 .env config.yaml 2>/dev/null || true
echo ">>> 在服务器上构建并启动 ymtv-web（含 ffmpeg / libwebp-tools）..."
docker compose up -d --build
echo ">>> 完成！查看状态: docker compose ps | 查看日志: docker compose logs -f"
