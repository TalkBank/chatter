//! Pure coordinate transitions for a prefix of admitted edits.

use std::ops::Range;

#[derive(Debug)]
pub(super) struct OffsetOverflow {
    pub(super) base: usize,
    pub(super) added: usize,
}

fn checked_offset(base: usize, added: usize) -> Result<usize, OffsetOverflow> {
    match base.checked_add(added) {
        Some(offset) => Ok(offset),
        None => Err(OffsetOverflow { base, added }),
    }
}

/// Computed coordinates for the exact prefix already walked by the mapper.
pub(super) struct MappedPrefix {
    source_end: usize,
    removed: usize,
    inserted: usize,
}

impl MappedPrefix {
    pub(super) fn empty() -> Self {
        Self {
            source_end: 0,
            removed: 0,
            inserted: 0,
        }
    }

    pub(super) fn source_end(&self) -> usize {
        self.source_end
    }

    /// Consume this prefix after the mapper checks the next edit's ordering.
    pub(super) fn extend(
        self,
        start: usize,
        end: usize,
        replacement_len: usize,
    ) -> Result<(Self, Range<usize>), OffsetOverflow> {
        let output_start = checked_offset(start - self.removed, self.inserted)?;
        let output_end = checked_offset(output_start, replacement_len)?;
        // output_end already bounds the sum of inserted bytes.
        let next = Self {
            source_end: end,
            removed: self.removed + (end - start),
            inserted: self.inserted + replacement_len,
        };
        Ok((next, output_start..output_end))
    }

    /// Append the final untouched gap through the already-admitted source end.
    pub(super) fn finish(self, source_len: usize) -> Result<usize, OffsetOverflow> {
        checked_offset(source_len - self.removed, self.inserted)
    }
}
