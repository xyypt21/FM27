# AGENTS.md

## 约束

- 改动后自动 commit；本地只构建 debug，不构建 release；release 只在 GitHub 上生成。
- 不复制、不修改上游 `FMLibreEditor` 源码；`fmlibre-core`、`fmlibre-mem` 只通过 Cargo git 依赖按 revision 引用。
- 只做定向读取，不扫描俱乐部或球员全表；偏移只放上游 profile/layout。
- 代码标识符和界面文字用英文，代码注释用中文；README 与文档用中文。
- 日常开发在 `develop` 分支。
