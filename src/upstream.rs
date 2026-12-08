//! 上游 `fmlibre-core` 的副本，只保留本仓库用到的 `PointerList`，并把 `pub(crate)` 改成了 `pub`。
//!
//! 来源：<https://github.com/tozmoz/FMLibreEditor>，commit
//! `35a2c4c469e745fb2683032b7433fffc8e3e1d83`。
//! 许可：GPL-3.0-or-later，与本仓库一致。
//!
//! 这里只放上游代码，不放本仓库自己的逻辑。复制是因为上游把它们标成了
//! `pub(crate)`，下游调不到。只保留实际调用的方法和字段，未用到的部分直接从副本里删掉；
//! 具体的取舍见 `upstream.md`。

use fmlibre_core::MoveError;
use fmlibre_mem::{Process, is_user_pointer};

/// The longest list the editor reads; no squad comes near it.
const LONGEST_LIST: u64 = 2_000;

/// A list of pointers the game keeps as `(begin, end, capacity)` at `header`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PointerList {
    begin: u64,
    end: u64,
}

impl PointerList {
    /// The list whose header is at `header`, or `None` when the header does not hold one.
    pub fn read(process: &Process, header: u64) -> Result<Option<Self>, MoveError> {
        Self::read_up_to(process, header, LONGEST_LIST)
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
        Ok(sane.then_some(Self { begin, end }))
    }

    pub fn len(&self) -> u64 {
        (self.end - self.begin) / 8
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
