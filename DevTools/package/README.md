# YMTV 打包工具 (`DevTools/package`)

用于将 YMTV 打包为面向 Linux (`amd64`) 的自包含 `.tar.gz` 部署包，包含镜像归档、`docker-compose.yml`、可选数据库/配置以及 `deploy.sh`。

## 目录结构

- `package.sh`：macOS / Linux 启动器
- `package.ps1`：Windows PowerShell 启动器
- `package_tui.py`：打包流程与交互式 TUI 主逻辑（纯 Python 标准库）
- `package_docker_image.py`：无 Docker Daemon 的 OCI / Docker v1.2 `amd64` 镜像构建器（注意：不含 `curl`，生产环境建议启用 Docker 构建）
- `.package_config.json`：运行后自动生成的本地配置缓存（建议加入 `.gitignore`）

## 使用方式

macOS / Linux：

```bash
./DevTools/package/package.sh
```

Windows PowerShell：

```powershell
.\DevTools\package\package.ps1
```

非交互模式（透传参数给 `package_tui.py`）：

```bash
./DevTools/package/package.sh --yes --data-mode none --config-mode none --env-mode none
```
