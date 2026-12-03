//! A list of pointers the game keeps as `(begin, end, capacity)`.
//!
//! A copy of the private list `fmlibre-core` uses, so the growth tools can walk a list without the core exposing it.

use fmlibre_mem::{Process, is_user_pointer};

/// The longest list of pointers the growth tools accept; the game's own lists are far shorter.
pub(crate) const LONGEST_LIST: u64 = 2_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PointerList {
    begin: u64,
    end: u64,
    capacity: u64,
}

impl PointerList {
    /// The list whose header is at `header`, or `None` when the header does not hold one.
    pub(crate) fn read(process: &Process, header: u64) -> Result<Option<Self>, String> {
        Self::read_up_to(process, header, LONGEST_LIST)
    }

    /// [`PointerList::read`] for a list whose block may hold up to `longest` pointers.
    pub(crate) fn read_up_to(process: &Process, header: u64, longest: u64) -> Result<Option<Self>, String> {
        let bytes = process.read_bytes(header, 24).map_err(|error| error.to_string())?;
        let word = |i: usize| u64::from_le_bytes(bytes[i * 8..i * 8 + 8].try_into().expect("8 bytes"));
        let (begin, end, capacity) = (word(0), word(1), word(2));
        let sane = is_user_pointer(begin)
            && begin <= end
            && end <= capacity
            && (end - begin).is_multiple_of(8)
            && (capacity - begin).is_multiple_of(8)
            && capacity - begin <= 8 * longest;
        Ok(sane.then_some(Self { begin, end, capacity }))
    }

    pub(crate) fn len(&self) -> u64 {
        (self.end - self.begin) / 8
    }

    pub(crate) fn elements(&self, process: &Process) -> Result<Vec<u64>, String> {
        if self.end == self.begin {
            return Ok(Vec::new());
        }
        let bytes =
            process.read_bytes(self.begin, (self.end - self.begin) as usize).map_err(|error| error.to_string())?;
        Ok(bytes.as_chunks::<8>().0.iter().map(|word| u64::from_le_bytes(*word)).collect())
    }
}
