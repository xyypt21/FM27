# AGENTS.md

## 约束

- 修改后自动 commit；本地只构建 debug，release 交给 GitHub。
- 不复制、不修改上游 `FMLibreEditor`；`fmlibre-core`、`fmlibre-mem` 只通过 Cargo git revision 引用。
- 只做定向读取，不扫描全表；偏移只放上游 profile/layout。
- 标识符和 UI 用英文，注释、README、文档用中文。
- 日常开发在 `develop` 分支。

## 文档

- 平时改代码不动文档，只在发布新版本时集中更新。
- 发布前检查文档与当前行为是否一致，把这一版的变化一次写清。
- 文档改动和版本号、发布一起提交，不跟着日常提交走。

## 检查

- 提交前运行 `cargo fmt --all -- --check`、`cargo test --workspace`、`cargo clippy --workspace --all-targets -- -D warnings`。
