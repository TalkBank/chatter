//! Exact logical-text admission for Phon companion tiers.
//!
//! # A body is nonempty, and tokens are proofs
//!
//! The three section grammars take a [`PhonBody`]: the text after the tier's
//! `%label:<TAB>`, proved nonempty. Whether a tier with NO body is a parsed
//! tier is not a grammar question and is not answered here; the lowering
//! that owns the line decides it before any grammar runs, so the three
//! parsers cannot disagree about it.
//!
//! Every section grammar starts from the same division of a body into
//! tokens. [`phon_tokens`] makes that division once and returns
//! [`PhonToken`]s: borrowed slices of the body, each proved nonempty and free
//! of a space or a line break. A nonempty body yields at least one token or
//! is refused, so each parser returns a [`NonEmptyVec`]. The section parsers
//! build their owned model values from those proofs, so nothing downstream
//! asks again whether a word is empty, and no intermediate copy of the body
//! is made.

use crate::model::{EmptyText, NonEmptyStr, NonEmptyVec};
mod tokens;
pub(super) use tokens::{PhonToken, phon_tokens};
pub use tokens::{PhonTokenError, PhonTokenPosition, PhonWhitespaceError};

use super::text::PhointTextError;
use super::{
    AlignmentPair, AlignmentSegment, AlignmentSegmentError, BULLET_DELIM, Bullet, PhointGroup,
    PhointText, PhoneInterval, SylWordText, WordAlignment,
};

/// Errors from parsing `%phoint` content into time-aligned phone groups.
///
/// Structural problems (a phone with no bullet, a bullet that is not
/// `\u{0015}<int>_<int>\u{0015}`) are parse errors. Semantic problems
/// (`start >= end`, non-monotonic intervals, phones not reproducing `%pho`) are
/// validation concerns checked later, so a well-formed-but-invalid bullet still
/// parses here.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PhointParseError {
    /// Word and token separators did not follow the Phon text grammar.
    #[error(transparent)]
    Whitespace(#[from] PhonWhitespaceError),
    /// A group contained no phone/bullet tokens.
    #[error("empty %phoint group")]
    EmptyGroup,
    /// A phone token was not followed by a bullet token.
    #[error("%phoint phone {0:?} is not followed by a time bullet")]
    MissingBullet(String),
    /// The token standing where a timed element belongs is not `text`.
    #[error("%phoint timed element {text:?} is not text: {reason}")]
    InvalidText {
        /// The refused token, as written.
        text: String,
        /// Why the `text` production refuses it.
        reason: PhointTextError,
    },
    /// A bullet token was not `\u{0015}<int>_<int>\u{0015}`.
    #[error("malformed %phoint bullet: {0:?}")]
    MalformedBullet(String),
    /// A bullet's start or end was not `digit+`.
    #[error("%phoint bullet has a non-integer offset: {0:?}")]
    NonIntegerOffset(String),
    /// A bullet's start or end is `digit+`, as the grammar requires, but too
    /// large to hold as a millisecond offset.
    #[error("%phoint bullet has an offset too large to represent: {0:?}")]
    OffsetOutOfRange(String),
}

/// The body of a Phon companion tier: the text after `%label:<TAB>`, proved
/// nonempty.
///
/// The only input the section grammars accept. An empty body never reaches
/// them, so none of them has an opinion about it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PhonBody<'a>(NonEmptyStr<'a>);

impl<'a> PhonBody<'a> {
    /// Admit a body. An empty text is refused: a tier that declares nothing
    /// is the lowering's case, not a grammar input.
    pub const fn new(text: &'a str) -> Result<Self, EmptyText> {
        match NonEmptyStr::new(text) {
            Ok(text) => Ok(Self(text)),
            Err(empty) => Err(empty),
        }
    }

    /// The body text, for its original lifetime.
    #[must_use]
    pub const fn as_str(self) -> &'a str {
        self.0.as_str()
    }
}

/// Parse a `%phoint` body into time-aligned phone groups.
///
/// Groups are separated by ` / `; within a group, tokens alternate phone then
/// bullet (`\u{0015}start_end\u{0015}`).
pub fn parse_phoint_content(
    content: PhonBody<'_>,
) -> Result<NonEmptyVec<PhointGroup>, PhointParseError> {
    let tokens = phon_tokens(content)?;
    let is_separator = |token: &PhonToken<'_>| token.as_str() == PhointText::GROUP_SEPARATOR;
    // The tokens before the first separator are the first group; a body
    // with no separator is one group. Either way there is a first group to
    // parse, so no "no group at all" case exists to report.
    let (first, rest) = match tokens.iter().position(is_separator) {
        Some(separator) => (&tokens[..separator], Some(&tokens[separator + 1..])),
        None => (&tokens[..], None),
    };
    NonEmptyVec::try_new(
        parse_phoint_group(first)?,
        rest.into_iter()
            .flat_map(|rest| rest.split(is_separator))
            .map(parse_phoint_group),
    )
}

