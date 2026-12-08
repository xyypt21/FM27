//! 上游 `fmlibre-core` 的逐字副本，只把 `pub(crate)` 改成了 `pub`。
//!
//! 来源：<https://github.com/tozmoz/FMLibreEditor>，commit
//! `35a2c4c469e745fb2683032b7433fffc8e3e1d83`。
//! 许可：GPL-3.0-or-later，与本仓库一致。
//!
//! 这里只放上游代码，不放本仓库自己的逻辑。复制是因为上游把它们标成了
//! `pub(crate)`，下游调不到；逐字保留可以让升级时的差异只来自上游本身。函数体、字段和
//! 文档注释都保持原样，具体的例外（未复制的 `room`、`allow(dead_code)`）见 `upstream.md`。

#![allow(dead_code)]

use fmlibre_core::{MoveError, PlayerLayout, is_name_like, read_fm_string, read_name_entry};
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

/// Finds where `object` keeps its person block: the candidate shift under which most
/// of the player's name decodes, preferring the smaller shift on a tie.
pub fn person_shift(process: &Process, p: &PlayerLayout, object: u64) -> u64 {
    let mut best = (0, 0);
    for &shift in &p.person_block_shifts {
        let score = name_score(process, p, object, shift);
        if score > best.0 {
            best = (score, shift);
        }
    }
    best.1
}

/// How many of a player's name parts (full name, first, last) decode under `shift`;
/// zero when the UID is unset.
pub fn name_score(process: &Process, p: &PlayerLayout, object: u64, shift: u64) -> u32 {
    if !process
        .read_u32(object + p.at(p.uid, shift))
        .is_ok_and(|uid| uid != 0)
    {
        return 0;
    }
    let pointer_at = |offset: u64| process.read_u64(object + p.at(offset, shift)).unwrap_or(0);
    let named = |text: Option<String>| u32::from(text.is_some_and(|t| is_name_like(&t)));
    named(read_fm_string(process, pointer_at(p.full_name)))
        + named(read_name_entry(process, pointer_at(p.first_name)))
        + named(read_name_entry(process, pointer_at(p.last_name)))
}
