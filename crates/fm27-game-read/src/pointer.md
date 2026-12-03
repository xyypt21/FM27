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

## 例子

在 crate 内部读取球队的球员列表：

```rust
let Some(list) = PointerList::read(&session.process, team + session.layout.team.players)? else {
    return Ok(Vec::new());
};

println!("{} players", list.len());
for object in list.elements(&session.process)? {
    println!("player object at {object:#x}");
}
```

指定更小的上限，用于报价列表这类可能很大的容器：

```rust
const MOST_OFFERS: u64 = 200_000;

let Some(offers) = PointerList::read_up_to(&session.process, manager + t.offers, MOST_OFFERS)? else {
    return Ok(Vec::new());
};
```

头部不合法时返回 `None`，调用方应当把它当作“没有列表”，而不是错误地址继续读取。

## 相关文件

- `club.md`：俱乐部与球队列表
- `squad.md`：球员列表
- `transfer.md`：报价列表
