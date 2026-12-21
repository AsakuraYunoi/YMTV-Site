#!/usr/bin/env python3
"""
S3 / Cloudflare R2 站点静态资源 JPG -> WebP 批量转换工具

默认从项目根目录 config.yaml 的 storage 字段读取 R2/S3 配置，
仅处理站点静态资源前缀（默认 SiteResource/）下的 .jpg / .jpeg 对象。
默认处于预览模式（不上传、不删除），传入 --apply 后才会正式上传。

依赖：pip install boto3 pillow （PyYAML 可选）
"""

from __future__ import annotations

import argparse
import os
import posixpath
import sys
from pathlib import Path
from typing import Any


REPO_ROOT = Path(__file__).resolve().parents[2]
DEFAULT_CONFIG_PATH = REPO_ROOT / "config.yaml"
DEFAULT_WORK_DIR = Path(__file__).resolve().parent / ".work"
DEFAULT_PREFIX = "SiteResource/"
DEFAULT_CACHE_CONTROL = "public, max-age=31536000, immutable"
JPG_EXTENSIONS = (".jpg", ".jpeg")


def _strip_yaml_value(raw: str) -> str:
    value = raw.strip()
    if not value:
        return ""
    if value[0] in ("'", '"') and value[-1] == value[0] and len(value) >= 2:
        return value[1:-1]
    if " #" in value:
        value = value.split(" #", 1)[0].rstrip()
    return value


def load_storage_config(config_path: Path) -> dict[str, Any]:
    """读取 config.yaml 中的 storage 配置段；未安装 PyYAML 时使用轻量解析。"""
    if not config_path.is_file():
        return {}

    text = config_path.read_text(encoding="utf-8")
    try:
        import yaml  # type: ignore

        data = yaml.safe_load(text) or {}
        if isinstance(data, dict) and isinstance(data.get("storage"), dict):
            return dict(data["storage"])
        return {}
    except ImportError:
        pass

    result: dict[str, Any] = {}
    in_storage = False
    storage_indent: int | None = None
    for line in text.splitlines():
        stripped = line.strip()
        if not stripped or stripped.startswith("#"):
            continue
        indent = len(line) - len(line.lstrip(" "))
        if indent == 0:
            in_storage = stripped.startswith("storage:")
            storage_indent = None
            continue
        if not in_storage:
            continue
        if storage_indent is None:
            storage_indent = indent
        if indent < storage_indent:
            in_storage = False
            continue
        if indent != storage_indent or ":" not in stripped:
            continue
        key, raw_val = stripped.split(":", 1)
        result[key.strip()] = _strip_yaml_value(raw_val)
    return result


def non_empty_env(name: str) -> str | None:
    value = os.environ.get(name, "").strip()
    return value or None


def resolve_s3_settings(args: argparse.Namespace) -> dict[str, str]:
    """合并优先级：CLI 参数 > 环境变量 > config.yaml。"""
    cfg = load_storage_config(Path(args.config))

    endpoint = (
        args.endpoint
        or non_empty_env("R2_ENDPOINT")
        or str(cfg.get("endpoint") or "").strip()
    ).rstrip("/")
    region = (
        args.region
        or non_empty_env("R2_REGION")
        or str(cfg.get("region") or "").strip()
        or "auto"
    )
    bucket_default = (
        non_empty_env("R2_BUCKET")
        or str(cfg.get("bucket") or "").strip()
    )
    site_bucket = (
        non_empty_env("R2_SITE_RESOURCE_BUCKET")
        or str(cfg.get("site_resource_bucket") or "").strip()
    )
    bucket = args.bucket or site_bucket or bucket_default
    access_key = (
        non_empty_env("R2_ACCESS_KEY_ID")
        or non_empty_env("AWS_ACCESS_KEY_ID")
        or str(cfg.get("access_key_id") or "").strip()
    )
    secret_key = (
        non_empty_env("R2_SECRET_ACCESS_KEY")
        or non_empty_env("AWS_SECRET_ACCESS_KEY")
        or str(cfg.get("secret_access_key") or "").strip()
    )

    missing = []
    if not bucket:
        missing.append("bucket (--bucket / storage.site_resource_bucket)")
    if not access_key:
        missing.append("access_key_id (R2_ACCESS_KEY_ID / storage.access_key_id)")
    if not secret_key:
        missing.append("secret_access_key (R2_SECRET_ACCESS_KEY / storage.secret_access_key)")
    if missing:
        raise ValueError("缺少必要的 S3/R2 配置: " + ", ".join(missing))

    return {
        "endpoint": endpoint,
        "region": region,
        "bucket": bucket,
        "access_key": access_key,
        "secret_key": secret_key,
    }


