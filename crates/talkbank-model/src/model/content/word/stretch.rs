//! The one proof that a word stands for a stretch of untranscribed speech
//! that `%wor` gives a slot of its own.
//!
//! A written `xxx`, `yyy` or `www` is not alignable speech: on the main
//! tier it marks a stretch that was not transcribed, and on `%wor` it is the
//! optional slot of that stretch. Both tiers must agree on which words those
//! are, so the question is answered once, by
//! [`UntranscribedStretch::admit`], and the answer travels as this type.
//! The main-tier `%wor` membership policy and the `%wor` item admission both
//! consume it; neither tests a word itself.
//!
//! The proof carries which untranscribed marker the word is, as the closed
//! [`UntranscribedStatus`]: unintelligible (`xxx`), awaiting phonetic
//! coding (`yyy`) or deliberately untranscribed (`www`). Which kinds have a
//! slot is decided in one place, the match in `admit`, and nowhere else.

use std::ops::Deref;

use schemars::JsonSchema;
use serde::Serialize;

use super::authored_role::AuthoredWordRole;
use super::untranscribed::UntranscribedStatus;
use super::word_type::Word;
use crate::model::semantic_diff::{
    SemanticDiff, SemanticDiffContext, SemanticDiffReport, SemanticPath,
};
use crate::model::{Bullet, SemanticEq};
use crate::{SpanShift, model::WriteChat};

/// A word whose authored body is exactly an untranscribed marker: the
/// canonical `xxx`, `yyy` or `www` ([`Self::kind`] says which).
///
/// `W` is how the word is held: `&Word` for a main-tier word that stays in
/// its tier, `Box<Word>` for a `%wor` item that owns what was written. The
/// word is kept whole, so a form marker, language marker, part-of-speech tag
/// or bullet written on the `xxx` survives every round trip. Those written
/// parts do not change what the word is: `xxx@s:spa` and `yyy$n` are
/// stretches as `xxx` and `yyy` are. Compounds, phonetic spellings and
/// prefixed material are not.
///
/// The only constructor is [`Self::admit`], and the held word cannot be
/// changed through this type, so a value of it is always a stretch:
///
/// ```compile_fail,E0451
/// use talkbank_model::model::{UntranscribedStatus, UntranscribedStretch, Word};
/// fn forge(word: &Word) -> UntranscribedStretch<&Word> {
///     UntranscribedStretch { word, kind: UntranscribedStatus::Phonetic }
/// }
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UntranscribedStretch<W> {
    word: W,
    /// Which marker the word is, read from the word by [`Self::admit`].
    kind: UntranscribedStatus,
}

impl<W: Deref<Target = Word>> UntranscribedStretch<W> {
    /// Decide whether a word stands for a stretch with a `%wor` slot.
    ///
    /// The ONE test, for the main tier and for `%wor`. A word that is not a
    /// stretch is handed back unchanged.
    ///
    /// # Errors
    ///
    /// Returns the word itself when it is not a canonical `xxx`, `yyy` or
    /// `www`.
    pub fn admit(word: W) -> Result<Self, W> {
        let kind = match word.authored_role() {
            AuthoredWordRole::Untranscribed(kind) => *kind,
            AuthoredWordRole::Lexical(_)
            | AuthoredWordRole::Omission(_)
            | AuthoredWordRole::Vocalization(_)
            | AuthoredWordRole::Recovery(_) => return Err(word),
        };
        // The one statement of which untranscribed markers have a stretch
        // slot: all three. A kind added to the vocabulary must be decided
        // here before this compiles.
        match kind {
            UntranscribedStatus::Unintelligible
            | UntranscribedStatus::Phonetic
            | UntranscribedStatus::Untranscribed => Ok(Self { word, kind }),
        }
    }

    /// Which untranscribed marker the word is.
    #[must_use]
    pub const fn kind(&self) -> UntranscribedStatus {
        self.kind
    }

    /// The word as written, with any marker, tag and bullet it carries.
    #[must_use]
    pub fn word(&self) -> &Word {
        &self.word
    }

    /// The time recorded on the stretch, if any.
    #[must_use]
    pub fn bullet(&self) -> Option<&Bullet> {
        self.word.inline_bullet.as_ref()
    }

    /// Give up the proof and return the word as it was held.
    #[must_use]
    pub fn into_inner(self) -> W {
        self.word
    }
}

impl<'word> UntranscribedStretch<&'word Word> {
    /// The borrowed word, for the lifetime of the tier that holds it.
    #[must_use]
    pub const fn borrowed(self) -> &'word Word {
        self.word
    }
}

impl Serialize for UntranscribedStretch<Box<Word>> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.word.serialize(serializer)
    }
}

impl JsonSchema for UntranscribedStretch<Box<Word>> {
    fn inline_schema() -> bool {
        Word::inline_schema()
    }

    fn schema_name() -> std::borrow::Cow<'static, str> {
        Word::schema_name()
    }

    fn schema_id() -> std::borrow::Cow<'static, str> {
        Word::schema_id()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        Word::json_schema(generator)
    }
}

impl SemanticEq for UntranscribedStretch<Box<Word>> {
    fn semantic_eq(&self, other: &Self) -> bool {
        self.word.semantic_eq(&other.word)
    }
}

impl SemanticDiff for UntranscribedStretch<Box<Word>> {
    fn semantic_diff_into(
        &self,
        other: &Self,
        path: &mut SemanticPath,
        report: &mut SemanticDiffReport,
        ctx: &mut SemanticDiffContext,
    ) {
        self.word.semantic_diff_into(&other.word, path, report, ctx);
    }
}

/// Moving spans changes where the word is reported, never what it is.
impl SpanShift for UntranscribedStretch<Box<Word>> {
    fn try_map_spans<E>(
        self,
        map: &mut impl FnMut(crate::Span) -> Result<crate::Span, E>,
    ) -> Result<Self, E> {
        let Self { word, kind } = self;
        Ok(Self {
            word: word.try_map_spans(map)?,
            kind,
        })
    }
}

impl WriteChat for UntranscribedStretch<Box<Word>> {
    fn write_chat<Sink: crate::model::ChatWriter>(&self, w: &mut Sink) -> Result<(), Sink::Error> {
        self.word.write_chat(w)
    }
}
