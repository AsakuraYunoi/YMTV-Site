#!/usr/bin/env python3
"""将本地 data/userdata/ 媒体转码为 WebP/WebM 并迁移至 Cloudflare R2（ymtv-data）。

用法：
  python3 scripts/migrate_media_to_r2.py --dry-run
  python3 scripts/migrate_media_to_r2.py --apply

依赖：
  - 图片转 WebP：cwebp 或 Pillow（可选，缺失时保留原格式并告警）
  - 视频转 WebM：ffmpeg（可选，缺失时保留原格式并告警）
  - 上传至 R2：boto3（执行 --apply 时必需）
"""

from __future__ import annotations

import argparse
import json
import os
import shutil
import sqlite3
import subprocess
import tempfile
import uuid
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DATA_DIR = ROOT / "data"
DB_PATH = DATA_DIR / "ymtv.sqlite"
USERDATA_DIR = DATA_DIR / "userdata"
ENV_PATH = ROOT / ".env"

IMAGE_EXTS = {".jpg", ".jpeg", ".png", ".webp"}
VIDEO_EXTS = {".mp4", ".mov", ".webm"}


def load_env_file(path: Path) -> None:
    if not path.is_file():
        return
    for raw in path.read_text(encoding="utf-8").splitlines():
        line = raw.strip()
        if not line or line.startswith("#") or "=" not in line:
            continue
        k, v = line.split("=", 1)
        os.environ.setdefault(k.strip(), v.strip().strip('"').strip("'"))


def convert_media(src: Path, tmp_dir: Path) -> tuple[Path, str, str]:
    ext = src.suffix.lower()
    if ext in IMAGE_EXTS and ext != ".webp":
        dst = tmp_dir / f"{uuid.uuid4()}.webp"
        if shutil.which("cwebp"):
            subprocess.run(["cwebp", "-q", "82", str(src), "-o", str(dst)], check=True)
            return dst, "image/webp", "webp"
        try:
            from PIL import Image

            with Image.open(src) as img:
                img.save(dst, format="WEBP", quality=82, method=6)
            return dst, "image/webp", "webp"
        except Exception as exc:
            print(f"[warn] 跳过转码（未找到 cwebp/Pillow）：{src.name} ({exc})")

    if ext in VIDEO_EXTS and ext != ".webm":
        dst = tmp_dir / f"{uuid.uuid4()}.webm"
        if shutil.which("ffmpeg"):
            subprocess.run(
                [
                    "ffmpeg",
                    "-y",
                    "-i",
                    str(src),
                    "-c:v",
                    "libvpx-vp9",
                    "-crf",
                    "32",
                    "-b:v",
                    "0",
                    "-c:a",
                    "libopus",
                    "-b:a",
                    "96k",
                    str(dst),
                ],
                check=True,
            )
            return dst, "video/webm", "webm"
        print(f"[warn] 跳过转码（未找到 ffmpeg）：{src.name}")

    mime_map = {
        ".webp": "image/webp",
        ".jpg": "image/jpeg",
        ".jpeg": "image/jpeg",
        ".png": "image/png",
        ".gif": "image/gif",
        ".webm": "video/webm",
        ".mp4": "video/mp4",
        ".mov": "video/quicktime",
    }
    return src, mime_map.get(ext, "application/octet-stream"), ext.lstrip(".")


def build_key(old_url: str, ext: str, is_avatar: bool) -> str:
    now = datetime.now(timezone.utc)
    parts = old_url.strip("/").split("/")
    # /media/{member_id}/{filename}
    member_id = parts[1] if len(parts) >= 3 else "default"
    safe_member = "".join(c for c in member_id if c.isalnum() or c in "-_") or "default"
    if is_avatar:
        return f"userData/{safe_member}/avatars/{uuid.uuid4()}.{ext}"
    return f"userData/{safe_member}/posts/{now:%Y}/{now:%m}/{uuid.uuid4()}.{ext}"


