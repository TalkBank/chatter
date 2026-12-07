//! Verified byte ranges and points for incremental text edits.

use vstd::prelude::*;

verus! {

/// A claim about how an old text became a new one, in bytes: the bytes
/// `start..old_end` of the old text were replaced by the bytes
/// `start..new_end` of the new one, and nothing else changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ByteEdit {
    pub start: usize,
    pub old_end: usize,
    pub new_end: usize,
}

/// A row and a column of a text, both counted in bytes: the row is the
/// number of line feeds before an offset, the column the bytes since the
/// last one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BytePoint {
    pub row: usize,
    pub column: usize,
}

/// A sound edit with the point of each of its three offsets, issued by
/// [`check_edit`] or [`derive_edit`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlacedEdit {
    range: ByteEdit,
    start: BytePoint,
    old_end: BytePoint,
    new_end: BytePoint,
}

impl PlacedEdit {
    pub closed spec fn range_spec(self) -> ByteEdit {
        self.range
    }

    /// The checked byte range.
    #[must_use]
    pub const fn range(self) -> (range: ByteEdit)
        ensures range == self.range_spec(),
    {
        self.range
    }

    pub closed spec fn start_spec(self) -> BytePoint {
        self.start
    }

    /// The start point in the old text.
    #[must_use]
    pub const fn start(self) -> (point: BytePoint)
        ensures point == self.start_spec(),
    {
        self.start
    }

    /// The end point in the old text.
    #[must_use]
    pub const fn old_end(self) -> BytePoint {
        self.old_end
    }

    /// The end point in the new text.
    #[must_use]
    pub const fn new_end(self) -> BytePoint {
        self.new_end
    }
}

/// Why a claimed edit was refused: the first of these that holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditError {
    /// The offsets are not ordered `start <= old_end` and `start <= new_end`.
    Unordered,
    /// The edit reaches past the end of the old text or of the new one.
    OutOfBounds,
    /// The old length, less the removed bytes, plus the inserted bytes, is
    /// not the new length.
    LengthMismatch,
    /// The bytes the edit says are unchanged (before its start, and after
    /// its end) differ between the two texts.
    Diverges,
}

/// The first `n` bytes of both texts are the same.
pub open spec fn same_prefix(old: Seq<u8>, new: Seq<u8>, n: int) -> bool {
    &&& 0 <= n <= old.len()
    &&& n <= new.len()
    &&& forall|i: int| 0 <= i < n ==> #[trigger] old[i] == new[i]
}

/// The last `k` bytes of both texts are the same.
pub open spec fn same_suffix(old: Seq<u8>, new: Seq<u8>, k: int) -> bool {
    &&& 0 <= k <= old.len()
    &&& k <= new.len()
    &&& forall|j: int| old.len() - k <= j < old.len() ==> #[trigger] old[j] == new[j - old.len() + new.len()]
}

/// **The specification of a sound edit**: its offsets are ordered and in
/// bounds, and every byte outside it is the same in both texts. Replacing
/// `old[start..old_end]` by `new[start..new_end]` then turns `old` into
/// `new` ([`lemma_edit_applies`]).
pub open spec fn edit_sound(old: Seq<u8>, new: Seq<u8>, edit: ByteEdit) -> bool {
    &&& edit.start <= edit.old_end <= old.len()
    &&& edit.start <= edit.new_end <= new.len()
    &&& old.len() - edit.old_end == new.len() - edit.new_end
    &&& same_prefix(old, new, edit.start as int)
    &&& same_suffix(old, new, old.len() - edit.old_end)
}

/// **A sound edit, applied to the old text, is the new text.**
pub proof fn lemma_edit_applies(old: Seq<u8>, new: Seq<u8>, edit: ByteEdit)
    requires
        edit_sound(old, new, edit),
    ensures
        new == old.subrange(0, edit.start as int) + new.subrange(edit.start as int, edit.new_end as int)
            + old.subrange(edit.old_end as int, old.len() as int),
{
    let applied = old.subrange(0, edit.start as int) + new.subrange(edit.start as int, edit.new_end as int)
        + old.subrange(edit.old_end as int, old.len() as int);
    assert(applied.len() == new.len());
    assert forall|j: int| 0 <= j < new.len() implies applied[j] == new[j] by {
        if j < edit.start {
            assert(old[j] == new[j]);
        } else if j >= edit.new_end {
            let at = j - new.len() + old.len();
            assert(old[at] == new[at - old.len() + new.len()]);
        }
    }
    assert(applied =~= new);
}

