# 指针列表（`pointer_list.rs`）

文件：`crates/fm27-game-read/src/pointer_list.rs`

## 这个文件写什么

游戏用三个指针保存动态数组的头部：

```text
begin     end     capacity
```

`begin` 是第一个元素的地址，`end` 是最后一个有效元素之后的地址，`capacity` 是
已分配空间的末尾地址。`PointerList` 把这 24 字节读成一个只读的列表视图：

```rust
pub(crate) struct PointerList {
    begin: u64,
    end: u64,
}

pub(crate) fn read(process, header) -> Result<Option<Self>, MoveError>;
pub(crate) fn read_up_to(process, header, longest) -> Result<Option<Self>, MoveError>;
pub(crate) fn len(&self) -> u64;
pub(crate) fn elements(&self, process) -> Result<Vec<u64>, MoveError>;
```

它不写内存，也不判断列表里的元素是什么对象；元素指针的含义由调用方负责。

## 为什么本地实现一份

上游 `fmlibre-core` 里也有同样的 `PointerList`，但它是 `pub(crate)`，外部 crate
无法使用。之前为了让 FM27 用上它，需要在 fork 里把它改成公开；现在 FM27 直接依赖
上游，因此把这段很小的读取逻辑放在本仓库：

- 不需要再维护 fork；
- 不需要上游为下游工具的局部需求改可见性；
- 这段结构简单、稳定，和 FM27 的 layout 没有关系。

它只读取列表头，不复制上游的布局表，也不修改游戏内存。

## 头部读取与合法性检查

```rust
let bytes = process.read_bytes(header, 24)?;
let (begin, end, capacity) = (word(0), word(1), word(2));
let sane = is_user_pointer(begin)
    && begin <= end
    && end <= capacity
    && (end - begin).is_multiple_of(8)
    && (capacity - begin).is_multiple_of(8)
    && capacity - begin <= 8 * longest;
Ok(sane.then_some(Self { begin, end }))
```

逐条含义：

| 检查 | 原因 |
| --- | --- |
| `is_user_pointer(begin)` | 起点必须像用户态地址 |
| `begin <= end` | 有效区间不能倒置 |
| `end <= capacity` | 有效元素不能超过分配空间 |
| `(end - begin)` 是 8 的倍数 | 元素是 8 字节指针 |
| `(capacity - begin)` 是 8 的倍数 | 容量也按 8 字节对齐 |
| `capacity - begin <= 8 * longest` | 防止错误头部让读取范围失控 |

任何一条不满足就返回 `Ok(None)`。这不是内存读取失败，而是“这个头部不是编辑器
理解的列表”。调用方通常把它当作空列表或直接跳过。

如果 24 字节本身都读不出，则返回 `Err(MoveError)`；这是真正的读取错误。

## 为什么返回 `Option` 而不是直接报错

很多列表在游戏里是可选的。例如：

- 俱乐部可能没有关联球队；
- 球队可能暂时没有球员列表；
- 某些对象在列表头位置放的是别的内容。

把“不是有效列表”和“内存读取失败”分开，调用方可以决定是当作空列表还是向上
报错，而不需要在每个调用点重复检查头部。

## `read` 与 `read_up_to`

```rust
const LONGEST_LIST: u64 = 2_000;

pub(crate) fn read(process, header) -> Result<Option<Self>, MoveError> {
    Self::read_up_to(process, header, LONGEST_LIST)
}
```

默认上限是 2000 个指针。球队名单、球队列表、关联球队都远小于这个数；超过它通常
说明头部读错了。

转会报价列表例外：它可能非常大，所以 `agreed_moves` 调用
`read_up_to(..., MOST_OFFERS)`，把上限提高到 200,000。这样不需要为了一个特殊
列表把全局上限放大，也能让普通列表继续用较小的防御范围。

## 为什么只读 `begin..end`

`elements` 只读取有效区间：

```rust
let bytes = process.read_bytes(self.begin, (self.end - self.begin) as usize)?;
```

`capacity` 只用于合法性检查，不参与读取。容量后面的空间可能还没有构造对象，
读进来只会得到垃圾指针。

长度为 0 时直接返回空 `Vec`，避免一次无意义的读取：

```rust
if self.end == self.begin {
    return Ok(Vec::new());
}
```

## 为什么不在 `elements` 里校验每个指针

`PointerList` 是通用结构，元素可能是：

- 球员对象；
- 球队对象；
- 报价对象；
- 其他列表的头部。

不同调用方需要不同的校验（是否指回俱乐部、是否有 UID、类名是否匹配）。把这些
规则塞进 `elements` 会让它无法复用，也会把“列表读取”和“对象识别”混在一起。
因此 `elements` 只负责按 8 字节切分并返回 `u64`，调用方再逐项检查。

## 使用位置

```text
squad.rs
  ├── 俱乐部的 teams 列表
  ├── 俱乐部的 linked_teams 列表
  └── 球队的 players 列表

transfer.rs
  └── 转会经理的 offers 列表
```

所有列表都走同一套头部检查和长度限制，避免每个读取点各写一遍。

## 相关文件

- [squad.md](squad.md)：球队、名单和关联球队
- [transfer.md](transfer.md)：报价列表
- [lib.md](lib.md)：入口与接口
