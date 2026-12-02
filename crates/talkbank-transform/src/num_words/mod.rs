//! Number-to-word normalization for CHAT content.
//!
//! Spells out digit tokens as language-appropriate number words so generated
//! CHAT satisfies E220 (numeric digits are not allowed in words for languages
//! that do not permit them). This is a general CHAT-generation utility: any
//! tool that emits digit-bearing content into CHAT (ASR pipelines, the
//! format converters, external generators) needs it.
//!
//! A reading is a [`SpokenNumber`]: a nonempty sequence of admitted CHAT
//! words (`WordText`), built word by word, so a caller building word nodes
//! never splits text. [`expand_number`] reads a written token;
//! [`spell_number`] reads a [`Numeral`] its caller already holds. Both refuse
//! with [`NoSpokenReading`] where Chatter has no decided reading, and the
//! caller keeps its token.
//!
//! Coverage: 13 languages via lookup tables (`num2text`), CJK via
//! `num2chinese`, English ordinals/decades/years via `ordinal_year_eng`, and
//! bounded Dutch suffix ordinals via `ordinal_nld`.
//!
//! The batchalign-specific batch-detection hook (`detect_expansion`, which
//! routes tokens to a Python `num2words` IPC path) is deliberately NOT part of
//! this general utility; it stays in the ASR post-processor.

mod english_cardinal;
mod num2chinese;
mod num2text;
mod ordinal_nld;
mod ordinal_year_eng;
mod spanish_cardinal;
mod spoken;

pub use num2text::{Numeral, expand_number, spell_number};
pub use spoken::{NoSpokenReading, SpokenNumber};

/// The old text contract, for this crate's tests: the reading's words with
/// one space between them, or the token unchanged when there is no reading.
/// The pinned spellings are compared through it word for word.
#[cfg(test)]
pub(crate) fn expanded(token: &str, lang: &str) -> String {
    expand_number(token, lang).map_or_else(|_| token.to_owned(), |spoken| spoken.to_string())
}
