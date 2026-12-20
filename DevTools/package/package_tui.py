#!/usr/bin/env python3
"""
YMTV -> Linux (amd64) Docker 部署包打包 TUI
纯 Python 标准库实现，零额外依赖。
生成一个自包含的 .tar.gz 部署包，上传到 Linux 服务器解压后运行 ./deploy.sh 即可直接覆盖镜像并重启。
"""

from __future__ import annotations

import argparse
import datetime as dt
import gzip
import json
import os
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import textwrap
from pathlib import Path

PACKAGE_DIR = Path(__file__).resolve().parent
DEVTOOLS_DIR = PACKAGE_DIR.parent
PROJECT_DIR = DEVTOOLS_DIR.parent
CONFIG_FILE = PACKAGE_DIR / ".package_config.json"
DEFAULT_OUTPUT_DIR = PROJECT_DIR / "release-docker"
DEFAULT_SERVER_DIR = "/opt/ymtv-web"
TARGET_ARCH = "x86_64-unknown-linux-musl"
DOCKER_PLATFORM = "linux/amd64"
BINARY_NAME = "ymtv-server"
IMAGE_ARCHIVE_NAME = "ymtv-web-amd64.tar.gz"

# Ensure local imports work when invoked from any working directory
if str(PACKAGE_DIR) not in sys.path:
    sys.path.insert(0, str(PACKAGE_DIR))

from package_docker_image import create_docker_image  # noqa: E402

# ANSI Colors
RESET = "\033[0m"
BOLD = "\033[1m"
DIM = "\033[2m"
CYAN = "\033[0;36m"
GREEN = "\033[0;32m"
YELLOW = "\033[1;33m"
RED = "\033[0;31m"

DEFAULT_CONFIG = {
    "image_name": "ymtv-web:latest",
    "container_name": "ymtv-web",
    "port": 8192,
    "rebuild_frontend": True,
    "build_mode": "auto",        # auto | zigbuild | docker
    "data_mode": "none",         # none | db | full
    "config_mode": "none",       # none | local
    "env_mode": "none",          # none | local
    "output_dir": str(DEFAULT_OUTPUT_DIR),
    "server_dir": DEFAULT_SERVER_DIR,
}

BUILD_MODE_LABELS = {
    "auto": "自动检测 (优先 cargo-zigbuild，否则 Docker)",
    "zigbuild": "仅 cargo-zigbuild 交叉编译",
    "docker": "仅 Docker 多阶段构建 (Dockerfile)",
}

DATA_MODE_LABELS = {
    "none": "不打包本地 data/ (保留服务器数据)",
    "db": "仅打包 data/ymtv.sqlite (一致性快照)",
    "full": "打包 data/ymtv.sqlite + data/userdata/",
}

CONFIG_MODE_LABELS = {
    "none": "不打包本地 config.yaml (保留服务器配置)",
    "local": "打包本地 config.yaml (含密钥，谨慎)",
}

ENV_MODE_LABELS = {
    "none": "不打包本地 .env (保留服务器设置)",
    "local": "打包本地 .env (含密钥，谨慎)",
}


def load_config() -> dict:
    cfg = dict(DEFAULT_CONFIG)
    if CONFIG_FILE.exists():
        try:
            loaded = json.loads(CONFIG_FILE.read_text(encoding="utf-8"))
            if isinstance(loaded, dict):
                cfg.update({k: v for k, v in loaded.items() if k in DEFAULT_CONFIG})
        except Exception as e:
            print(f"{YELLOW}读取历史配置失败，已使用默认值: {e}{RESET}")
    if cfg["config_mode"] not in CONFIG_MODE_LABELS:
        cfg["config_mode"] = "none"
    if cfg["env_mode"] not in ENV_MODE_LABELS:
        cfg["env_mode"] = "none"
    return cfg