/// Parse one ` / `-delimited group: alternating phone and bullet tokens.
fn parse_phoint_group(group: &[PhonToken<'_>]) -> Result<PhointGroup, PhointParseError> {
    let mut tokens = group.iter().copied();
    let mut phones = Vec::with_capacity(group.len() / 2);
    while let Some(phone_tok) = tokens.next() {
        let bullet_tok = tokens
            .next()
            .ok_or_else(|| PhointParseError::MissingBullet(phone_tok.as_str().to_owned()))?;
        let phone =
            PhointText::from_token(phone_tok).map_err(|reason| PhointParseError::InvalidText {
                text: phone_tok.as_str().to_owned(),
                reason,
            })?;
        let bullet = parse_phoint_bullet(bullet_tok.as_str())?;
        phones.push(PhoneInterval { phone, bullet });
    }
    // The one emptiness decision for a group: the model type cannot hold an
    // empty one, so no reader checks again.
    let phones = NonEmptyVec::try_from(phones).map_err(|_| PhointParseError::EmptyGroup)?;
    Ok(PhointGroup { phones })
}

/// Parse one `\u{0015}start_end\u{0015}` bullet token into a [`Bullet`].
///
/// Decimal spelling is admitted here; `start < end` is a validation rule.
fn parse_phoint_bullet(tok: &str) -> Result<Bullet, PhointParseError> {
    let inner = tok
        .strip_prefix(BULLET_DELIM)
        .and_then(|s| s.strip_suffix(BULLET_DELIM))
        .ok_or_else(|| PhointParseError::MalformedBullet(tok.to_string()))?;
    let (start, end) = inner
        .split_once('_')
        .ok_or_else(|| PhointParseError::MalformedBullet(tok.to_string()))?;
    let offset = |raw| match PhonMilliseconds::parse(raw) {
        Ok(offset) => Ok(offset.0),
        Err(OffsetRefusal::NotDigits) => Err(PhointParseError::NonIntegerOffset(tok.to_string())),
        Err(OffsetRefusal::TooLarge) => Err(PhointParseError::OffsetOutOfRange(tok.to_string())),
    };
    // The token text carries no offsets of its own.
    Ok(Bullet::new(
        crate::Location::Unlocated,
        offset(start)?,
        offset(end)?,
    ))
}

/// Only ASCII `digit+` can reach numeric conversion; Rust's integer parser also
/// admits a leading `+`, which the Phon interval grammar does not permit.
struct PhonMilliseconds(u64);

/// Why an offset spelling is not a usable millisecond count.
enum OffsetRefusal {
    /// The spelling is not `digit+`: a grammar failure.
    NotDigits,
    /// The spelling is `digit+` but exceeds the offset type: grammatical, and
    /// not something this model can hold.
    TooLarge,
}

impl PhonMilliseconds {
    fn parse(raw: &str) -> Result<Self, OffsetRefusal> {
        if raw.is_empty() || !raw.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(OffsetRefusal::NotDigits);
        }
        // All digits, so the only way the conversion fails is overflow.
        raw.parse().map(Self).map_err(|_| OffsetRefusal::TooLarge)
    }
}

// ---------------------------------------------------------------------------
// Tokens
// ---------------------------------------------------------------------------

/// Parse a `%phoaln` body into word alignments.
///
/// Format: space-separated words, each word has comma-separated `source↔target`
/// pairs where either side may be `∅`.
pub fn parse_phoaln_content(
    content: PhonBody<'_>,
) -> Result<NonEmptyVec<WordAlignment>, PhoalnParseError> {
    let (first, rest) = split_first_token(phon_tokens(content)?);
    NonEmptyVec::try_new(parse_word_alignment(first)?, rest.map(parse_word_alignment))
}

/// The first token and the tokens after it. Total, because the token list
/// is nonempty by its type.
fn split_first_token(
    tokens: NonEmptyVec<PhonToken<'_>>,
) -> (PhonToken<'_>, impl Iterator<Item = PhonToken<'_>>) {
    let first = *tokens.first();
    (first, tokens.into_iter().skip(1))
}

