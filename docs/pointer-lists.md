# 指针列表

## 来源

游戏用 `(begin, end, capacity)` 三个指针保存列表。读取它的 `PointerList` 由 `fmlibre-core`
提供，本仓库不再保留副本；本地 `develop` 分支把上游的 `pub(crate)` 接口公开了出来，见
「上游分支」一节。

```rust
pub struct PointerList {
    // 私有字段
}

impl PointerList {
    pub fn read(process: &Process, header: u64) -> Result<Option<Self>, MoveError>;
    pub fn read_or_empty(process: &Process, header: u64) -> Result<Option<Self>, MoveError>;
    pub fn read_up_to(process: &Process, header: u64, longest: u64) -> Result<Option<Self>, MoveError>;
    pub fn len(&self) -> u64;
    pub fn elements(&self, process: &Process) -> Result<Vec<u64>, MoveError>;
}
```

## 头部

读取 24 字节，按小端解释为三个 `u64`：

```text
begin     end     capacity
```

## 合法性检查

```text
is_user_pointer(begin)
begin <= end <= capacity
(end - begin) 是 8 的倍数
(capacity - begin) 是 8 的倍数
capacity - begin <= 8 * longest
```

任何一条不满足就返回 `None`，调用方把它当作“不是列表”，而不是继续乱读。

## 上限

```rust
const LONGEST_LIST: u64 = 2_000;
```

游戏自身的列表远小于这个值，超限说明地址不是列表。报价列表这类容器用
`read_up_to(..., 200_000)` 指定更大的上限。

## 内存示例

一个合法的列表头（地址为示例）：

```text
列表头 0x0000_01F2_1A2B_6000
  +0x00  begin     0x0000_01F2_1A2B_6100
  +0x08  end       0x0000_01F2_1A2B_61C8
  +0x10  capacity  0x0000_01F2_1A2B_61C8
```

逐条检查：

```text
is_user_pointer(0x…6100)                         ✓
0x6100 <= 0x61C8 <= 0x61C8                       ✓
0x61C8 − 0x6100 = 0xC8 = 200，是 8 的倍数          ✓
0x61C8 − 0x6100 = 200 <= 8 × 2000                ✓
```

长度：

```text
len = (0x61C8 − 0x6100) / 8 = 200 / 8 = 25
```

指针区：

```text
0x0000_01F2_1A2B_6100  → 0x0000_01F2_1A2B_7000
0x0000_01F2_1A2B_6108  → 0x0000_01F2_1A2B_7040
...
0x0000_01F2_1A2B_61C0  → 0x0000_01F2_1A2B_7F00
```

### 非法头部

```text
列表头 0x0000_01F2_1A2B_6000
  +0x00  begin     0x0000_0000_0000_0010   ← 不是用户指针
  +0x08  end       0x0000_0000_0000_0018
  +0x10  capacity  0x0000_0000_0000_0020
```

`is_user_pointer(begin)` 失败，`read()` 返回 `None`。调用方应把它当作“没有列表”，而不是继续读。

### 空列表

```text
列表头 0x0000_01F2_1A2B_6000
  +0x00  begin     0x0000_01F2_1A2B_6100
  +0x08  end       0x0000_01F2_1A2B_6100
  +0x10  capacity  0x0000_01F2_1A2B_6100
```

合法但长度为 0，`elements()` 返回空 `Vec`。

## 上游分支

`xyypt21/FMLibreEditor` 的 `develop` 分支基于上游提交
`eb17f8f06007a570e550401358f6fa331bfb7610`，多出 `PointerList` 的公开化和 `growth` 模块。
本仓库直接引用这个分支：

```toml
fmlibre-core = { git = "https://github.com/xyypt21/FMLibreEditor.git", branch = "develop" }
```

## 相关文件

- [game-read-club.md](game-read-club.md)：俱乐部与球队列表
- [game-read-squad.md](game-read-squad.md)：球员列表
- [game-read-transfer.md](game-read-transfer.md)：报价列表