def build_s3_client(settings: dict[str, str]):
    try:
        import boto3
        from botocore.config import Config
    except ImportError as exc:
        raise RuntimeError(
            "缺少依赖 boto3，请先执行: pip install boto3 pillow"
        ) from exc

    kwargs: dict[str, Any] = {
        "service_name": "s3",
        "region_name": settings["region"],
        "aws_access_key_id": settings["access_key"],
        "aws_secret_access_key": settings["secret_key"],
        "config": Config(s3={"addressing_style": "path"}),
    }
    if settings["endpoint"]:
        kwargs["endpoint_url"] = settings["endpoint"]
    return boto3.client(**kwargs)


def normalize_prefix(raw: str) -> str:
    cleaned = raw.strip().lstrip("/")
    if cleaned and not cleaned.endswith("/"):
        cleaned += "/"
    return cleaned


def to_webp_key(object_key: str) -> str:
    base, _ext = posixpath.splitext(object_key)
    return f"{base}.webp"


def format_size(num_bytes: int) -> str:
    value = float(num_bytes)
    for unit in ("B", "KB", "MB", "GB"):
        if value < 1024 or unit == "GB":
            return f"{value:.1f} {unit}" if unit != "B" else f"{int(value)} B"
        value /= 1024
    return f"{num_bytes} B"


def list_target_keys(s3_client, bucket: str, prefix: str) -> tuple[list[str], set[str]]:
    jpg_keys: list[str] = []
    existing_webp: set[str] = set()

    paginator = s3_client.get_paginator("list_objects_v2")
    list_kwargs: dict[str, Any] = {"Bucket": bucket}
    if prefix:
        list_kwargs["Prefix"] = prefix

    for page in paginator.paginate(**list_kwargs):
        for obj in page.get("Contents", []):
            key = obj["Key"]
            lower = key.lower()
            if lower.endswith(JPG_EXTENSIONS):
                jpg_keys.append(key)
            elif lower.endswith(".webp"):
                existing_webp.add(key)

    return sorted(jpg_keys), existing_webp


def convert_file_to_webp(
    src_path: Path,
    dest_path: Path,
    quality: int,
    keep_exif: bool,
) -> tuple[int, int]:
    try:
        from PIL import Image, ImageOps
    except ImportError as exc:
        raise RuntimeError(
            "缺少依赖 pillow，请先执行: pip install boto3 pillow"
        ) from exc

    dest_path.parent.mkdir(parents=True, exist_ok=True)
    with Image.open(src_path) as img:
        img = ImageOps.exif_transpose(img)
        if img.mode not in ("RGB", "RGBA"):
            img = img.convert("RGB")
        save_kwargs: dict[str, Any] = {
            "format": "WEBP",
            "quality": quality,
            "method": 6,
        }
        if keep_exif and "exif" in img.info:
            save_kwargs["exif"] = img.info["exif"]
        img.save(dest_path, **save_kwargs)

    return src_path.stat().st_size, dest_path.stat().st_size


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description="从 S3/R2 站点静态资源目录下载 JPG/JPEG，转换为 WebP 后上传。"
    )
    parser.add_argument(
        "--config",
        default=str(DEFAULT_CONFIG_PATH),
        help=f"config.yaml 路径（默认: {DEFAULT_CONFIG_PATH}）",
    )
    parser.add_argument("--bucket", default="", help="覆盖目标 Bucket（默认读取 storage.site_resource_bucket）")
    parser.add_argument(
        "--prefix",
        default=DEFAULT_PREFIX,
        help=f"扫描前缀（默认: {DEFAULT_PREFIX}，传空字符串表示整桶）",
    )
    parser.add_argument("--endpoint", default="", help="覆盖 S3/R2 Endpoint URL")
    parser.add_argument("--region", default="", help="覆盖 Region（R2 一般为 auto）")
    parser.add_argument(
        "--quality",
        type=int,
        default=82,
        help="WebP 压缩质量 0-100（默认: 82）",
    )
    parser.add_argument(
        "--work-dir",
        default=str(DEFAULT_WORK_DIR),
        help=f"本地缓存目录（默认: {DEFAULT_WORK_DIR}）",
    )
    parser.add_argument(
        "--cache-control",
        default=DEFAULT_CACHE_CONTROL,
        help="上传 WebP 时设置的 Cache-Control 响应头",
    )
    parser.add_argument(
        "--skip-existing",
        action="store_true",
        help="若 S3 中已存在同名 .webp 对象则跳过",
    )
    parser.add_argument(
        "--keep-exif",
        action="store_true",
        help="保留 EXIF 元数据（默认移除以减小体积）",
    )
    parser.add_argument(
        "--apply",
        action="store_true",
        help="正式上传 WebP 到 S3/R2（不加此参数时仅下载、转换并预览）",
    )
    parser.add_argument(
        "--delete-source",
        action="store_true",
        help="上传成功后删除 S3/R2 上的原 JPG/JPEG（需同时传入 --apply）",
    )
    return parser.parse_args()


