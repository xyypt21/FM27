# 构建单文件 exe：先编译 Rust 桥，再用 PyInstaller 打包 python/main.py。
$ErrorActionPreference = "Stop"

$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$root = Split-Path -Parent $here

cargo build --release --manifest-path "$root\rust\Cargo.toml"

python -m PyInstaller `
    --noconfirm `
    --clean `
    --onefile `
    --console `
    --name fm27 `
    --distpath "$here\dist" `
    --workpath "$here\build" `
    --specpath "$here\build" `
    --add-binary "$root\rust\target\release\fm27-bridge.exe;." `
    "$here\main.py"

Write-Output "built: $here\dist\fm27.exe"
