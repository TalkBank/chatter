//! A free-text tier whose body cannot be read, and the one judgment that
//! says so for both parser backends.
//!
//! # The rule
//!
//! In the body of a free-text tier (`%com`, `%eng`, every other standard
//! text tier, and a user-defined `%x` tier) the only structured character is
//! U+0015 (NAK). It may appear only inside an inline structure the tier's
//! grammar admits:
//!
//! - a media bullet, `NAK digits _ digits NAK`, on every free-text tier;
//! - a picture reference, `NAK %pic:"name" NAK`, on `%com` only.
//!
//! A body is unreadable exactly when a NAK does not begin one of those. There
//! is no other way for a free-text body to fail: everything else in it is
//! text.
//!
//! # Why a marker and not a tier
//!
//! An unreadable body is not text the file meant: keeping part of it (the
//! Tree-sitter backend once kept the words before the bad NAK as a parsed
//! `%com`) silently alters the tier, and keeping all of it as stored source
//! (the re2c backend once did) gives every consumer a payload nothing may
//! interpret. So the model keeps exactly what is known: the tier's label and
//! where its line is. [`UnreadableTextTier`] holds those two facts and no
//! body text. It is never a parsed text tier, and no writer accepts a
//! document holding one (see `ErrorFreeChatFile`).
//!
//! # One judgment, one diagnostic
//!
//! [`UnreadableTextTier::judge_line`] is the shared lowering. Each backend
//! hands it the complete tier line (source and span) it already delimited;
//! the label and the body are read from that line here, so the two backends
//! cannot read them differently. For an unreadable body it reports exactly
//! one E316, located at the first NAK that begins no inline structure, with
//! one wording, and returns the marker. The backend then reports nothing
//! further for that line.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talkbank_derive::{SemanticEq, SpanShift};

use super::standard_kind::{BulletTextTierKind, DependentTierLabelKind, StandardTierBody};
use crate::model::NonEmptyString;
use crate::{ErrorCode, ErrorSink, Location, ParseError, Span};

/// The one structured character of a free-text body.
const NAK: char = '\u{0015}';

/// The tier whose body holds picture references besides media bullets.
const PICTURE_PREFIX: &str = "%pic:\"";

/// A dependent tier whose line was seen but whose body could not be read.
///
/// It records the label the line carries (without its `%`) and the line's
/// location, and nothing else: no body text is stored, so nothing can
/// mistake it for content. On the wire it is `{"label": "com"}` under the
/// variant tag `UnreadableText`; the location, like every tier's, is not
/// serialized.
#[derive(
    Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift,
)]
pub struct UnreadableTextTier {
    /// The label of the line, without its `%` or separator (`com`, `xnote`).
    label: NonEmptyString,
    /// The complete tier line, prefix through line ending, when located.
    #[serde(skip, default = "crate::Location::unlocated")]
    #[schemars(skip)]
    location: Location,
}

/// What the shared judgment found on one free-text tier line.
#[derive(Debug)]
pub enum FreeTextBody {
    /// The line's label does not name a free-text tier, or the line has no
    /// `:<TAB>` separator and so no body to judge. The caller lowers the
    /// line by its own grammar; nothing was reported.
    NotJudged,
    /// Every NAK in the body begins an inline structure the tier admits.
    /// Nothing was reported; the caller lowers the body as text.
    Readable,
    /// The body cannot be read. One E316 has been reported; the caller
    /// attaches this marker in the line's place and reports nothing more.
    Unreadable(UnreadableTextTier),
}

/// Which inline structures a free-text body admits besides plain text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum InlineStructures {
    /// Media bullets only.
    Bullets,
    /// Media bullets and `%pic` picture references (`%com`).
    BulletsAndPictures,
}

