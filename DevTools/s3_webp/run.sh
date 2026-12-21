#!/usr/bin/env bash
# ==============================================================================
# YMTV S3/R2 静态资源 JPG -> WebP 转换工具启动器 (macOS / Linux)
# ==============================================================================

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ENTRY="$SCRIPT_DIR/convert_jpg_to_webp.py"

if command -v python3 >/dev/null 2>&1; then
  PYTHON_CMD="python3"
elif command -v python >/dev/null 2>&1; then
  PYTHON_CMD="python"
else
  echo "错误: 未检测到 python3 / python，请先安装 Python 3.10+" >&2
  exit 1
fi

exec "$PYTHON_CMD" "$ENTRY" "$@"
