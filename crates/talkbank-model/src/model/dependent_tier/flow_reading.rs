//! A `%flo` tier's text read as the utterance it rewrites.
//!
//! The Flow Tier (CHAT manual) is the utterance written again free of
//! transcription conventions, so it carries the utterance's terminator at its
//! end and may carry the utterance's media bullet after that, as the main
//! tier does. `%flo` is a free-text tier ([`crate::model::TextTier`]); this is
//! the one reading of that text the validator (E305, E779) and the redactor
//! share.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Flow_Tier>

use crate::model::{PauseDuration, Terminator};

/// A `%flo` tier's text as words, then its final terminator if it has one,
/// then at most one media bullet (the utterance's timing). The terminator is
/// read by [`Terminator::ending`].
#[derive(Debug)]
pub struct FlowReading<'text> {
    /// The text before the final terminator; all of it when there is none.
    words: &'text str,
    /// The final terminator, unlocated.
    terminator: Option<Terminator>,
    /// The final media bullet as written, delimiters included.
    timing: Option<&'text str>,
}

/// The media bullet delimiter.
const NAK: char = '\u{15}';

impl<'text> FlowReading<'text> {
    /// The reading of a tier's text, `None` when it holds nothing but
    /// whitespace or a bullet.
    #[must_use]
    pub fn of(text: &'text str) -> Option<Self> {
        let text = text.trim_end();
        let (text, timing) = match Self::final_bullet(text) {
            Some((before, bullet)) => (before.trim_end(), Some(bullet)),
            None => (text, None),
        };
        if text.is_empty() {
            return None;
        }
        let (words, terminator) = match Terminator::ending(text) {
            Some((words, terminator)) => (words, Some(terminator)),
            None => (text, None),
        };
        Some(Self {
            words,
            terminator,
            timing,
        })
    }

    /// The final terminator, `None` when the tier ends in none.
    #[must_use]
    pub const fn terminator(&self) -> Option<&Terminator> {
        self.terminator.as_ref()
    }

    /// The final media bullet as written, delimiters included.
    #[must_use]
    pub const fn timing(&self) -> Option<&'text str> {
        self.timing
    }

    /// The first word before the final terminator that holds a terminator
    /// character. A pause, alone or with a separator comma written against
    /// it (`(.),`), is not one.
    #[must_use]
    pub fn misplaced_terminator(&self) -> Option<&'text str> {
        self.words.split_whitespace().find(|token| {
            Terminator::contains_bare_marker(token)
                && PauseDuration::of_token(token.trim_end_matches(',')).is_none()
        })
    }

    /// The text before a final media bullet and the bullet, when `text` ends
    /// in one spelled as the grammar's `bullet` rule spells it (NAK, digits,
    /// `_`, digits, NAK).
    fn final_bullet(text: &'text str) -> Option<(&'text str, &'text str)> {
        let inner = text.strip_suffix(NAK)?;
        let (before, timing) = inner.rsplit_once(NAK)?;
        let digits =
            |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
        let (start, end) = timing.split_once('_')?;
        (digits(start) && digits(end)).then(|| (before, &text[before.len()..]))
    }
}