def main() -> None:
    parser = argparse.ArgumentParser(description="Migrate local YMTV media to Cloudflare R2 (WebP/WebM)")
    parser.add_argument("--apply", action="store_true", help="真正上传 R2 并写回 SQLite（默认为 dry-run）")
    args = parser.parse_args()

    load_env_file(ENV_PATH)
    endpoint = os.environ.get("R2_ENDPOINT", "").strip().rstrip("/")
    bucket = os.environ.get("R2_BUCKET_NAME", "ymtv-data").strip()
    region = os.environ.get("R2_REGION", "auto").strip() or "auto"
    access_key = os.environ.get("R2_ACCESS_KEY_ID", "").strip()
    secret_key = os.environ.get("R2_SECRET_ACCESS_KEY", "").strip()
    public_base = os.environ.get("R2_PUBLIC_BASE_URL", "").strip().rstrip("/")

    if not DB_PATH.is_file():
        raise SystemExit(f"未找到数据库：{DB_PATH}")

    conn = sqlite3.connect(DB_PATH)
    cur = conn.cursor()

    avatar_urls = {
        r[0]
        for r in cur.execute("SELECT avatar_url FROM members WHERE avatar_url LIKE '/media/%'")
        if r[0]
    }
    avatar_urls.update(
        r[0]
        for r in cur.execute("SELECT banner_url FROM members WHERE banner_url LIKE '/media/%'")
        if r[0]
    )

    all_urls: set[str] = set()
    for sql in [
        "SELECT avatar_url FROM members WHERE avatar_url LIKE '/media/%'",
        "SELECT banner_url FROM members WHERE banner_url LIKE '/media/%'",
        "SELECT media_url FROM notes WHERE media_url LIKE '/media/%'",
        "SELECT poster_url FROM notes WHERE poster_url LIKE '/media/%'",
        "SELECT image_url FROM note_comments WHERE image_url LIKE '/media/%'",
        "SELECT front_image_url FROM storage_cards WHERE front_image_url LIKE '/media/%'",
        "SELECT image_url FROM carousel_slides WHERE image_url LIKE '/media/%'",
        "SELECT media_url FROM uploads WHERE media_url LIKE '/media/%'",
    ]:
        all_urls.update(r[0] for r in cur.execute(sql) if r[0])

    for (raw_json,) in cur.execute(
        "SELECT media_urls FROM notes WHERE media_urls IS NOT NULL AND media_urls != '[]'"
    ):
        for u in json.loads(raw_json):
            if isinstance(u, str) and u.startswith("/media/"):
                all_urls.add(u)

    print(f"发现待迁移本地媒体引用：{len(all_urls)} 项（mode={'APPLY' if args.apply else 'DRY-RUN'}）")
    if not all_urls:
        return

    s3_client = None
    if args.apply:
        if not (endpoint and access_key and secret_key):
            raise SystemExit("缺少 R2_ENDPOINT / R2_ACCESS_KEY_ID / R2_SECRET_ACCESS_KEY，请检查 .env")
        import boto3
        from botocore.config import Config

        s3_client = boto3.client(
            "s3",
            endpoint_url=endpoint,
            region_name=region,
            aws_access_key_id=access_key,
            aws_secret_access_key=secret_key,
            config=Config(s3={"addressing_style": "path"}),
        )
        backup_path = DB_PATH.with_suffix(".sqlite.bak")
        shutil.copy2(DB_PATH, backup_path)
        print(f"已备份数据库至：{backup_path}")

    mapping: dict[str, tuple[str, str, int]] = {}
    with tempfile.TemporaryDirectory() as tmp:
        tmp_dir = Path(tmp)
        for old_url in sorted(all_urls):
            rel = old_url.removeprefix("/media/").lstrip("/")
            local_path = USERDATA_DIR / rel
            if not local_path.is_file():
                print(f"[skip] 本地文件不存在：{local_path}")
                continue
            target_path, mime, ext = convert_media(local_path, tmp_dir)
            key = build_key(old_url, ext, old_url in avatar_urls)
            new_url = f"{public_base}/{key}" if public_base else f"/api/media/{key}"
            size = target_path.stat().st_size
            print(f"  {old_url} -> {new_url} ({mime}, {size} bytes)")
            if args.apply and s3_client is not None:
                s3_client.upload_file(
                    str(target_path),
                    bucket,
                    key,
                    ExtraArgs={"ContentType": mime},
                )
            mapping[old_url] = (new_url, mime, size)

    if not args.apply:
        print("\nDRY-RUN 完成，未上传任何对象或修改数据库。确认无误后请加 --apply 执行。")
        return

    with conn:
        for old_url, (new_url, mime, size) in mapping.items():
            for table, col in [
                ("members", "avatar_url"),
                ("members", "banner_url"),
                ("notes", "media_url"),
                ("notes", "poster_url"),
                ("note_comments", "image_url"),
                ("storage_cards", "front_image_url"),
                ("carousel_slides", "image_url"),
            ]:
                cur.execute(f"UPDATE {table} SET {col} = ? WHERE {col} = ?", (new_url, old_url))
            cur.execute(
                "UPDATE uploads SET media_url = ?, mime = ?, size = ? WHERE media_url = ?",
                (new_url, mime, size, old_url),
            )
        for note_id, raw_json in cur.execute(
            "SELECT id, media_urls FROM notes WHERE media_urls IS NOT NULL AND media_urls != '[]'"
        ).fetchall():
            urls = json.loads(raw_json)
            updated = [mapping[u][0] if u in mapping else u for u in urls]
            if updated != urls:
                cur.execute(
                    "UPDATE notes SET media_urls = ? WHERE id = ?",
                    (json.dumps(updated, ensure_ascii=False), note_id),
                )

    print(f"\n迁移完成：已上传并更新 {len(mapping)} 项引用。确认在线访问正常后，可手动归档 data/userdata/。")


if __name__ == "__main__":
    main()
