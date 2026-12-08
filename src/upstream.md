# `upstream.rs`

上游 `fmlibre-core` 留在 crate 内部、下游调不到的代码，逐字复制到这里。除公开性外不改逻辑：函数体、字段、注释都保持上游的样子。

```text
src/upstream.rs
  LONGEST_LIST          上游读取指针列表的上限
  PointerList           上游 transfer.rs 里的 pub(crate) PointerList
  person_shift          上游 players.rs 里的 pub(crate) person_shift
  name_score            上游 players.rs 里的 pub(crate) name_score
```

本仓库自己的读取逻辑不放在这里：

```text
players.rs   单个球员对象 → 字段（固定人员区块偏移）
squad.rs     俱乐部 → 球队 → 名单（调用 PointerList）
human.rs     训练经理 → 主控俱乐部
```

## 来源与许可

```text
仓库：https://github.com/tozmoz/FMLibreEditor
提交：35a2c4c469e745fb2683032b7433fffc8e3e1d83
许可：GPL-3.0-or-later（与本仓库一致）
```

`upstream.rs` 的文件头也记录了同样的来源。升级上游时按这里的 commit 对照。

FM27 的字段偏移还有一个可对照的来源：[barak14/fm-editor](https://github.com/barak14/fm-editor)（GPL-3.0-or-later）。它的 FM27 偏移与这里一致，上游的 `layout.toml` 也注明 FM27 字段先由它映射。所以两边相同可以作为旁证；但 Game Pass 相关的数据既然经上游转手，就不能把它当成完全独立的验证。

## 唯一的改动：公开性

上游把它们标成 `pub(crate)`，`fmlibre-core` 之外看不到。作为下游 crate，无论用什么宏或 `unsafe` 都绕不过去。所以复制时只把：

```rust
pub(crate) fn ...
pub(crate) struct ...
```

改成：

```rust
pub fn ...
pub struct ...
```

`upstream` 模块本身仍是 crate 私有，公开性只到本 crate 为止，不会暴露给 `tools/`。

另外有两个不属于逻辑的调整：

- 模块顶部加了 `#![allow(dead_code)]`：逐字副本里有些方法本仓库用不到（`read_or_empty`、`begin_address` 等），保留它们是为了让副本完整，不必为了消除警告删掉上游代码。
- `cargo fmt` 按本仓库默认规则重新折行。上游的 `rustfmt.toml` 宽度不同，所以空白和换行可能与上游 checkout 不完全一致；语义没有变化。

## 复制了哪些

### `PointerList`

来自上游 `crates/fmlibre-core/src/transfer.rs`：

```rust
const LONGEST_LIST: u64 = 2_000;

pub struct PointerList {
    header: u64,
    begin: u64,
    end: u64,
    capacity: u64,
}

impl PointerList {
    pub fn read(...)
    pub fn read_or_empty(...)
    pub fn read_up_to(...)
    pub fn len(...)
    pub fn begin_address(...)
    pub fn header(...)
    pub fn words(...)
    pub fn elements(...)
}
```

没有复制：

| 上游项 | 没复制的原因 |
| --- | --- |
| `room` | 需要 `HeapLayout`，上游没有从 `fmlibre_core` 导出它，下游拿不到 |
| `removal_patches` / `Patches` / `Patch` | 写回用，只读工具不需要 |

这些都不在读取路径上，少了它们不影响 `read` / `elements`。

### `person_shift` / `name_score`

来自上游 `crates/fmlibre-core/src/players.rs`。`person_shift` 在 `person_block_shifts` 的候选偏移里挑“姓名解码得分最高”的一个；`name_score` 数三个姓名片段里能解码的个数，并用 UID 是否为 0 先做排除。两个函数原样保留。

上游的 `read_players` 按对象 vtable 缓存探测结果；`players.rs` 现在固定使用 shift 0，不调用这两个函数。副本保留是为了和上游逐字对照，以后需要处理球员兼教练时可以重新接上。

## 为什么不直接依赖上游

`pub(crate)` 是编译期可见性，下游 crate 无法调用。可选的做法只有：

```text
1. 逐字复制需要的那部分（当前做法）
2. 让上游把它公开（提 PR 或维护 fork）
3. vendor / patch 上游源码（仓库变大，升级要手动合并）
```

选 1 是因为需要的代码量很小，而且复制后仍然只依赖上游公开的 layout、文本读取和错误类型。如果以后上游公开了这些函数，直接删除 `upstream.rs` 里对应的部分并改 `use` 即可。

## 维护检查

升级上游后：

```powershell
# 1. 看 Cargo.lock 现在锁定的 commit
Select-String -Path Cargo.lock -Pattern 'name = "fmlibre-core"' -Context 0,4

# 2. 看实际使用的 rev
cargo tree -p fm27-human-club | Select-String 'fmlibre-core'

# 3. 在 cargo 的 checkout 里对比
$checkout = '<checkout>\crates\fmlibre-core\src'
rg -n "pub\(crate\) struct PointerList" "$checkout\transfer.rs"
rg -n "pub\(crate\) fn (person_shift|name_score)" "$checkout\players.rs"
```

`<checkout>` 一般是：

```text
%USERPROFILE%\.cargo\git\checkouts\fmlibreeditor-*\<rev>\
```

如果设置了 `CARGO_HOME`，从实际值出发，例如本机是 `D:\scoop\persist\rustup\.cargo\git\checkouts\...`。

### 上游变化怎么处理

| 上游变化 | 处理 |
| --- | --- |
| `PointerList` 出现在 `pub use transfer` | 删除本文件里的副本，改调上游 |
| `person_shift` / `name_score` 变成公开 | 删除本文件里的副本，改调上游 |
| 函数签名或内部逻辑变化 | 按新 commit 重新逐字复制，不要手动改副本 |
| 新增了只读需要的字段/方法 | 同样逐字复制，不在这里写“改进版” |

判断副本是否过期时，先看 `Cargo.lock` 的 commit，再和文件头记录对比。版本没变就不用动。
