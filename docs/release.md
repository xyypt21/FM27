# 发布流程

发布沿用上游 FMLibreEditor 的做法：只在推送 `v*` 标签时构建，先确认该提交的 CI 已通过，再创建**草稿** Release，由维护者检查后手动发布。本地不构建 release。

## 1. 准备版本

确认 `main` 已包含要发布的改动，CI 通过。修改 `Cargo.toml` 里的 workspace 版本：

```toml
[workspace.package]
version = "0.2.0"
```

同步更新 [release-notes.md](release-notes.md)，提交并推送：

```powershell
git add Cargo.toml docs/release-notes.md
git commit -m "release: v0.2.0"
git push origin main
```

标签必须和 `Cargo.toml` 的版本一致，否则 release workflow 会在构建前失败。

## 2. 推送标签

```powershell
git tag v0.2.0
git push origin v0.2.0
```

也可以先在 GitHub Actions 里手动运行 **Release** workflow，只验证构建，不创建 Release。

## 3. workflow 做什么

`.github/workflows/release.yml`：

1. `windows` job 检查标签与版本一致，执行 `cargo build --release -p fm27-app`；
2. 把产物复制为 `dist/fm27.exe`，检查体积不超过 2 MiB；
3. 上传 `fm27-windows-x64` artifact；
4. `release` job 等待该提交的 CI 通过，下载 artifact，用 `gh release create --draft` 创建草稿，正文取 `docs/release-notes.md`。

CI 的检查项是 `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings` 和 `cargo test --workspace`，配置见 `.github/workflows/ci.yml`。

## 4. 手动发布

打开 GitHub 的 Releases 页面，检查草稿里的 `fm27.exe`、版本号和说明，确认后点击 **Publish release**。

## 常见问题

- **CI 未通过**：release job 会失败。先在标签上手动运行 CI（`gh workflow run ci.yml --ref v0.2.0`），再重新运行 release job。
- **体积超过 2 MiB**：构建失败。检查是否新增了大体积依赖，或调整 `Cargo.toml` 的 release profile。
- **标签与版本不一致**：删除标签后重新打：

  ```powershell
  git tag -d v0.2.0
  git push origin :refs/tags/v0.2.0
  ```
