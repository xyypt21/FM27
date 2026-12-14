# 构建单文件 exe：先编译 Rust 桥，再用 PyInstaller 打包 fm27/main.py，
# 最后用 pdoc 重新生成 API 文档。
$ErrorActionPreference = "Stop"

$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$root = Split-Path -Parent $here

cargo build --release --manifest-path "$root\rust\Cargo.toml"

python -m PyInstaller `
    --noconfirm `
    --clean `
    --onefile `
    --console `
    --optimize 2 `
    --name fm27 `
    --distpath "$here\dist" `
    --workpath "$here\build" `
    --specpath "$here\build" `
    --paths "$here" `
    --exclude-module hashlib `
    --exclude-module decimal `
    --exclude-module bz2 `
    --exclude-module lzma `
    --exclude-module compression.zstd `
    --exclude-module unittest `
    --exclude-module doctest `
    --exclude-module pydoc `
    --exclude-module tkinter `
    --exclude-module sqlite3 `
    --exclude-module xml `
    --add-binary "$root\rust\target\release\fm27-bridge.exe;." `
    --add-data "$here\fm27\page.html;fm27" `
    --add-data "$here\fm27\pico.css;fm27" `
    "$here\fm27\main.py"

python -m pdoc `
    --docformat google `
    --output-directory "$here\docs" `
    "$here\fm27"

Write-Output "built: $here\dist\fm27.exe"
Write-Output "docs:  $here\docs\index.html"
