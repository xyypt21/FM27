# `pointer.rs` — 指针列表

## 职责

读取游戏用 `(begin, end, capacity)` 三个指针保存的列表。

这是 `fmlibre-core` 私有列表读取逻辑的副本，让成长工具无需 core 暴露接口也能遍历列表。

## 结构

```rust
pub(crate) struct PointerList {
    begin: u64,
    end: u64,
    capacity: u64,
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

## 函数

| 函数 | 说明 |
| --- | --- |
| `read(process, header)` | 使用默认上限读取 |
| `read_up_to(process, header, longest)` | 指定该列表允许的最大元素数 |
| `len()` | `(end - begin) / 8` |
| `elements(process)` | 把 `[begin, end)` 读成 `Vec<u64>` |

## 上限

```rust
pub(crate) const LONGEST_LIST: u64 = 2_000;
```

游戏自身的列表远小于这个值，超限说明地址不是列表。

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

## 相关文件

- `club.md`：俱乐部与球队列表
- `squad.md`：球员列表
- `transfer.md`：报价列表