/// **The specification of the check**: why a claimed edit is refused, if it
/// is. `None` exactly when the edit is sound.
pub open spec fn edit_refusal(old: Seq<u8>, new: Seq<u8>, edit: ByteEdit) -> Option<EditError> {
    if edit.start > edit.old_end || edit.start > edit.new_end {
        Some(EditError::Unordered)
    } else if edit.old_end > old.len() || edit.new_end > new.len() {
        Some(EditError::OutOfBounds)
    } else if old.len() - edit.old_end != new.len() - edit.new_end {
        Some(EditError::LengthMismatch)
    } else if !(same_prefix(old, new, edit.start as int) && same_suffix(old, new, old.len() - edit.old_end)) {
        Some(EditError::Diverges)
    } else {
        None
    }
}

/// **The specification of a row**: the line feeds among the first `at`
/// bytes.
pub open spec fn rows(text: Seq<u8>, at: int) -> int
    decreases at,
{
    if at <= 0 {
        0
    } else {
        rows(text, at - 1) + if text[at - 1] == 10u8 { 1int } else { 0int }
    }
}

/// **The specification of a column**: the bytes since the last line feed
/// among the first `at` bytes.
pub open spec fn column(text: Seq<u8>, at: int) -> int
    decreases at,
{
    if at <= 0 {
        0
    } else if text[at - 1] == 10u8 {
        0
    } else {
        column(text, at - 1) + 1
    }
}

/// The point of offset `at` of a text.
pub open spec fn point_is(text: Seq<u8>, at: int, point: BytePoint) -> bool {
    point.row == rows(text, at) && point.column == column(text, at)
}

/// The points of a placed edit are those of its offsets: the start and the
/// old end in the old text, the new end in the new one.
pub closed spec fn placed(old: Seq<u8>, new: Seq<u8>, edit: PlacedEdit) -> bool {
    &&& point_is(old, edit.range.start as int, edit.start)
    &&& point_is(old, edit.range.old_end as int, edit.old_end)
    &&& point_is(new, edit.range.new_end as int, edit.new_end)
}

/// The point of offset `to`, continued from the point of an earlier offset
/// `from` of the same text.
const fn advance(text: &[u8], from: usize, to: usize, at: BytePoint) -> (reached: BytePoint)
    requires
        from <= to <= text.len(),
        point_is(text@, from as int, at),
        at.row <= from,
        at.column <= from,
    ensures
        point_is(text@, to as int, reached),
        reached.row <= to,
        reached.column <= to,
{
    let mut row = at.row;
    let mut col = at.column;
    let mut i = from;
    while i < to
        invariant
            from <= i <= to,
            to <= text.len(),
            row == rows(text@, i as int),
            col == column(text@, i as int),
            row <= i,
            col <= i,
        decreases to - i,
    {
        if text[i] == 10u8 {
            row += 1;
            col = 0;
        } else {
            col += 1;
        }
        i += 1;
    }
    BytePoint { row, column: col }
}

/// The three points of a sound edit, each computed from its text.
const fn place_edit(old: &[u8], new: &[u8], range: ByteEdit) -> (edit: PlacedEdit)
    requires
        edit_sound(old@, new@, range),
    ensures
        edit.range == range,
        placed(old@, new@, edit),
{
    let origin = BytePoint { row: 0, column: 0 };
    let start = advance(old, 0, range.start, origin);
    let old_end = advance(old, range.start, range.old_end, start);
    let new_end = advance(new, 0, range.new_end, origin);
    PlacedEdit { range, start, old_end, new_end }
}

/// Whether the first `n` bytes of both texts are the same.
const fn prefix_agrees(old: &[u8], new: &[u8], n: usize) -> (yes: bool)
    requires
        n <= old.len(),
        n <= new.len(),
    ensures
        yes == same_prefix(old@, new@, n as int),
{
    let mut i: usize = 0;
    while i < n
        invariant
            i <= n,
            n <= old.len(),
            n <= new.len(),
            same_prefix(old@, new@, i as int),
        decreases n - i,
    {
        if old[i] != new[i] {
            assert(old@[i as int] != new@[i as int]);
            return false;
        }
        i += 1;
    }
    true
}

/// Whether the last `k` bytes of both texts are the same.
const fn suffix_agrees(old: &[u8], new: &[u8], k: usize) -> (yes: bool)
    requires
        k <= old.len(),
        k <= new.len(),
    ensures
        yes == same_suffix(old@, new@, k as int),
{
    let mut i: usize = 0;
    while i < k
        invariant
            i <= k,
            k <= old.len(),
            k <= new.len(),
            same_suffix(old@, new@, i as int),
        decreases k - i,
    {
        if old[old.len() - 1 - i] != new[new.len() - 1 - i] {
            assert(old@[old.len() - 1 - i] != new@[(old.len() - 1 - i) - old.len() + new.len()]);
            return false;
        }
        i += 1;
    }
    true
}

