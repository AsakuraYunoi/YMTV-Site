# ==============================================================================
# YMTV (linux/amd64) 打包工具启动器 (Windows PowerShell)
# ==============================================================================

$ErrorActionPreference = "Stop"

# Ensure UTF-8 output for box-drawing characters and Chinese text
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
$env:PYTHONUTF8 = "1"

$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$Entry = Join-Path $ScriptDir "package_tui.py"

if (Get-Command py -ErrorAction SilentlyContinue) {
    & py -3 $Entry @args
} elseif (Get-Command python3 -ErrorAction SilentlyContinue) {
    & python3 $Entry @args
} elseif (Get-Command python -ErrorAction SilentlyContinue) {
    & python $Entry @args
} else {
    Write-Error "错误: 未检测到 py / python3 / python，请先安装 Python 3.10+"
    exit 1
}

exit $LASTEXITCODE
