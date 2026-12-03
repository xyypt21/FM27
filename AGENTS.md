# AGENTS.md

## 约束

- 修改后自动 commit；本地只构建 debug，release 交给 GitHub。
- 不复制、不修改上游 `FMLibreEditor`；`fmlibre-core`、`fmlibre-mem` 只通过 Cargo git revision 引用。
- 只做定向读取，不扫描全表；偏移只放上游 profile/layout。
- 标识符和 UI 用英文，注释、README、文档用中文。
- 日常开发在 `develop` 分支。

## 文档

- 只在文档已经不对时更新：功能、用法、配置、构建发布、文件结构发生了变化。
- 内部重构、注释调整、依赖小升级、格式修正不动文档。
- 要改就和引起变化的改动放在同一个 commit，不单独为文档开提交。
- 拿不准就先不改，等确实过时再补。

## 检查

- 提交前运行 `cargo fmt --all -- --check`、`cargo test --workspace`、`cargo clippy --workspace --all-targets -- -D warnings`。