impl InlineStructures {
    /// The structures the grammar gives a label's body, or `None` when the
    /// label does not name a free-text tier (a structured tier, `%tim`, a
    /// Phon companion, or an unsupported label are judged by their own
    /// grammars, not by this rule).
    fn of_label(label: &str) -> Option<Self> {
        match DependentTierLabelKind::of(label) {
            DependentTierLabelKind::UserDefined(_) => Some(Self::Bullets),
            DependentTierLabelKind::Standard(kind) => match kind.body() {
                StandardTierBody::BulletText(BulletTextTierKind::Com) => {
                    Some(Self::BulletsAndPictures)
                }
                StandardTierBody::BulletText(_) | StandardTierBody::PlainText(_) => {
                    Some(Self::Bullets)
                }
                StandardTierBody::Mor
                | StandardTierBody::Gra
                | StandardTierBody::Phonology(_)
                | StandardTierBody::Sin
                | StandardTierBody::Wor
                | StandardTierBody::Tim
                | StandardTierBody::Phon(_) => None,
            },
            DependentTierLabelKind::Unsupported => None,
        }
    }

    /// The wording of the E316, naming what a NAK must begin on this tier.
    const fn expected(self) -> &'static str {
        match self {
            Self::Bullets => "a media bullet (start_end between two U+0015)",
            Self::BulletsAndPictures => {
                "a media bullet (start_end between two U+0015) or a %pic picture reference"
            }
        }
    }

    /// The length in bytes of the inline structure that begins `text` (whose
    /// first character is a NAK), or `None` when it begins none.
    fn structure_at(self, text: &str) -> Option<usize> {
        let after_open = text.strip_prefix(NAK)?;
        bullet_length(after_open)
            .or_else(|| match self {
                Self::BulletsAndPictures => picture_length(after_open),
                Self::Bullets => None,
            })
            .map(|inner| NAK.len_utf8() + inner)
    }
}

/// `digits _ digits NAK` at the start of `text`: the bytes after an opening
/// NAK that complete a media bullet, as the grammar's `bullet` rule reads it.
fn bullet_length(text: &str) -> Option<usize> {
    let start = leading_count(text, |byte| byte.is_ascii_digit())?;
    let rest = text[start..].strip_prefix('_')?;
    let end = leading_count(rest, |byte| byte.is_ascii_digit())?;
    rest[end..].strip_prefix(NAK)?;
    Some(start + '_'.len_utf8() + end + NAK.len_utf8())
}

/// `%pic:"name" NAK` at the start of `text`, where the name is one ASCII
/// letter or digit followed by letters, digits and `/ - _ ' .`: the bytes
/// after an opening NAK that complete the grammar's `inline_pic` token.
fn picture_length(text: &str) -> Option<usize> {
    let name = text.strip_prefix(PICTURE_PREFIX)?;
    // The first character of a name is a letter or digit; the rest may also
    // be one of the grammar's five punctuation characters.
    leading_count(&name[..name.len().min(1)], |byte| {
        byte.is_ascii_alphanumeric()
    })?;
    let length = leading_count(name, |byte| {
        byte.is_ascii_alphanumeric() || b"/-_'.".contains(&byte)
    })?;
    name[length..].strip_prefix('"')?.strip_prefix(NAK)?;
    Some(PICTURE_PREFIX.len() + length + '"'.len_utf8() + NAK.len_utf8())
}

/// How many leading ASCII bytes of `text` satisfy `admits`, or `None` when
/// not even one does. Every byte admitted is ASCII, so the count is also a
/// character boundary.
fn leading_count(text: &str, admits: impl Fn(u8) -> bool) -> Option<usize> {
    match text.bytes().take_while(|byte| admits(*byte)).count() {
        0 => None,
        count => Some(count),
    }
}

/// The byte offset, within `body`, of the first NAK that begins no inline
/// structure the tier admits, or `None` when the body is readable.
fn first_unreadable_nak(body: &str, structures: InlineStructures) -> Option<usize> {
    let mut position = 0;
    while let Some(found) = body[position..].find(NAK) {
        let at = position + found;
        match structures.structure_at(&body[at..]) {
            Some(length) => position = at + length,
            None => return Some(at),
        }
    }
    None
}

