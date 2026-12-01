//! The model's one line-break convention.
//!
//! A CHAT file may end its lines with LF, CRLF or CR, and both parsers read
//! all three. Which one a file uses is transport, like its byte encoding, and
//! says nothing about the transcript: the same transcript must build the same
//! model whatever its line endings. So the model has exactly one convention,
//! LF, and every writer emits it.
//!
//! Most model values never hold a line break: a continuation between words is
//! a separator, and a continuation inside bullet-aware free text is an
//! explicit `BulletContentSegment::Continuation`. The values that keep a
//! continuation inside their text are the free-text header payloads
//! (`@Location`, `@Situation`, `@Activities`, ...) and the plain-text and
//! user-defined dependent tiers (`%alt`, `%coh`, ..., `%x...`). Each of them
//! is admitted through [`canonical_line_breaks`], so none of them can hold a
//! CR, and their text (the continuation's tab and anything after it
//! included) is otherwise kept exactly as written.

use std::borrow::Cow;

/// `text` with every line break in the model's convention: each CRLF pair
/// and each lone CR becomes one LF; every other character, the tab that
/// opens a continuation line included, is kept. Borrows when `text` holds
/// no CR, which is every LF file and every single-line value.
///
/// ```
/// use talkbank_model::model::canonical_line_breaks;
///
/// assert_eq!(canonical_line_breaks("one\r\n\ttwo"), "one\n\ttwo");
/// assert_eq!(canonical_line_breaks("one\r\ttwo\r\r\tthree"), "one\n\ttwo\n\n\tthree");
/// assert_eq!(canonical_line_breaks("one\n\ttwo"), "one\n\ttwo");
/// ```
#[must_use]
pub fn canonical_line_breaks(text: &str) -> Cow<'_, str> {
    if !text.contains('\r') {
        return Cow::Borrowed(text);
    }
    let mut canonical = String::with_capacity(text.len());
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            '\r' => {
                // A CRLF pair is one break, not two.
                characters.next_if_eq(&'\n');
                canonical.push('\n');
            }
            other => canonical.push(other),
        }
    }
    Cow::Owned(canonical)
}
