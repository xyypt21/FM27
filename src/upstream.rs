//! 上游 `fmlibre-core` 的逐字副本，只把 `pub(crate)` 改成了 `pub`。
//!
//! 来源：<https://github.com/tozmoz/FMLibreEditor>，commit
//! `35a2c4c469e745fb2683032b7433fffc8e3e1d83`。
//! 许可：GPL-3.0-or-later，与本仓库一致。
//!
//! 这里只放上游代码，不放本仓库自己的逻辑。复制是因为上游把它们标成了
//! `pub(crate)`，下游调不到；逐字保留可以让升级时的差异只来自上游本身。函数体、字段和
//! 文档注释都保持原样。与上游相比只省略了本仓库不再使用的 `person_shift` / `name_score`，
//! 其余例外（未复制的 `room`、`allow(dead_code)`）见 `upstream.md`。

#![allow(dead_code)]

use fmlibre_core::MoveError;
use fmlibre_mem::{Process, is_user_pointer};

/// The longest list the editor reads; no squad comes near it.
const LONGEST_LIST: u64 = 2_000;

/// A list of pointers the game keeps as `(begin, end, capacity)` at `header`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PointerList {
    header: u64,
    begin: u64,
    end: u64,
    capacity: u64,
}

impl PointerList {
    /// The list whose header is at `header`, or `None` when the header does not hold one.
    pub fn read(process: &Process, header: u64) -> Result<Option<Self>, MoveError> {
        Self::read_up_to(process, header, LONGEST_LIST)
    }

    /// [`PointerList::read`], where a header of three zeros is a list with nothing in it and no buffer yet.
    pub fn read_or_empty(process: &Process, header: u64) -> Result<Option<Self>, MoveError> {
        if process.read_bytes(header, 24)?.iter().all(|&b| b == 0) {
            return Ok(Some(Self {
                header,
                begin: 0,
                end: 0,
                capacity: 0,
            }));
        }
        Self::read(process, header)
    }

    /// [`PointerList::read`] for a list whose block may hold up to `longest` pointers.
    pub fn read_up_to(
        process: &Process,
        header: u64,
        longest: u64,
    ) -> Result<Option<Self>, MoveError> {
        let bytes = process.read_bytes(header, 24)?;
        let word =
            |i: usize| u64::from_le_bytes(bytes[i * 8..i * 8 + 8].try_into().expect("8 bytes"));
        let (begin, end, capacity) = (word(0), word(1), word(2));
        let sane = is_user_pointer(begin)
            && begin <= end
            && end <= capacity
            && (end - begin).is_multiple_of(8)
            && (capacity - begin).is_multiple_of(8)
            && capacity - begin <= 8 * longest;
        Ok(sane.then_some(Self {
            header,
            begin,
            end,
            capacity,
        }))
    }

    pub fn len(&self) -> u64 {
        (self.end - self.begin) / 8
    }

    /// Where its first pointer is.
    pub fn begin_address(&self) -> u64 {
        self.begin
    }

    /// Where it keeps its begin, end and capacity, and what they are.
    pub fn header(&self) -> u64 {
        self.header
    }

    pub fn words(&self) -> [u64; 3] {
        [self.begin, self.end, self.capacity]
    }

    pub fn elements(&self, process: &Process) -> Result<Vec<u64>, MoveError> {
        if self.end == self.begin {
            return Ok(Vec::new());
        }
        let bytes = process.read_bytes(self.begin, (self.end - self.begin) as usize)?;
        Ok(bytes
            .as_chunks::<8>()
            .0
            .iter()
            .map(|word| u64::from_le_bytes(*word))
            .collect())
    }
}
