#!/usr/bin/env python3
"""
将 frontend/public/ 下的站点可变更静态资源（assets/、images/、favicon.png）
迁移到 Cloudflare R2 的 SiteResource/ 命名空间（或独立 R2_SITE_RESOURCE_BUCKET 桶）。

用法：
  # 仅扫描预览，不做任何上传
  python3 scripts/migrate_site_resources_to_r2.py --dry-run

  # 执行上传并生成 manifest.json（需要 boto3 与 .env 中的 R2 凭证）
  python3 scripts/migrate_site_resources_to_r2.py --apply --manifest data/site-resource-manifest.json
"""

from __future__ import annotations

import argparse
import json
import mimetypes
import os
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PUBLIC_DIR = ROOT / "frontend" / "public"
INCLUDE_TARGETS = ["favicon.png", "assets", "images"]


def load_dotenv(env_path: Path) -> None:
    if not env_path.is_file():
        return
    for raw_line in env_path.read_text(encoding="utf-8").splitlines():
        line = raw_line.strip()
        if not line or line.startswith("#") or "=" not in line:
            continue
        key, val = line.split("=", 1)
        key = key.strip()
        val = val.strip().strip('"').strip("'")
        if key and key not in os.environ:
            os.environ[key] = val


def guess_content_type(path: Path) -> str:
    ext = path.suffix.lower()
    if ext == ".webp":
        return "image/webp"
    if ext == ".webm":
        return "video/webm"
    if ext in (".jpg", ".jpeg"):
        return "image/jpeg"
    if ext == ".png":
        return "image/png"
    if ext == ".svg":
        return "image/svg+xml"
    mime, _ = mimetypes.guess_type(str(path))
    return mime or "application/octet-stream"


def collect_files() -> list[tuple[Path, str]]:
    items: list[tuple[Path, str]] = []
    if not PUBLIC_DIR.is_dir():
        return items
    for rel_name in INCLUDE_TARGETS:
        target = PUBLIC_DIR / rel_name
        if target.is_file():
            key = f"SiteResource/{rel_name}"
            items.append((target, key))
        elif target.is_dir():
            for file_path in sorted(target.rglob("*")):
                if not file_path.is_file() or file_path.name.startswith("."):
                    continue
                rel = file_path.relative_to(PUBLIC_DIR).as_posix()
                key = f"SiteResource/{rel}"
                items.append((file_path, key))
    return items


def main() -> int:
    parser = argparse.ArgumentParser(description="Migrate frontend/public static assets to R2 SiteResource/")
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--dry-run", action="store_true", help="仅列出待上传文件")
    mode.add_argument("--apply", action="store_true", help="实际上传到 R2")
    parser.add_argument("--manifest", default="", help="可选：输出映射 manifest JSON 文件路径")
    args = parser.parse_args()

    load_dotenv(ROOT / ".env")
    items = collect_files()
    total_bytes = sum(p.stat().st_size for p, _ in items)

    target_bucket = (
        os.environ.get("R2_SITE_RESOURCE_BUCKET")
        or os.environ.get("R2_BUCKET_NAME")
        or "ymtv-data"
    ).strip()
    print(f"目标桶: {target_bucket} | 前缀: SiteResource/ | 文件数: {len(items)} | 总体积: {total_bytes / 1024 / 1024:.2f} MB")

    manifest: dict[str, str] = {}
    for file_path, key in items:
        rel_url = "/" + file_path.relative_to(PUBLIC_DIR).as_posix()
        api_url = f"/api/site-resource/{key.removeprefix('SiteResource/')}"
        manifest[rel_url] = api_url
        if args.dry_run:
            size_kb = file_path.stat().st_size / 1024
            print(f"[DRY-RUN] {rel_url:35s} -> {key:45s} ({guess_content_type(file_path)}, {size_kb:.1f} KB)")

    if args.apply:
        endpoint = os.environ.get("R2_ENDPOINT", "").strip()
        access_key = os.environ.get("R2_ACCESS_KEY_ID", "").strip()
        secret_key = os.environ.get("R2_SECRET_ACCESS_KEY", "").strip()
        region = os.environ.get("R2_REGION", "auto").strip() or "auto"
        if not endpoint or not access_key or not secret_key:
            print("错误: 缺少 R2_ENDPOINT / R2_ACCESS_KEY_ID / R2_SECRET_ACCESS_KEY 环境变量", file=sys.stderr)
            return 1
        try:
            import boto3
            from botocore.config import Config
        except ImportError:
            print("错误: 请先安装 boto3: python3 -m pip install boto3", file=sys.stderr)
            return 1

        s3 = boto3.client(
            "s3",
            endpoint_url=endpoint,
            aws_access_key_id=access_key,
            aws_secret_access_key=secret_key,
            region_name=region,
            config=Config(s3={"addressing_style": "path"}),
        )
        uploaded = 0
        for file_path, key in items:
            ctype = guess_content_type(file_path)
            s3.upload_file(
                str(file_path),
                target_bucket,
                key,
                ExtraArgs={
                    "ContentType": ctype,
                    "CacheControl": "public, max-age=604800",
                },
            )
            uploaded += 1
            print(f"[UPLOADED] {key} ({ctype})")
        print(f"完成: 已上传 {uploaded}/{len(items)} 个 SiteResource 资源。")

    if args.manifest:
        out_path = Path(args.manifest)
        if not out_path.is_absolute():
            out_path = ROOT / out_path
        out_path.parent.mkdir(parents=True, exist_ok=True)
        out_path.write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
        print(f"已写入 manifest: {out_path}")

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
