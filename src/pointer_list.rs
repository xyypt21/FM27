//! 游戏自己维护的指针列表：头部是 `(begin, end, capacity)` 三个地址。
//!
//! 上游有同名 `pub(crate)` 实现；本文件的差异与去留见 `upstream.md`。

use fmlibre_mem::{Process, is_user_pointer};

/// 读取的最长列表；没有哪支球队的名单接近这个数。
const LONGEST_LIST: u64 = 2_000;

/// 一块游戏自己的指针数组：起点和终点，都是地址。
#[derive(Debug, Clone, Copy)]
pub(crate) struct PointerList {
    begin: u64,
    end: u64,
}

impl PointerList {
    /// 头部在 `header` 的列表；头部不是能理解的列表时返回 `None`。
    pub(crate) fn read(process: &Process, header: u64) -> Result<Option<Self>, String> {
        Self::read_up_to(process, header, LONGEST_LIST)
    }

    /// [`PointerList::read`]，但最多允许 `longest` 个条目。
    pub(crate) fn read_up_to(
        process: &Process,
        header: u64,
        longest: u64,
    ) -> Result<Option<Self>, String> {
        let bytes = process
            .read_bytes(header, 24)
            .map_err(|error| format!("could not read the list at {header:#x}: {error}"))?;
        let word =
            |i: usize| u64::from_le_bytes(bytes[i * 8..i * 8 + 8].try_into().expect("8 bytes"));
        let (begin, end, capacity) = (word(0), word(1), word(2));
        let sane = is_user_pointer(begin)
            && begin <= end
            && end <= capacity
            && (end - begin).is_multiple_of(8)
            && (capacity - begin).is_multiple_of(8)
            && capacity - begin <= 8 * longest;
        Ok(sane.then_some(Self { begin, end }))
    }

    /// 列表里的条目数。
    pub(crate) fn len(&self) -> u64 {
        (self.end - self.begin) / 8
    }

    /// 读出现在列表里的所有指针。
    pub(crate) fn elements(&self, process: &Process) -> Result<Vec<u64>, String> {
        if self.end == self.begin {
            return Ok(Vec::new());
        }
        let bytes = process
            .read_bytes(self.begin, (self.end - self.begin) as usize)
            .map_err(|error| format!("could not read the list at {:#x}: {error}", self.begin))?;
        Ok(bytes
            .as_chunks::<8>()
            .0
            .iter()
            .map(|word| u64::from_le_bytes(*word))
            .collect())
    }
}