/// Parse one word: comma-separated pairs, at least one.
fn parse_word_alignment(word: PhonToken<'_>) -> Result<WordAlignment, PhoalnParseError> {
    // The text before the first comma is the first pair; a word with no
    // comma is one pair. Either way there is a first pair to parse, so no
    // "no pair at all" case exists to report.
    let (first, rest) = match word.as_str().split_once(',') {
        Some((first, rest)) => (first, Some(rest)),
        None => (word.as_str(), None),
    };
    // One allocation holds the first pair and the fallible rest.
    Ok(WordAlignment {
        pairs: NonEmptyVec::try_new(
            parse_alignment_pair(first)?,
            rest.into_iter()
                .flat_map(|rest| rest.split(','))
                .map(parse_alignment_pair),
        )?,
    })
}

/// Parse a single `source↔target` alignment pair.
///
/// The spec requires exactly one `↔` per pair; a second arrow most often
/// means a missing space swallowed a word boundary (`a↔b c↔c` typed as
/// `a↔bc↔c`), which would otherwise silently fold into one malformed
/// segment rather than surface as the structural error it is.
fn parse_alignment_pair(s: &str) -> Result<AlignmentPair, PhoalnParseError> {
    // The ↔ character is U+2194 (LEFT RIGHT ARROW), 3 bytes in UTF-8
    let mut arrows = s.match_indices('↔');
    let Some((arrow_pos, _)) = arrows.next() else {
        return Err(PhoalnParseError::MissingArrow(s.to_string()));
    };
    if arrows.next().is_some() {
        return Err(PhoalnParseError::MultipleArrows(s.to_string()));
    }

    let source_str = &s[..arrow_pos];
    let target_str = &s[arrow_pos + '↔'.len_utf8()..];

    let source = parse_alignment_side(source_str)?;
    let target = parse_alignment_side(target_str)?;
    Ok(AlignmentPair::new(source, target))
}

fn parse_alignment_side(text: &str) -> Result<Option<AlignmentSegment>, PhoalnParseError> {
    if text == "∅" {
        return Ok(None);
    }
    AlignmentSegment::new(text)
        .map(Some)
        .map_err(PhoalnParseError::InvalidSegment)
}

/// Errors from parsing `%phoaln` content.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PhoalnParseError {
    /// Word separators did not follow the Phon text grammar.
    #[error(transparent)]
    Whitespace(#[from] PhonWhitespaceError),
    /// Missing `↔` separator in an alignment pair.
    #[error("missing '↔' separator in alignment pair: {0}")]
    MissingArrow(String),
    /// More than one `↔` separator in an alignment pair (the spec requires
    /// exactly one).
    #[error("more than one '↔' separator in alignment pair: {0}")]
    MultipleArrows(String),
    /// A non-null side failed lexical admission (including observed emptiness).
    #[error(transparent)]
    InvalidSegment(AlignmentSegmentError),
}

/// Parse a `%modsyl` or `%phosyl` body into its words.
///
/// Admits exact logical word boundaries. Within-word position-code parsing is
/// deferred so malformed and unknown codes remain available for validation.
pub fn parse_syl_content(
    content: PhonBody<'_>,
) -> Result<NonEmptyVec<SylWordText>, SylContentError> {
    let (first, rest) = split_first_token(phon_tokens(content)?);
    Ok(NonEmptyVec::new(
        SylWordText::from_token(first),
        rest.map(SylWordText::from_token),
    ))
}

/// The syllable body could not be divided into grammatical word tokens.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SylContentError {
    /// Word separators did not follow the Phon text grammar.
    #[error(transparent)]
    Whitespace(#[from] PhonWhitespaceError),
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Guards: A forty-digit offset reports range overflow and +1 reports non-digit grammar.
    /// Kind: boundary
    /// Not a type: `PhonBody` and `PhonToken` admit nonempty source slices and section grammars retain
    ///   nonempty results. `PhonMilliseconds` admission distinguishes two actual input defects before
    ///   exposing a count.
    /// State: none
    /// Concurrency: none
    #[test]
    fn an_offset_too_large_is_not_called_a_non_integer() {
        let huge = format!("\u{15}0_{}\u{15}", "9".repeat(40));
        assert_eq!(
            parse_phoint_bullet(&huge),
            Err(PhointParseError::OffsetOutOfRange(huge.clone()))
        );
        assert_eq!(
            parse_phoint_bullet("\u{15}+1_2\u{15}"),
            Err(PhointParseError::NonIntegerOffset(
                "\u{15}+1_2\u{15}".into()
            ))
        );
    }
}
