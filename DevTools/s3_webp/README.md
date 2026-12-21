# S3 / R2 站点静态资源 JPG 转 WebP 工具 (`DevTools/s3_webp`)

用于将 S3 / Cloudflare R2 中站点静态资源（默认前缀 `SiteResource/`）下的 `.jpg` / `.jpeg` 下载到本地、转换为 `.webp`，并可选回传。

## 目录结构

- `run.sh`：macOS / Linux 启动器
- `run.ps1`：Windows PowerShell 启动器
- `convert_jpg_to_webp.py`：核心转换与上传逻辑

## 依赖安装

```bash
pip install boto3 pillow
```

（若已安装 `PyYAML` 会优先使用；未安装时会内置轻量解析 `config.yaml` 的 `storage` 段。）

## 配置来源

按以下优先级合并：

1. 命令行参数（`--bucket` / `--endpoint` / `--region`）
2. 环境变量（`R2_ENDPOINT` / `R2_REGION` / `R2_SITE_RESOURCE_BUCKET` / `R2_BUCKET` / `R2_ACCESS_KEY_ID` / `R2_SECRET_ACCESS_KEY`）
3. 项目根目录 `config.yaml` 的 `storage` 字段

## 使用方式

预览模式（默认仅下载与转换到本地 `.work/`，不会上传或删除）：

```bash
./DevTools/s3_webp/run.sh
```

正式上传（保留原图）：

```bash
./DevTools/s3_webp/run.sh --apply --skip-existing
```

调整质量或指定其他前缀（例如 `assets/`）：

```bash
./DevTools/s3_webp/run.sh --prefix SiteResource/ --quality 80 --apply
```

确认前端引用切换完毕后，上传并清理原图：

```bash
./DevTools/s3_webp/run.sh --apply --delete-source
```