impl UnreadableTextTier {
    /// Mark a tier line whose body could not be read, without its text.
    ///
    /// For a backend that has already reported why the line is unreadable
    /// (a line its own lexer refused for another reason, or a defect of the
    /// caller): free-text bodies are judged by [`Self::judge_line`], which
    /// reports its own diagnostic.
    pub fn new(label: NonEmptyString, location: impl Into<Location>) -> Self {
        Self {
            label,
            location: location.into(),
        }
    }

    /// Judge the body of one free-text tier line: the lowering both backends
    /// share.
    ///
    /// `text` is the complete tier line, its `%label` prefix through its
    /// line ending, exactly as the backend delimited it, and `line` is where
    /// that text lies in the document. The label and the body (the text
    /// after `:<TAB>`, without the line ending) are read from `text` here.
    /// See [`FreeTextBody`] for what each result asks of the caller; only
    /// [`FreeTextBody::Unreadable`] reports anything.
    pub fn judge_line(text: &str, line: Span, errors: &impl ErrorSink) -> FreeTextBody {
        let Some(envelope) = super::unparsed::LineEnvelope::of(text) else {
            return FreeTextBody::NotJudged;
        };
        let Some(structures) = InlineStructures::of_label(envelope.label) else {
            return FreeTextBody::NotJudged;
        };
        let (Some(body), Ok(label)) = (envelope.body, NonEmptyString::new(envelope.label)) else {
            return FreeTextBody::NotJudged;
        };
        let Some(offset) = first_unreadable_nak(body, structures) else {
            return FreeTextBody::Readable;
        };
        // `body` is a slice of `text`, which lies at `line.start()`, so this
        // is the NAK's offset in the document.
        let body_start = body.as_ptr() as usize - text.as_ptr() as usize;
        let at = line.start() + body_start + offset;
        errors.report(ParseError::at_span(
            ErrorCode::UnparsableContent,
            Span::new(at, at + NAK.len_utf8()),
            format!(
                "%{} body cannot be read: this U+0015 does not begin {}",
                label.as_str(),
                structures.expected()
            ),
        ));
        FreeTextBody::Unreadable(Self::new(label, line))
    }

    /// The label of the line, without its `%` or separator.
    #[must_use]
    pub fn label(&self) -> &str {
        self.label.as_str()
    }

    /// The complete tier line's location, when known.
    #[must_use]
    pub const fn location(&self) -> Location {
        self.location
    }