/// The check accepts exactly sound ranges and returns their points.
pub open spec fn checked_edit(
    old: Seq<u8>,
    new: Seq<u8>,
    claim: ByteEdit,
    result: Result<PlacedEdit, EditError>,
) -> bool {
    &&& result is Ok <==> edit_sound(old, new, claim)
    &&& match result {
        Ok(edit) => edit.range_spec() == claim && placed(old, new, edit),
        Err(why) => edit_refusal(old, new, claim) == Some(why),
    }
}

/// **The check.** Whether a claimed edit turns `old` into `new`, with its
/// points if it does and the first reason it does not otherwise.
///
/// # Errors
///
/// The [`edit_refusal`] of an edit that is not sound.
pub const fn check_edit(old: &[u8], new: &[u8], claim: ByteEdit) -> (checked: Result<PlacedEdit, EditError>)
    ensures
        checked_edit(old@, new@, claim, checked),
{
    if claim.start > claim.old_end || claim.start > claim.new_end {
        return Err(EditError::Unordered);
    }
    if claim.old_end > old.len() || claim.new_end > new.len() {
        return Err(EditError::OutOfBounds);
    }
    if old.len() - claim.old_end != new.len() - claim.new_end {
        return Err(EditError::LengthMismatch);
    }
    if !(prefix_agrees(old, new, claim.start) && suffix_agrees(old, new, old.len() - claim.old_end)) {
        return Err(EditError::Diverges);
    }
    Ok(place_edit(old, new, claim))
}

/// A byte that continues a UTF-8 character rather than beginning one.
pub open spec fn continues(byte: u8) -> bool {
    byte & 0xC0 == 0x80
}

/// An offset where a character may begin: the end of the text, or a byte
/// that does not continue a character.
pub open spec fn boundary(text: Seq<u8>, at: int) -> bool {
    at == text.len() || (0 <= at < text.len() && !continues(text[at]))
}

const fn is_boundary(text: &[u8], at: usize) -> (yes: bool)
    requires
        at <= text.len(),
    ensures
        yes == boundary(text@, at as int),
{
    at == text.len() || text[at] & 0xC0 != 0x80
}

/// **The specification of the derived prefix**: no longer common prefix
/// ends on a character boundary of both texts.
pub open spec fn prefix_maximal(old: Seq<u8>, new: Seq<u8>, start: int) -> bool {
    forall|p: int| start < p && #[trigger] same_prefix(old, new, p) ==> !(boundary(old, p) && boundary(new, p))
}

/// **The specification of the derived suffix**: within what the prefix
/// left of the shorter text, no longer common suffix begins on a character
/// boundary of both texts.
pub open spec fn suffix_maximal(old: Seq<u8>, new: Seq<u8>, edit: ByteEdit) -> bool {
    forall|k: int|
        old.len() - edit.old_end < k && k + edit.start <= old.len() && k + edit.start <= new.len()
            && #[trigger] same_suffix(old, new, k) ==> !(boundary(old, old.len() - k) && boundary(
            new,
            new.len() - k,
        ))
}

/// A sound edit at the longest boundary-aligned prefix and suffix.
pub open spec fn canonical_edit(old: Seq<u8>, new: Seq<u8>, edit: PlacedEdit) -> bool {
    let range = edit.range_spec();
    &&& edit_sound(old, new, range)
    &&& placed(old, new, edit)
    &&& (range.start == 0 || (boundary(old, range.start as int) && boundary(new, range.start as int)))
    &&& boundary(old, range.old_end as int) && boundary(new, range.new_end as int)
    &&& prefix_maximal(old, new, range.start as int)
    &&& suffix_maximal(old, new, range)
}