def save_config(cfg: dict) -> None:
    CONFIG_FILE.write_text(json.dumps(cfg, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def has_cmd(name: str) -> bool:
    return shutil.which(name) is not None


def docker_ready() -> bool:
    if not has_cmd("docker"):
        return False
    res = subprocess.run(
        ["docker", "info"],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    return res.returncode == 0


def dir_size_bytes(path: Path) -> int:
    if not path.exists():
        return 0
    if path.is_file():
        return path.stat().st_size
    total = 0
    for root, _dirs, files in os.walk(path):
        for f in files:
            fp = Path(root) / f
            try:
                total += fp.stat().st_size
            except OSError:
                pass
    return total


def fmt_size(num: int) -> str:
    if num <= 0:
        return "0 B"
    if num < 1024:
        return f"{num} B"
    if num < 1024 * 1024:
        return f"{num / 1024:.1f} KB"
    return f"{num / (1024 * 1024):.2f} MB"


def detect_env() -> dict:
    env = os.environ.copy()
    cargo_bin = str(Path.home() / ".cargo" / "bin")
    current_path = env.get("PATH", "")
    if cargo_bin not in current_path.split(os.pathsep):
        env["PATH"] = f"{cargo_bin}{os.pathsep}{current_path}" if current_path else cargo_bin
    npm_cmd = shutil.which("npm", path=env["PATH"])
    db_file = PROJECT_DIR / "data" / "ymtv.sqlite"
    userdata_dir = PROJECT_DIR / "data" / "userdata"
    config_file = PROJECT_DIR / "config.yaml"
    env_file = PROJECT_DIR / ".env"
    return {
        "env": env,
        "has_docker": docker_ready(),
        "has_zigbuild": (
            shutil.which("cargo-zigbuild", path=env["PATH"]) is not None
            and shutil.which("zig", path=env["PATH"]) is not None
        ),
        "has_npm": npm_cmd is not None,
        "npm_cmd": npm_cmd or "npm",
        "has_sqlite3": shutil.which("sqlite3", path=env["PATH"]) is not None,
        "db_exists": db_file.exists(),
        "db_size": db_file.stat().st_size if db_file.exists() else 0,
        "userdata_exists": userdata_dir.exists(),
        "userdata_size": dir_size_bytes(userdata_dir),
        "config_exists": config_file.exists(),
        "config_size": config_file.stat().st_size if config_file.exists() else 0,
        "env_exists": env_file.exists(),
        "env_size": env_file.stat().st_size if env_file.exists() else 0,
    }


def clear_screen() -> None:
    if sys.stdout.isatty():
        sys.stdout.write("\033[2J\033[H")
        sys.stdout.flush()


def cycle_value(current: str, options: list[str]) -> str:
    try:
        idx = options.index(current)
    except ValueError:
        return options[0]
    return options[(idx + 1) % len(options)]


def print_tui(cfg: dict, status: dict, message: str = "") -> None:
    clear_screen()
    print(f"{CYAN}{BOLD}╔══════════════════════════════════════════════════════════════════════╗{RESET}")
    print(f"{CYAN}{BOLD}║              YMTV (Linux amd64) Docker 打包发布 TUI                  ║{RESET}")
    print(f"{CYAN}{BOLD}╚══════════════════════════════════════════════════════════════════════╝{RESET}")

    d_tag = f"{GREEN}✓ Docker{RESET}" if status["has_docker"] else f"{DIM}✗ Docker{RESET}"
    z_tag = f"{GREEN}✓ zigbuild{RESET}" if status["has_zigbuild"] else f"{DIM}✗ zigbuild{RESET}"
    n_tag = f"{GREEN}✓ npm{RESET}" if status["has_npm"] else f"{DIM}✗ npm{RESET}"
    s_tag = f"{GREEN}✓ sqlite3{RESET}" if status["has_sqlite3"] else f"{DIM}✗ sqlite3{RESET}"
    db_info = (
        f"ymtv.sqlite ({fmt_size(status['db_size'])})"
        if status["db_exists"]
        else "未检测到 ymtv.sqlite"
    )
    userdata_info = (
        f"userdata/ ({fmt_size(status['userdata_size'])})"
        if status["userdata_exists"]
        else "userdata/ 不存在"
    )
    cfg_info = (
        f"config.yaml ({fmt_size(status['config_size'])})"
        if status["config_exists"]
        else "未检测到 config.yaml"
    )
    env_info = (
        f".env ({fmt_size(status['env_size'])})"
        if status["env_exists"]
        else ".env 不存在"
    )
    print(f" 环境状态: {d_tag}  {z_tag}  {n_tag}  {s_tag}")
    print(f" 本地数据: {DIM}{db_info} · {userdata_info}{RESET}")
    print(f" 本地配置: {DIM}{cfg_info} · {env_info}{RESET}")
    if not status["has_docker"]:
        print(f" {YELLOW}提示: 未检测到 Docker，无守护进程镜像不含 curl{RESET}")
    print(f"{DIM}{'─' * 72}{RESET}")

    print(f"  {BOLD}[1]{RESET} 镜像名称/标签 : {CYAN}{cfg['image_name']}{RESET}")
    print(f"  {BOLD}[2]{RESET} 容器名称      : {CYAN}{cfg['container_name']}{RESET}")
    print(f"  {BOLD}[3]{RESET} 服务端口      : {CYAN}{cfg['port']}{RESET}")
    fe_str = f"{GREEN}是 (npm run build){RESET}" if cfg["rebuild_frontend"] else f"{YELLOW}否 (复用现有 frontend/dist){RESET}"
    print(f"  {BOLD}[4]{RESET} 重建前端资源  : {fe_str}")
    print(f"  {BOLD}[5]{RESET} 后端构建方式  : {BUILD_MODE_LABELS[cfg['build_mode']]}")

    data_color = YELLOW if cfg["data_mode"] != "none" else DIM
    print(f"  {BOLD}[6]{RESET} 打包本地数据  : {data_color}{DATA_MODE_LABELS[cfg['data_mode']]}{RESET}")

    cfg_color = RED if cfg["config_mode"] == "local" else DIM
    print(f"  {BOLD}[7]{RESET} 打包本地配置  : {cfg_color}{CONFIG_MODE_LABELS[cfg['config_mode']]}{RESET}")

    env_color = RED if cfg["env_mode"] == "local" else DIM
    print(f"  {BOLD}[8]{RESET} 打包本地 .env : {env_color}{ENV_MODE_LABELS[cfg['env_mode']]}{RESET}")
    print(f"  {BOLD}[9]{RESET} 输出目录      : {DIM}{cfg['output_dir']}{RESET}")
    print(f"  {BOLD}[10]{RESET} 服务器目录   : {DIM}{cfg['server_dir']}{RESET}")
    print(f"{DIM}{'─' * 72}{RESET}")
    print(f"  {GREEN}{BOLD}[Enter / b]{RESET} 保存配置并开始打包     {CYAN}[s]{RESET} 仅保存配置     {DIM}[q]{RESET} 退出")
    if message:
        print(f"\n  {YELLOW}提示: {message}{RESET}")
    print()


def run_tui(cfg: dict, status: dict) -> dict | None:
    msg = ""
    while True:
        print_tui(cfg, status, msg)
        msg = ""
        try:
            choice = input(f"{BOLD}请选择操作 > {RESET}").strip().lower()
        except (EOFError, KeyboardInterrupt):
            print()
            return None

        if choice in ("", "b", "build"):
            save_config(cfg)
            return cfg
        elif choice in ("q", "quit", "exit"):
            return None
        elif choice in ("s", "save"):
            save_config(cfg)
            msg = f"配置已保存至 {CONFIG_FILE.relative_to(PROJECT_DIR)}"
        elif choice == "1":
            val = input(f"镜像名称/标签 [{cfg['image_name']}]: ").strip()
            if val:
                cfg["image_name"] = val
        elif choice == "2":
            val = input(f"容器名称 [{cfg['container_name']}]: ").strip()
            if val:
                cfg["container_name"] = val
        elif choice == "3":
            val = input(f"服务端口 [{cfg['port']}]: ").strip()
            if val.isdigit() and 1 <= int(val) <= 65535:
                cfg["port"] = int(val)
            elif val:
                msg = "端口必须是 1-65535 的整数"
        elif choice == "4":
            cfg["rebuild_frontend"] = not cfg["rebuild_frontend"]
        elif choice == "5":
            cfg["build_mode"] = cycle_value(cfg["build_mode"], ["auto", "zigbuild", "docker"])
        elif choice == "6":
            cfg["data_mode"] = cycle_value(cfg["data_mode"], ["none", "db", "full"])
            if cfg["data_mode"] != "none" and not status["db_exists"]:
                msg = "注意：当前未检测到 data/ymtv.sqlite，打包时将跳过数据库文件"
        elif choice == "7":
            cfg["config_mode"] = cycle_value(cfg["config_mode"], ["none", "local"])
            if cfg["config_mode"] == "local":
                if not status["config_exists"]:
                    msg = "注意：当前未检测到本地 config.yaml，打包时将跳过"
                else:
                    msg = "注意：当前本地 config.yaml 可能包含生产/测试密钥，请勿外泄部署包"
        elif choice == "8":
            cfg["env_mode"] = cycle_value(cfg["env_mode"], ["none", "local"])
            if cfg["env_mode"] == "local":
                if not status["env_exists"]:
                    msg = "注意：当前未检测到本地 .env，打包时将跳过"
                else:
                    msg = "注意：当前本地 .env 可能包含生产/测试密钥，请勿外泄部署包"
        elif choice == "9":
            val = input(f"输出目录 [{cfg['output_dir']}]: ").strip()
            if val:
                cfg["output_dir"] = str(Path(val).expanduser())
        elif choice == "10":
            val = input(f"服务器部署目录 [{cfg['server_dir']}]: ").strip()
            if val:
                cfg["server_dir"] = val.rstrip("/") or "/"
        else:
            msg = f"无效选项: {choice}"


def run_cmd(cmd: list[str], cwd: Path = PROJECT_DIR, env: dict | None = None) -> None:
    print(f"{DIM}$ {' '.join(cmd)}{RESET}")
    res = subprocess.run(cmd, cwd=str(cwd), env=env)
    if res.returncode != 0:
        raise RuntimeError(f"命令执行失败 (exit {res.returncode}): {' '.join(cmd)}")


def docker_save_gzip(image_name: str, output_path: Path, env: dict) -> None:
    """Stream `docker save` output through Python's gzip module (cross-platform, no external gzip required)."""
    print(f"{DIM}$ docker save {image_name} -> {output_path.name}{RESET}")
    proc = subprocess.Popen(["docker", "save", image_name], stdout=subprocess.PIPE, env=env)
    try:
        assert proc.stdout is not None
        with gzip.open(output_path, "wb") as gz_out:
            shutil.copyfileobj(proc.stdout, gz_out, length=1024 * 1024)
    finally:
        if proc.stdout:
            proc.stdout.close()
        ret = proc.wait()
    if ret != 0:
        raise RuntimeError(f"docker save {image_name} 失败 (exit {ret})")


def snapshot_sqlite(src_db: Path, dest_db: Path, has_sqlite3: bool) -> None:
    dest_db.parent.mkdir(parents=True, exist_ok=True)
    if has_sqlite3:
        print(f"{CYAN}  使用 sqlite3 .backup 生成一致性快照...{RESET}")
        run_cmd(["sqlite3", str(src_db), f".backup '{dest_db}'"])
    else:
        print(f"{YELLOW}  未检测到 sqlite3 CLI，直接复制 DB 及 WAL/SHM 文件...{RESET}")
        shutil.copy2(src_db, dest_db)
        for suffix in ("-wal", "-shm"):
            sidecar = Path(f"{src_db}{suffix}")
            if sidecar.exists():
                shutil.copy2(sidecar, Path(f"{dest_db}{suffix}"))


def generate_deploy_script(cfg: dict, bundle_manifest: dict) -> str:
    has_data = bundle_manifest["data_mode"] != "none"
    has_config = bundle_manifest["config_mode"] != "none"
    has_env = bundle_manifest["env_mode"] != "none"
    image_name = cfg["image_name"]
    container_name = cfg["container_name"]
    port = cfg["port"]
    server_dir = cfg.get("server_dir", DEFAULT_SERVER_DIR).rstrip("/") or "/"

    return textwrap.dedent(
        f"""\
        #!/usr/bin/env bash
        # ==============================================================================
        # YMTV Linux 服务器一键覆盖部署脚本
        # 用法:
        #   ./deploy.sh                          # 默认在当前目录直接覆盖镜像并重启
        #   ./deploy.sh --target {server_dir}   # 指定宿主机部署目录
        #   ./deploy.sh --overwrite-config       # 覆盖服务器已有 config.yaml（会自动备份）
        #   ./deploy.sh --overwrite-env          # 覆盖服务器已有 .env（会自动备份）
        #   ./deploy.sh --overwrite-data         # 覆盖服务器已有 data/（会自动备份）
        #   ./deploy.sh --yes                    # 跳过交互确认
        # ==============================================================================
        set -euo pipefail

        SCRIPT_DIR="$(cd "$(dirname "${{BASH_SOURCE[0]}}")" && pwd)"
        TARGET_DIR="$SCRIPT_DIR"
        OVERWRITE_CONFIG=false
        OVERWRITE_ENV=false
        OVERWRITE_DATA=false
        ASSUME_YES=false

        while [[ $# -gt 0 ]]; do
          case "$1" in
            --target)
              TARGET_DIR="$2"
              shift 2
              ;;
            --overwrite-config)
              OVERWRITE_CONFIG=true
              shift
              ;;
            --overwrite-env)
              OVERWRITE_ENV=true
              shift
              ;;
            --overwrite-data)
              OVERWRITE_DATA=true
              shift
              ;;
            -y|--yes)
              ASSUME_YES=true
              shift
              ;;
            *)
              echo "未知参数: $1"
              exit 1
              ;;
          esac
        done

        if ! command -v docker >/dev/null 2>&1; then
          echo "错误: 未检测到 docker 命令"
          exit 1
        fi

        if docker compose version >/dev/null 2>&1; then
          COMPOSE_CMD=(docker compose)
        elif command -v docker-compose >/dev/null 2>&1; then
          COMPOSE_CMD=(docker-compose)
        else
          echo "错误: 未检测到 docker compose 或 docker-compose"
          exit 1
        fi

        IMAGE_ARCHIVE="$SCRIPT_DIR/{IMAGE_ARCHIVE_NAME}"
        if [ ! -f "$IMAGE_ARCHIVE" ]; then
          echo "错误: 找不到镜像归档 $IMAGE_ARCHIVE"
          exit 1
        fi

        mkdir -p "$TARGET_DIR"
        TIMESTAMP="$(date +%Y%m%d-%H%M%S)"

        echo ">>> [1/4] 导入并覆盖 Docker 镜像 ({image_name})..."
        docker load -i "$IMAGE_ARCHIVE"

        echo ">>> [2/4] 同步编排与配置文件 -> $TARGET_DIR"
        if [ "$SCRIPT_DIR" != "$TARGET_DIR" ]; then
          cp -f "$SCRIPT_DIR/docker-compose.yml" "$TARGET_DIR/docker-compose.yml"
        fi

        if [ "{str(has_env).lower()}" = "true" ] && [ -f "$SCRIPT_DIR/.env" ]; then
          if [ ! -f "$TARGET_DIR/.env" ]; then
            cp -f "$SCRIPT_DIR/.env" "$TARGET_DIR/.env"
            echo "  已创建 $TARGET_DIR/.env"
          elif [ "$OVERWRITE_ENV" = true ]; then
            cp -f "$TARGET_DIR/.env" "$TARGET_DIR/.env.bak-$TIMESTAMP"
            cp -f "$SCRIPT_DIR/.env" "$TARGET_DIR/.env"
            echo "  已备份旧 .env 并覆盖（备份: .env.bak-$TIMESTAMP）"
          else
            echo "  保留服务器已有 $TARGET_DIR/.env（如需覆盖请加 --overwrite-env）"
          fi
        elif [ ! -f "$TARGET_DIR/.env" ]; then
          echo "  警告: 目标目录缺少 .env，请手动创建后再启动"
        fi

        if [ "{str(has_config).lower()}" = "true" ] && [ -f "$SCRIPT_DIR/config.yaml" ]; then
          if [ ! -f "$TARGET_DIR/config.yaml" ]; then
            cp -f "$SCRIPT_DIR/config.yaml" "$TARGET_DIR/config.yaml"
            echo "  已创建 $TARGET_DIR/config.yaml"
          elif [ "$OVERWRITE_CONFIG" = true ]; then
            cp -f "$TARGET_DIR/config.yaml" "$TARGET_DIR/config.yaml.bak-$TIMESTAMP"
            cp -f "$SCRIPT_DIR/config.yaml" "$TARGET_DIR/config.yaml"
            echo "  已备份旧 config.yaml 并覆盖（备份: config.yaml.bak-$TIMESTAMP）"
          else
            echo "  保留服务器已有 config.yaml（如需覆盖请加 --overwrite-config）"
          fi
        elif [ ! -f "$TARGET_DIR/config.yaml" ]; then
          echo "  警告: 目标目录缺少 config.yaml，请手动创建常规文件后再启动，避免 Docker 建为空目录"
        fi

        chmod 600 "$TARGET_DIR/.env" "$TARGET_DIR/config.yaml" 2>/dev/null || true

        if [ "{str(has_data).lower()}" = "true" ] && [ -d "$SCRIPT_DIR/data" ]; then
          DO_COPY_DATA=false
          if [ ! -f "$TARGET_DIR/data/ymtv.sqlite" ]; then
            DO_COPY_DATA=true
          elif [ "$OVERWRITE_DATA" = true ]; then
            DO_COPY_DATA=true
          elif [ "$ASSUME_YES" = false ] && [ -t 0 ]; then
            read -r -p "检测到服务器已有 data/ymtv.sqlite，是否备份后覆盖? [y/N]: " ANS
            if [[ "$ANS" =~ ^[Yy]$ ]]; then
              DO_COPY_DATA=true
            fi
          fi

          if [ "$DO_COPY_DATA" = true ]; then
            if [ -d "$TARGET_DIR/data" ]; then
              BACKUP_DIR="$TARGET_DIR/data.bak-$TIMESTAMP"
              cp -a "$TARGET_DIR/data" "$BACKUP_DIR"
              echo "  已备份现有 data/ -> $BACKUP_DIR"
            fi
            mkdir -p "$TARGET_DIR/data/userdata"
            if [ -f "$SCRIPT_DIR/data/ymtv.sqlite" ]; then
              rm -f "$TARGET_DIR/data/ymtv.sqlite-wal" "$TARGET_DIR/data/ymtv.sqlite-shm"
              cp -f "$SCRIPT_DIR/data/ymtv.sqlite" "$TARGET_DIR/data/ymtv.sqlite"
            fi
            if [ -d "$SCRIPT_DIR/data/userdata" ]; then
              cp -a "$SCRIPT_DIR/data/userdata/." "$TARGET_DIR/data/userdata/"
            fi
            echo "  已导入部署包中的 data/"
          else
            echo "  保留服务器已有 data/（如需覆盖请加 --overwrite-data）"
          fi
        else
          mkdir -p "$TARGET_DIR/data/userdata"
        fi

        echo ">>> [3/4] 强制重建并重启容器 ({container_name})..."
        cd "$TARGET_DIR"
        YMTV_IMAGE_NAME="{image_name}" APP_CONTAINER_NAME="{container_name}" "${{COMPOSE_CMD[@]}}" up -d --force-recreate --remove-orphans

        HEALTH_URL="http""://127.0.0.1:{port}/api/health"
        echo ">>> [4/4] 健康检查 $HEALTH_URL ..."
        OK=false
        for _i in $(seq 1 15); do
          if command -v curl >/dev/null 2>&1; then
            if curl -fsS "$HEALTH_URL" >/dev/null 2>&1; then
              OK=true
              break
            fi
          elif command -v wget >/dev/null 2>&1; then
            if wget -qO- "$HEALTH_URL" >/dev/null 2>&1; then
              OK=true
              break
            fi
          else
            echo "  未检测到 curl/wget，跳过 HTTP 健康检查"
            OK=true
            break
          fi
          sleep 1
        done

        if [ "$OK" = true ]; then
          echo "✓ 部署完成！容器状态："
        else
          echo "⚠ 健康检查暂未通过，请查看日志: ${{COMPOSE_CMD[*]}} logs -f --tail=50"
        fi
        "${{COMPOSE_CMD[@]}}" ps
        """
    )


def build_bundle(cfg: dict, status: dict) -> Path:
    env = status["env"]
    output_dir = Path(cfg["output_dir"]).expanduser().resolve()
    output_dir.mkdir(parents=True, exist_ok=True)

    timestamp = dt.datetime.now().strftime("%Y%m%d-%H%M%S")
    bundle_stem = f"ymtv-web-linux-amd64-{timestamp}"
    bundle_path = output_dir / f"{bundle_stem}.tar.gz"

    image_name = cfg["image_name"]
    build_mode = cfg["build_mode"]
    port = str(cfg["port"])

    use_zigbuild = False
    use_docker = status["has_docker"]
    if build_mode == "zigbuild":
        if not status["has_zigbuild"]:
            raise RuntimeError("已选择 cargo-zigbuild 模式，但未检测到 cargo-zigbuild 与 zig")
        use_zigbuild = True
    elif build_mode == "docker":
        if not status["has_docker"]:
            raise RuntimeError("已选择 Docker 构建模式，但 Docker 守护进程未运行")
        use_zigbuild = False
    else:
        if status["has_zigbuild"]:
            use_zigbuild = True
        elif status["has_docker"]:
            use_zigbuild = False
        else:
            raise RuntimeError("未检测到 cargo-zigbuild(+zig) 或运行中的 Docker 守护进程")

    with tempfile.TemporaryDirectory(prefix="ymtv_bundle_") as tmp:
        stage_dir = Path(tmp) / bundle_stem
        stage_dir.mkdir(parents=True, exist_ok=True)
        image_archive = stage_dir / IMAGE_ARCHIVE_NAME
        bin_copy_in_root = PROJECT_DIR / BINARY_NAME
        bin_built_path: Path | None = None

        try:
            print(f"\n{CYAN}>>> [1/4] 前端静态资源...{RESET}")
            if cfg["rebuild_frontend"]:
                if not status["has_npm"]:
                    raise RuntimeError("未检测到 npm，请关闭“重建前端资源”或先安装 Node.js")
                run_cmd([status["npm_cmd"], "--prefix", str(PROJECT_DIR / "frontend"), "run", "build"], env=env)
            else:
                if not (PROJECT_DIR / "frontend" / "dist" / "index.html").exists():
                    raise RuntimeError("未找到 frontend/dist/index.html，请先构建前端或开启“重建前端资源”")
                print(f"{GREEN}✓ 复用现有 frontend/dist{RESET}")

            print(f"\n{CYAN}>>> [2/4] 构建 linux/amd64 镜像 ({image_name})...{RESET}")
            if use_zigbuild:
                if has_cmd("rustup"):
                    installed = subprocess.check_output(
                        ["rustup", "target", "list", "--installed"], env=env, text=True
                    )
                    if TARGET_ARCH not in installed.splitlines():
                        run_cmd(["rustup", "target", "add", TARGET_ARCH], env=env)
                run_cmd(
                    ["cargo", "zigbuild", "--target", TARGET_ARCH, "--release", "--bin", BINARY_NAME],
                    env=env,
                )
                bin_built_path = PROJECT_DIR / "target" / TARGET_ARCH / "release" / BINARY_NAME

            if use_docker:
                if bin_built_path and bin_built_path.exists():
                    shutil.copy2(bin_built_path, bin_copy_in_root)
                    run_cmd(
                        [
                            "docker",
                            "build",
                            "--platform",
                            DOCKER_PLATFORM,
                            "-f",
                            str(PROJECT_DIR / "Dockerfile.local"),
                            "-t",
                            image_name,
                            str(PROJECT_DIR),
                        ],
                        env=env,
                    )
                else:
                    run_cmd(
                        [
                            "docker",
                            "buildx",
                            "build",
                            "--platform",
                            DOCKER_PLATFORM,
                            "-f",
                            str(PROJECT_DIR / "Dockerfile"),
                            "-t",
                            image_name,
                            "--load",
                            str(PROJECT_DIR),
                        ],
                        env=env,
                    )
                docker_save_gzip(image_name, image_archive, env)
            else:
                print(
                    f"{YELLOW}  警告: 当前未运行 Docker，将使用无守护进程镜像构建器。"
                    f"该镜像不含 curl，生产环境请启用 Docker 构建。{RESET}"
                )
                assert bin_built_path is not None
                create_docker_image(
                    image_name=image_name,
                    output_path=str(image_archive),
                    binary_path=str(bin_built_path),
                    binary_dest=f"/app/{BINARY_NAME}",
                    cmd=[f"/app/{BINARY_NAME}"],
                    workdir="/app",
                    envs=[
                        "PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin",
                        "TZ=Asia/Shanghai",
                        f"LISTEN_ADDR=0.0.0.0:{port}",
                        "DATA_DIR=/app/data",
                        "CONFIG_PATH=/app/config.yaml",
                        "FRONTEND_DIST=/app/frontend/dist",
                    ],
                    ports=[f"{port}/tcp"],
                    volumes=["/app/data"],
                    extra_files=[(str(PROJECT_DIR / "config.example.yaml"), "/app/config.example.yaml")],
                    extra_dirs=[(str(PROJECT_DIR / "frontend" / "dist"), "/app/frontend/dist")],
                    empty_dirs=["/app/frontend", "/app/data", "/app/data/userdata"],
                )

            print(f"\n{CYAN}>>> [3/4] 组装部署包内容...{RESET}")
            compose_text = (PROJECT_DIR / "docker-compose.yml").read_text(encoding="utf-8")
            compose_text = re.sub(
                r"^(\s*image:\s*).*$",
                f"\\1${{YMTV_IMAGE_NAME:-{image_name}}}",
                compose_text,
                count=1,
                flags=re.MULTILINE,
            )
            compose_text = re.sub(
                r"^(\s*container_name:\s*).*$",
                f"\\1${{APP_CONTAINER_NAME:-{cfg['container_name']}}}",
                compose_text,
                count=1,
                flags=re.MULTILINE,
            )
            (stage_dir / "docker-compose.yml").write_text(compose_text, encoding="utf-8")

            if cfg["config_mode"] == "local":
                local_cfg = PROJECT_DIR / "config.yaml"
                if local_cfg.exists():
                    shutil.copy2(local_cfg, stage_dir / "config.yaml")
                    print(f"{GREEN}  已包含本地 config.yaml{RESET}")
                else:
                    print(f"{YELLOW}  警告: 未找到本地 config.yaml，已跳过{RESET}")

            if cfg["env_mode"] == "local":
                local_env = PROJECT_DIR / ".env"
                if local_env.exists():
                    shutil.copy2(local_env, stage_dir / ".env")
                    print(f"{GREEN}  已包含本地 .env{RESET}")
                else:
                    print(f"{YELLOW}  警告: 未找到本地 .env，已跳过{RESET}")

            data_mode = cfg["data_mode"]
            if data_mode in ("db", "full"):
                src_db = PROJECT_DIR / "data" / "ymtv.sqlite"
                if src_db.exists():
                    snapshot_sqlite(src_db, stage_dir / "data" / "ymtv.sqlite", status["has_sqlite3"])
                else:
                    print(f"{YELLOW}  警告: 未找到 data/ymtv.sqlite，已跳过数据库打包{RESET}")
                if data_mode == "full":
                    src_userdata = PROJECT_DIR / "data" / "userdata"
                    if src_userdata.exists():
                        shutil.copytree(src_userdata, stage_dir / "data" / "userdata", dirs_exist_ok=True)
                        print(f"{GREEN}  已包含 data/userdata/{RESET}")

            bundle_manifest = {
                "service": "ymtv-web",
                "image_name": image_name,
                "container_name": cfg["container_name"],
                "port": cfg["port"],
                "platform": DOCKER_PLATFORM,
                "data_mode": data_mode,
                "config_mode": cfg["config_mode"],
                "env_mode": cfg["env_mode"],
                "created_at": dt.datetime.now().isoformat(timespec="seconds"),
            }
            (stage_dir / "bundle-manifest.json").write_text(
                json.dumps(bundle_manifest, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
            )

            deploy_sh = stage_dir / "deploy.sh"
            deploy_sh.write_text(generate_deploy_script(cfg, bundle_manifest), encoding="utf-8", newline="\n")
            deploy_sh.chmod(0o755)

            print(f"\n{CYAN}>>> [4/4] 压缩生成部署包 {bundle_path.name} ...{RESET}")
            with tarfile.open(bundle_path, mode="w:gz") as tar:
                tar.add(stage_dir, arcname=bundle_stem)

        finally:
            if bin_copy_in_root.exists():
                bin_copy_in_root.unlink(missing_ok=True)

    return bundle_path


def main() -> int:
    parser = argparse.ArgumentParser(description="YMTV Linux amd64 Docker 打包 TUI")
    parser.add_argument("--yes", "-y", action="store_true", help="使用已保存配置直接非交互打包")
    parser.add_argument("--data-mode", choices=["none", "db", "full"])
    parser.add_argument("--config-mode", choices=["none", "local"])
    parser.add_argument("--env-mode", choices=["none", "local"])
    parser.add_argument("--build-mode", choices=["auto", "zigbuild", "docker"])
    parser.add_argument("--no-frontend", action="store_true")
    parser.add_argument("--output-dir")
    parser.add_argument("--server-dir")
    args = parser.parse_args()

    cfg = load_config()
    if args.data_mode:
        cfg["data_mode"] = args.data_mode
    if args.config_mode:
        cfg["config_mode"] = args.config_mode
    if args.env_mode:
        cfg["env_mode"] = args.env_mode
    if args.build_mode:
        cfg["build_mode"] = args.build_mode
    if args.no_frontend:
        cfg["rebuild_frontend"] = False
    if args.output_dir:
        cfg["output_dir"] = str(Path(args.output_dir).expanduser())
    if args.server_dir:
        cfg["server_dir"] = args.server_dir.rstrip("/") or "/"

    status = detect_env()

    if not args.yes:
        selected = run_tui(cfg, status)
        if selected is None:
            print("已取消。")
            return 0
        cfg = selected
    else:
        save_config(cfg)

    try:
        bundle_path = build_bundle(cfg, status)
    except Exception as e:
        print(f"\n{RED}✗ 打包失败: {e}{RESET}")
        return 1

    size_str = fmt_size(bundle_path.stat().st_size)
    bundle_name = bundle_path.name
    bundle_stem = bundle_name.removesuffix(".tar.gz")
    server_dir = cfg.get("server_dir", DEFAULT_SERVER_DIR).rstrip("/") or "/"

    print(f"\n{GREEN}{BOLD}================================================================{RESET}")
    print(f"{GREEN}{BOLD}✓ 打包完成: {bundle_path} ({size_str}){RESET}")
    print(f"{GREEN}{BOLD}================================================================{RESET}")
    print(f"\n{BOLD}一行命令直接运行（在压缩包所在目录执行）:{RESET}")
    print(f"  {CYAN}tar -xzf {bundle_name} -C /tmp && sudo /tmp/{bundle_stem}/deploy.sh --target {server_dir} && rm -rf /tmp/{bundle_stem}{RESET}")
    print(f"{BOLD}deploy.sh 常用参数:{RESET}")
    print(f"  {CYAN}--target <目录>{RESET}      指定宿主机部署目录（当前配置: {server_dir}）")
    print(f"  {CYAN}--overwrite-config{RESET}   备份并覆盖服务器已有 config.yaml")
    print(f"  {CYAN}--overwrite-env{RESET}      备份并覆盖服务器已有 .env")
    print(f"  {CYAN}--overwrite-data{RESET}     备份并覆盖服务器已有 data/")
    print(f"  {CYAN}-y, --yes{RESET}            跳过交互确认\n")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
