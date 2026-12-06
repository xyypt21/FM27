# 通用指针列表（`pointer_list.rs`）

文件：`rust/crates/fm27-game-read/src/pointer_list.rs`

## 为什么需要这个文件

游戏里的动态数组都长成同一个头：三个 8 字节地址。

```text
begin     end     capacity
```

- `begin`：第一个元素；
- `end`：最后一个有效元素之后；
- `capacity`：已分配空间的末尾。

球队列表、关联球队、球队名单、转会报价列表都走这个结构。如果每个读取点各写一遍
头部解析和合法性检查，防御规则会分散，改一处漏一处。`PointerList` 把它们收成一份：

```rust
pub(crate) struct PointerList { begin: u64, end: u64 }

PointerList::read(process, header)                  // 默认上限
PointerList::read_up_to(process, header, longest)   // 指定上限
list.len()
list.elements(process)
```

它只读，不写；也不判断元素是什么对象。

## 为什么本仓库重新实现一份

上游 `fmlibre-core` 里有同样的结构，但它是 `pub(crate)`，外部 crate 用不到。为了
用它，过去需要在 fork 里改可见性；现在本项目直接依赖上游 `main`，不再维护 fork。

把这段几十行的读取逻辑放在本地，比为一个局部需求去动上游更划算：

- 不用维护 fork；
- 不用要求上游为下游工具开放内部类型；
- 这段逻辑和 FM27 的 layout 无关，稳定、容易独立测试。

本地实现只读列表头，不复制上游布局表，也不修改游戏内存。

## 合法性检查：为什么是这几条

```rust
let sane = is_user_pointer(begin)
    && begin <= end
    && end <= capacity
    && (end - begin).is_multiple_of(8)
    && (capacity - begin).is_multiple_of(8)
    && capacity - begin <= 8 * longest;
```

| 检查 | 必要性 |
| --- | --- |
| `is_user_pointer(begin)` | 起点必须像用户态地址，排除空指针和内核地址 |
| `begin <= end` | 有效区间不能倒置 |
| `end <= capacity` | 有效元素不能越过已分配空间 |
| `(end - begin)` 是 8 的倍数 | 元素是指针，按 8 字节切分 |
| `(capacity - begin)` 是 8 的倍数 | 容量也按指针对齐 |
| `capacity - begin <= 8 * longest` | 防止错误头部让一次读取失控 |

任何一条不满足都返回 `Ok(None)`：这不是读取失败，而是“这个头不是编辑器理解的
列表”。真正读不出 24 字节时才返回 `Err(MoveError)`。把这两种情况分开，调用方才
能决定是当作空列表还是向上报错。

## 为什么返回 `Option` 而不是直接报错

很多列表在游戏里是可选的：俱乐部可能没有关联球队，球队可能暂时没有名单，某些对象
在列表头位置放的也可能是别的内容。如果这里直接报错，每个调用点都要自己区分
“没有列表”和“读取失败”。返回 `Option` 让这个区分只做一次。

## 为什么有默认上限和可调上限

```rust
const LONGEST_LIST: u64 = 2_000;
```

球队名单、球队列表、关联球队都远小于 2000，超过通常说明头读错了。转会报价列表
是例外，可能非常大，所以 `transfer.rs` 调 `read_up_to(..., MOST_OFFERS)` 单独放大
到 200,000。这样普通列表继续受较小的防御范围保护，不需要为了一个特殊列表把全局
上限抬高。

## 为什么只读 `begin..end`

```rust
let bytes = process.read_bytes(self.begin, (self.end - self.begin) as usize)?;
```

`capacity` 只参与合法性检查。容量之后可能还没构造对象，读进来只会得到垃圾指针。
长度为 0 时直接返回空 `Vec`，避免一次无意义的读取。

## 为什么不在 `elements` 里校验元素

`PointerList` 是通用结构，元素可能是球员、球队、报价，甚至另一个列表头。不同
调用方需要不同校验（是否指回俱乐部、UID 是否非 0、类名是否匹配）。把这些规则塞进
`elements` 会让它无法复用，也会把“读列表”和“识别对象”混在一起。

因此 `elements` 只负责按 8 字节切分，返回 `u64`，逐项校验由调用方完成。

## 使用位置

```text
squad.rs
  ├── 俱乐部的 teams 列表
  ├── 俱乐部的 linked_teams 列表
  └── 球队的 players 列表

transfer.rs
  └── 转会经理的 offers 列表
```

所有列表共用同一套头部检查和长度限制，新增读取点时不必再复制这些防御逻辑。

## 相关文件

- [squad.md](squad.md)：球队、名单和关联球队
- [transfer.md](transfer.md)：报价列表
- [lib.md](lib.md)：入口与接口