    /// Re-express the line's location.
    #[must_use]
    pub fn map_location(mut self, project: impl FnOnce(Span) -> Span) -> Self {
        self.location = self.location.map(project);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ErrorCollector;

    /// Judge `line` as the whole source.
    fn judge(line: &str) -> (FreeTextBody, Vec<ParseError>) {
        let errors = ErrorCollector::new();
        let judged = UnreadableTextTier::judge_line(line, Span::new(0, line.len()), &errors);
        (judged, errors.into_vec())
    }

    /// Bullets, pictures on `%com`, and NAK-free text are readable, and
    /// nothing is reported for them.
    /// Guards: Valid text timing pictures and continuations yield readable bodies.
    /// Kind: boundary
    /// Not a type: `FreeTextBody` is a closed observation whose unreadable variant retains its actual
    ///   tier location. Actual COM ENG and custom line bytes must pass the inline-structure scanner
    ///   without findings.
    /// State: none
    /// Concurrency: none
    #[test]
    fn well_formed_inline_structures_are_readable() {
        for line in [
            "%com:\tplain words\n",
            "%com:\tbefore \u{15}1000_2000\u{15} after\n",
            "%com:\t\u{15}%pic:\"a/b-c_d'e.jpg\"\u{15} see\n",
            "%eng:\tthe \u{15}1_2\u{15}\n",
            "%xnote:\tmore\n\tcontinued \u{15}5_6\u{15}\n",
        ] {
            let (judged, reported) = judge(line);
            assert!(matches!(judged, FreeTextBody::Readable), "{line:?}");
            assert!(reported.is_empty(), "{line:?}");
        }
    }

    /// One E316 per unreadable body, at the first NAK that begins nothing,
    /// whatever follows it.
    /// Guards: Malformed inline structure reports exactly the first stray NAK byte.
    /// Kind: boundary
    /// Not a type: `FreeTextBody` is a closed observation whose unreadable variant retains its actual
    ///   tier location. Five physical lines exercise malformed numbers isolated NAK repeated NAK
    ///   and wrong-tier pictures.
    /// State: none
    /// Concurrency: none
    #[test]
    fn the_first_stray_nak_is_the_one_diagnostic() -> Result<(), Box<dyn std::error::Error>> {
        for (line, at) in [
            ("%com:\tbefore \u{15}1000X2000\u{15} after\n", 13),
            ("%com:\t\u{15} oops\n", 6),
            ("%eng:\t\u{15}1_2\u{15} \u{15} \u{15}\n", 12),
            ("%xmod:\tx \u{15}12_\u{15}\n", 9),
            // A picture is a `%com` structure only.
            ("%eng:\t\u{15}%pic:\"a.jpg\"\u{15}\n", 6),
        ] {
            let (judged, reported) = judge(line);
            let FreeTextBody::Unreadable(marker) = judged else {
                return Err(format!("{line:?} judged readable").into());
            };
            assert_eq!(reported.len(), 1, "{line:?}");
            assert_eq!(reported[0].code, ErrorCode::UnparsableContent);
            assert_eq!(
                reported[0].location.span(),
                Some(Span::new(at, at + 1)),
                "{line:?}"
            );
            assert_eq!(
                marker.location(),
                Location::Located(Span::new(0, line.len()))
            );
        }
        Ok(())
    }

    /// Lines this rule does not govern are left to their own grammars, and
    /// nothing is reported for them.
    /// Guards: Free-text judgment defers structured unknown and malformed-label lines.
    /// Kind: policy
    /// Not a type: `FreeTextBody` is a closed observation whose unreadable variant retains its actual
    ///   tier location. Raw MOR TIM PHOSYL foo and missing-colon lines must select `NotJudged`
    ///   without speculative findings.
    /// State: none
    /// Concurrency: none
    #[test]
    fn structured_and_unknown_tiers_are_not_judged() {
        for line in [
            "%mor:\tn|dog \u{15} .\n",
            "%tim:\t\u{15}\n",
            "%phosyl:\t\u{15}\n",
            "%foo:\t\u{15}\n",
            "%com \u{15}\n",
        ] {
            let (judged, reported) = judge(line);
            assert!(matches!(judged, FreeTextBody::NotJudged), "{line:?}");
            assert!(reported.is_empty(), "{line:?}");
        }
    }

    /// The marker's wire shape is its label alone.
    /// Guards: Unreadable markers serialize only their label and restore unlocated provenance.
    /// Kind: wire
    /// Not a type: `FreeTextBody` is a closed observation whose unreadable variant retains its actual
    ///   tier location. A judged COM line must lose source location explicitly at its marker-only
    ///   JSON boundary.
    /// State: none
    /// Concurrency: none
    #[test]
    fn the_marker_serializes_its_label_and_nothing_else() -> Result<(), Box<dyn std::error::Error>>
    {
        let (FreeTextBody::Unreadable(marker), _) = judge("%com:\t\u{15} oops\n") else {
            return Err("unreadable".into());
        };
        let json = serde_json::to_value(&marker).map_err(|error| format!("json: {error:?}"))?;
        assert_eq!(json, serde_json::json!({"label": "com"}));
        let read: UnreadableTextTier =
            serde_json::from_value(json).map_err(|error| format!("readback: {error:?}"))?;
        assert_eq!(read.label(), "com");
        assert_eq!(read.location(), Location::Unlocated);
        Ok(())
    }
}
