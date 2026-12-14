# 构建纯 Rust 单文件 exe：release 档编译 fm27-app，复制到 dist/fm27.exe。
# 目标机器不需要安装 Rust；页面和 Pico CSS 已经嵌在 exe 里。
$ErrorActionPreference = "Stop"

$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$binary = Join-Path $here "rust\target\release\fm27.exe"

cargo build --release --manifest-path "$here\rust\Cargo.toml" -p fm27-app

if (-not (Test-Path $binary)) {
    throw "release binary was not built: $binary"
}

$dist = Join-Path $here "dist"
New-Item -ItemType Directory -Force $dist | Out-Null
$output = Join-Path $dist "fm27.exe"
Copy-Item $binary $output -Force

$size = (Get-Item $output).Length
$limit = 2MB
if ($size -gt $limit) {
    throw "fm27.exe is $size bytes; the limit is $limit bytes"
}

Write-Output ("built: {0} ({1:N0} bytes)" -f $output, $size)