def main() -> int:
    args = parse_args()
    if not (0 <= args.quality <= 100):
        print("错误: --quality 必须在 0 到 100 之间", file=sys.stderr)
        return 1
    if args.delete_source and not args.apply:
        print("错误: --delete-source 必须与 --apply 同时使用", file=sys.stderr)
        return 1

    try:
        settings = resolve_s3_settings(args)
        s3 = build_s3_client(settings)
    except (ValueError, RuntimeError) as exc:
        print(f"错误: {exc}", file=sys.stderr)
        return 1

    prefix = normalize_prefix(args.prefix)
    work_dir = Path(args.work_dir).resolve()
    src_dir = work_dir / "src"
    out_dir = work_dir / "out"
    src_dir.mkdir(parents=True, exist_ok=True)
    out_dir.mkdir(parents=True, exist_ok=True)

    bucket = settings["bucket"]
    print(f"目标存储: bucket={bucket} prefix={prefix or '(整桶)'}")
    print(f"运行模式: {'正式上传 (--apply)' if args.apply else '预览模式 (未传 --apply，不会上传)'}")

    jpg_keys, existing_webp = list_target_keys(s3, bucket, prefix)
    if not jpg_keys:
        print("未找到匹配的 .jpg / .jpeg 对象。")
        return 0

    seen_targets: dict[str, str] = {}
    targets: list[tuple[str, str]] = []
    skipped = 0
    for key in jpg_keys:
        webp_key = to_webp_key(key)
        if args.skip_existing and webp_key in existing_webp:
            skipped += 1
            continue
        if webp_key in seen_targets:
            print(
                f"警告: 发现大小写重名冲突 {seen_targets[webp_key]} 与 {key} -> {webp_key}，将覆盖后者",
                file=sys.stderr,
            )
        seen_targets[webp_key] = key
        targets.append((key, webp_key))

    print(f"扫描到 {len(jpg_keys)} 张 JPG/JPEG，待处理 {len(targets)} 张，跳过 {skipped} 张。")
    if not targets:
        return 0

    total_src_bytes = 0
    total_out_bytes = 0
    uploaded = 0
    deleted = 0

    for idx, (jpg_key, webp_key) in enumerate(targets, start=1):
        local_src = src_dir / Path(jpg_key)
        local_out = out_dir / Path(webp_key)
        local_src.parent.mkdir(parents=True, exist_ok=True)

        print(f"[{idx}/{len(targets)}] 下载 {jpg_key} ...")
        s3.download_file(bucket, jpg_key, str(local_src))

        src_size, out_size = convert_file_to_webp(
            local_src,
            local_out,
            quality=args.quality,
            keep_exif=args.keep_exif,
        )
        total_src_bytes += src_size
        total_out_bytes += out_size
        saved_pct = ((src_size - out_size) / src_size * 100) if src_size else 0.0
        print(
            f"    转换 -> {webp_key} "
            f"({format_size(src_size)} -> {format_size(out_size)}, 节省 {saved_pct:.1f}%)"
        )

        if args.apply:
            extra_args: dict[str, str] = {"ContentType": "image/webp"}
            if args.cache_control:
                extra_args["CacheControl"] = args.cache_control
            s3.upload_file(str(local_out), bucket, webp_key, ExtraArgs=extra_args)
            uploaded += 1
            print(f"    已上传 {webp_key}")

            if args.delete_source:
                s3.delete_object(Bucket=bucket, Key=jpg_key)
                deleted += 1
                print(f"    已删除原图 {jpg_key}")

    total_saved = total_src_bytes - total_out_bytes
    total_pct = (total_saved / total_src_bytes * 100) if total_src_bytes else 0.0
    print("\n统计:")
    print(f"  处理数量: {len(targets)} 张")
    print(
        f"  体积变化: {format_size(total_src_bytes)} -> {format_size(total_out_bytes)} "
        f"(节省 {format_size(total_saved)}, {total_pct:.1f}%)"
    )
    if args.apply:
        print(f"  已上传: {uploaded} 张" + (f"，已删除原图: {deleted} 张" if args.delete_source else ""))
    else:
        print("  当前为预览模式；确认输出目录与体积效果无误后，追加 --apply 正式上传。")
    print(f"  本地目录: {work_dir}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