/// **The derived edit.** The edit between two whole texts.
///
/// It is what lies between their longest common prefix and, in what that
/// leaves of the shorter text, their longest common suffix, each cut back
/// to an offset that is a character boundary in both texts (or to
/// nothing). The suffix is searched only past the prefix, so the two never
/// overlap.
#[must_use]
pub const fn derive_edit(old: &[u8], new: &[u8]) -> (edit: PlacedEdit)
    ensures
        canonical_edit(old@, new@, edit),
{
    let shorter = if old.len() < new.len() { old.len() } else { new.len() };
    let mut start: usize = 0;
    while start < shorter && old[start] == new[start]
        invariant
            start <= shorter,
            shorter <= old.len(),
            shorter <= new.len(),
            same_prefix(old@, new@, start as int),
        decreases shorter - start,
    {
        start += 1;
    }
    let ghost longest = start as int;
    assert forall|p: int| longest < p implies !#[trigger] same_prefix(old@, new@, p) by {
        if p <= old.len() && p <= new.len() {
            assert(old@[longest] != new@[longest]);
        }
    }
    while start > 0 && !(is_boundary(old, start) && is_boundary(new, start))
        invariant
            start <= longest,
            longest <= shorter,
            shorter <= old.len(),
            shorter <= new.len(),
            same_prefix(old@, new@, start as int),
            forall|p: int| start < p <= longest ==> !(#[trigger] boundary(old@, p) && boundary(new@, p)),
        decreases start,
    {
        start -= 1;
    }
    let mut kept: usize = 0;
    while kept < shorter - start && old[old.len() - 1 - kept] == new[new.len() - 1 - kept]
        invariant
            kept <= shorter - start,
            start <= shorter,
            shorter <= old.len(),
            shorter <= new.len(),
            same_suffix(old@, new@, kept as int),
        decreases shorter - start - kept,
    {
        kept += 1;
    }
    let ghost furthest = kept as int;
    assert forall|k: int| furthest < k && k <= shorter - start implies !#[trigger] same_suffix(old@, new@, k) by {
        let at = old.len() - 1 - furthest;
        assert(old@[at] != new@[at - old.len() + new.len()]);
    }
    while kept > 0 && !(is_boundary(old, old.len() - kept) && is_boundary(new, new.len() - kept))
        invariant
            kept <= furthest,
            furthest <= shorter - start,
            start <= shorter,
            shorter <= old.len(),
            shorter <= new.len(),
            same_suffix(old@, new@, kept as int),
            forall|k: int|
                kept < k <= furthest ==> !(#[trigger] boundary(old@, old.len() - k) && boundary(new@, new.len() - k)),
        decreases kept,
    {
        kept -= 1;
    }
    let range = ByteEdit { start, old_end: old.len() - kept, new_end: new.len() - kept };
    place_edit(old, new, range)
}

/// A range has only one set of points for the two texts.
proof fn lemma_placed_edit_unique(old: Seq<u8>, new: Seq<u8>, a: PlacedEdit, b: PlacedEdit)
    requires
        placed(old, new, a),
        placed(old, new, b),
        a.range == b.range,
    ensures
        a == b,
{
}

/// Checking a derived range returns the very same edit, including points.
pub proof fn lemma_check_of_derived_edit(
    old: Seq<u8>,
    new: Seq<u8>,
    derived: PlacedEdit,
    checked: Result<PlacedEdit, EditError>,
)
    requires
        canonical_edit(old, new, derived),
        checked_edit(old, new, derived.range_spec(), checked),
    ensures
        checked == Ok(derived),
{
    if let Ok(confirmed) = checked {
        lemma_placed_edit_unique(old, new, derived, confirmed);
    }
}

/// The prefix-first rule determines the complete derived edit uniquely.
pub proof fn lemma_canonical_edit_unique(old: Seq<u8>, new: Seq<u8>, a: PlacedEdit, b: PlacedEdit)
    requires
        canonical_edit(old, new, a),
        canonical_edit(old, new, b),
    ensures
        a == b,
{
    lemma_placed_edit_unique(old, new, a, b);
}

proof fn lemma_prefix_points_agree(old: Seq<u8>, new: Seq<u8>, at: int)
    requires
        same_prefix(old, new, at),
    ensures
        rows(old, at) == rows(new, at),
        column(old, at) == column(new, at),
    decreases at,
{
    if at > 0 {
        lemma_prefix_points_agree(old, new, at - 1);
    }
}

/// Tree-sitter uses one start point for both texts. Soundness says the
/// prefixes agree, so the point computed in the old text also fits the new.
pub proof fn lemma_edit_start_shared(old: Seq<u8>, new: Seq<u8>, edit: PlacedEdit)
    requires
        edit_sound(old, new, edit.range_spec()),
        placed(old, new, edit),
    ensures
        point_is(new, edit.range_spec().start as int, edit.start_spec()),
{
    lemma_prefix_points_agree(old, new, edit.range.start as int);
}

} // verus!

impl core::fmt::Display for EditError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.write_str(match self {
            Self::Unordered => "the edit's byte offsets are out of order",
            Self::OutOfBounds => "the edit reaches past the end of a text",
            Self::LengthMismatch => "the edit does not turn the old length into the new one",
            Self::Diverges => "the bytes outside the edit differ between the two texts",
        })
    }
}

impl core::error::Error for EditError {}
