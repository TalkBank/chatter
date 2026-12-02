//! A lowered word is not necessarily a model word: recovery can retain a
//! prefix or suffix without producing any body pieces.

use crate::error::ErrorSink;
use talkbank_model::content::word::{PrefixCategory, WordPosTag, WordSuffix, WrittenWordBody};
use talkbank_model::model::annotation::replacement_omission_diagnostic;
use talkbank_model::model::{Bullet, Word, WordCategory};
use talkbank_model::{ParseOutcome, Span};

/// A standalone source word has not yet been paired with a timing bullet.
pub(in crate::parser) struct UntimedWord(Word);

impl UntimedWord {
    pub(in crate::parser) fn word(&self) -> &Word {
        &self.0
    }

    pub(in crate::parser) fn into_word(self) -> Word {
        self.0
    }

    pub(in crate::parser) fn with_bullet(self, bullet: Bullet) -> Word {
        self.0.with_inline_bullet(bullet)
    }
}

/// Only this module's producer can distinguish complete and incomplete syntax.
pub(in crate::parser) struct LoweredWord(Result<UntimedWord, WordRefusal>);

enum WordRefusal {
    Incomplete {
        span: Span,
        category: Option<PrefixCategory>,
    },
    DiagnosedRejection,
}

impl LoweredWord {
    pub(super) fn complete(
        span: Span,
        body: WrittenWordBody,
        category: Option<PrefixCategory>,
        suffix: Option<WordSuffix>,
        part_of_speech: Option<WordPosTag>,
    ) -> Self {
        let mut word = Word::from_written_body(span, body, category, suffix);
        word.part_of_speech = part_of_speech;
        Self(Ok(UntimedWord(word)))
    }

    pub(super) fn incomplete(span: Span, category: Option<PrefixCategory>) -> Self {
        Self(Err(WordRefusal::Incomplete { span, category }))
    }

    pub(super) fn rejected() -> Self {
        Self(Err(WordRefusal::DiagnosedRejection))
    }

    /// Incomplete syntax cannot cross the model construction boundary.
    pub(in crate::parser) fn into_word(self) -> ParseOutcome<Word> {
        match self.into_untimed() {
            ParseOutcome::Parsed(word) => ParseOutcome::Parsed(word.into_word()),
            ParseOutcome::Rejected => ParseOutcome::Rejected,
        }
    }

    pub(in crate::parser) fn into_untimed(self) -> ParseOutcome<UntimedWord> {
        match self.0 {
            Ok(word) => ParseOutcome::Parsed(word),
            Err(WordRefusal::Incomplete { .. } | WordRefusal::DiagnosedRejection) => {
                ParseOutcome::Rejected
            }
        }
    }

    /// A standalone word fragment: incomplete syntax has no producer that
    /// reported it, so the fragment reports `incomplete` for it; a diagnosed
    /// rejection was reported where it was made.
    pub(in crate::parser) fn into_fragment_word(
        self,
        errors: &impl ErrorSink,
        incomplete: impl FnOnce() -> talkbank_model::ParseError,
    ) -> ParseOutcome<Word> {
        match self.0 {
            Ok(word) => ParseOutcome::Parsed(word.into_word()),
            Err(WordRefusal::Incomplete { .. }) => {
                errors.report(incomplete());
                ParseOutcome::Rejected
            }
            Err(WordRefusal::DiagnosedRejection) => ParseOutcome::Rejected,
        }
    }

    /// Preserve the replacement rule for a written omission prefix without
    /// fabricating its missing word body. Complete words are validated normally.
    pub(in crate::parser) fn into_replacement_word(
        self,
        errors: &impl ErrorSink,
    ) -> ParseOutcome<Word> {
        match self.0 {
            Ok(word) => ParseOutcome::Parsed(word.into_word()),
            Err(WordRefusal::Incomplete { span, category }) => {
                let category = category.map(WordCategory::from);
                if let Some(error) = replacement_omission_diagnostic(category.as_ref(), span.into())
                {
                    errors.report(error);
                }
                ParseOutcome::Rejected
            }
            Err(WordRefusal::DiagnosedRejection) => ParseOutcome::Rejected,
        }
    }
}
