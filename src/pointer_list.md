# `pointer_list.rs`

读取游戏自己维护的指针数组。俱乐部和球队都用这种结构保存子对象。

## 布局

头部固定 24 字节，三个 `u64`：

```text
+0x00  begin     第一个元素的地址
+0x08  end       最后一个元素之后的地址
+0x10  capacity  已分配空间之后的地址
```

元素是 8 字节指针，数量是 `(end - begin) / 8`。`capacity` 只用来确认这块内存是合理的，
工具不会写入，也不使用未用空间。

## `PointerList`

```rust
struct PointerList {
    begin: u64,
    end: u64,
}
```

只保留读取需要的两头。`capacity` 在构造时检查完就丢掉，避免把“这块内存有多大”误当成
“现在有多少个元素”。

### `read` / `read_up_to`

```rust
pub(crate) fn read(process: &Process, header: u64) -> Result<Option<Self>, String>
```

- `Ok(Some(list))`：头部像一个有效列表；
- `Ok(None)`：头部能读，但内容不像列表；
- `Err(...)`：连 24 字节都读不出。

区分 `None` 和 `Err` 的原因是调用方处理方式不同：列表为空或不成立时可以当作“没有子
对象”，读取失败则说明地址或 layout 有问题。

`sanity` 检查：

```rust
is_user_pointer(begin)
    && begin <= end
    && end <= capacity
    && (end - begin).is_multiple_of(8)
    && (capacity - begin).is_multiple_of(8)
    && capacity - begin <= 8 * longest
```

- 起止地址必须是有序的用户态指针；
- 长度按 8 字节对齐；
- 总容量不超过调用方给的上限。

`LONGEST_LIST = 2000` 是防御上限。真实球队名单远小于这个数；没有上限时，一个坏指针
可能导致一次巨大的读取。

### `elements`

```rust
pub(crate) fn elements(&self, process: &Process) -> Result<Vec<u64>, String>
```

只读 `begin..end`，把每 8 字节解释成一个小端 `u64`。空列表直接返回空 `Vec`，不发起
读取。

## 必要性

上游 `fmlibre-core` 里也有同名实现，但它是 `pub(crate)`，外部 crate 调不到。公开的
`Session::club_teams` 需要先有 `PlayerIndex`，而 `PlayerIndex` 来自完整球员表；用它就会
回到“扫描总表再过滤”，正是这些工具要避免的。

所以这里保留一份很小的只读实现，只依赖 `Process` 和 `is_user_pointer`：

```text
读 24 字节头 → 校验 → 按 begin..end 读指针
```

它被两处使用：

- `squad.rs`：俱乐部的球队列表、球队的球员列表；
- 以后增加其他“游戏自己的指针列表”时同样适用。

如果上游公开一个只读的列表函数，这个文件可以整个删掉。当前版本没有这样的公开入口。
