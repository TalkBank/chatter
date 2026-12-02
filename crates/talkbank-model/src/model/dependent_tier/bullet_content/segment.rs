//! Segment primitives for free-form tiers that embed media bullets.
//!
//! These segment types preserve exact inline ordering between plain text,
//! timing bullets, picture references, and continuation markers so roundtrip
//! serialization remains lossless.
//!
//! CHAT reference anchor:
//! - [Media bullets](https://talkbank.org/0info/manuals/CHAT.html#Bullets)

use crate::model::WrittenTiming;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talkbank_derive::{SemanticEq, SpanShift};

/// A segment of content that can be text, a media bullet, or a picture reference.
///
/// Represents one piece of content within a tier that supports inline bullets.
/// Content is broken into segments to preserve the exact position and timing of
/// media bullets relative to the surrounding text.
///
/// # CHAT Format Examples
///
/// Plain text segment:
/// ```text
/// "this is text"
/// ```
///
/// Media timing bullet:
/// ```text
/// \u00152051689_2052652\u0015
/// ```
///
/// Picture reference:
/// ```text
/// \u0015%pic:\"photo.jpg\"\u0015
/// ```
///
/// # References
///
/// - [CHAT Manual: Media Bullets](https://talkbank.org/0info/manuals/CHAT.html#Bullets)
#[derive(
    Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift,
)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BulletContentSegment {
    /// Plain text content
    Text(BulletContentText),
    /// Media timing bullet: \`u0015START_END\u0015`
    Bullet(BulletContentBullet),
    /// Rejected media source, retained without numeric timing.
    /// Recovery only: validation always refuses it, so the public schema,
    /// which describes valid transcripts, omits it.
    #[schemars(skip)]
    UnparsedBullet(crate::model::UnparsedBullet),
    /// Picture reference: \u0015%pic:\"filename\"\u0015
    /// Only valid in @Comment and %com
    Picture(BulletContentPicture),
    /// Continuation marker: newline + tab (preserves wrapping)
    Continuation,
}

impl BulletContentSegment {
    /// Create a plain text segment.
    ///
    /// Text segments preserve exact lexical content between bullets and are
    /// emitted verbatim during CHAT serialization.
    ///
    /// # Errors
    /// Returns [`InvalidBulletText`] for CR, LF or a media delimiter. Line
    /// wrapping, timing and pictures require their explicit segment variants.
    pub fn text(s: impl Into<smol_str::SmolStr>) -> Result<Self, InvalidBulletText> {
        BulletContentText::new(s).map(Self::Text)
    }

    /// Create a media timing bullet segment with the given start and end times.
    ///
    /// The times are stored in milliseconds and later serialized in the
    /// canonical `\u0015START_END\u0015` form.
    #[must_use]
    pub const fn bullet(start_ms: u64, end_ms: u64) -> Self {
        Self::Bullet(BulletContentBullet::new(start_ms, end_ms))
    }

    /// Create a picture reference segment with the given filename.
    ///
    /// Picture segments are preserved as explicit units so callers do not need
    /// to parse `%pic:` syntax out of plain text.
    ///
    /// # Errors
    /// Returns [`super::InvalidPictureFilename`] when the filename cannot
    /// occupy the delimited picture field.
    pub fn picture(
        filename: impl Into<smol_str::SmolStr>,
    ) -> Result<Self, super::InvalidPictureFilename> {
        super::PictureFilename::new(filename).map(Self::from_picture_filename)
    }

    /// Consume a checked filename without repeating its admission.
    #[must_use]
    pub const fn from_picture_filename(filename: super::PictureFilename) -> Self {
        Self::Picture(BulletContentPicture { filename })
    }

    /// Create a continuation marker segment (newline + tab).
    ///
    /// Continuation markers preserve wrapped dependent-tier formatting for
    /// roundtrip output fidelity.
    #[must_use]
    pub const fn continuation() -> Self {
        Self::Continuation
    }
}

/// Plain text content within a bullet content segment.
///
/// An admitted plain text run. CR, LF and the media delimiter U+0015 cannot
/// occur in this value: line wrapping, timing and pictures belong to their
/// explicit [`BulletContentSegment`] variants. The private field and validating
/// deserializer share this admission with constructors.
/// Empty or blank text remains representable: the containing tier owns whether
/// it has any visible content, a different invariant from text admission.
///
/// ```compile_fail
/// use talkbank_model::BulletContentText;
/// let forged = BulletContentText { text: "first\nsecond".into() };
/// ```
///
/// Reference: <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, SemanticEq, SpanShift)]
#[serde(try_from = "RawBulletContentText")]
pub struct BulletContentText {
    text: smol_str::SmolStr,
}

/// Structural CHAT syntax found while admitting a plain text run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum InvalidBulletText {
    /// Line wrapping must be an explicit continuation segment.
    #[error(
        "plain text contains a line break at byte {byte_offset}; use an explicit continuation segment"
    )]
    LineBreak {
        /// Byte offset within the rejected text, not a document coordinate.
        byte_offset: usize,
    },
    /// Media syntax must be an explicit bullet or picture segment.
    #[error(
        "plain text contains a media delimiter at byte {byte_offset}; use an explicit bullet or picture segment"
    )]
    MediaDelimiter {
        /// Byte offset within the rejected text, not a document coordinate.
        byte_offset: usize,
    },
}

impl InvalidBulletText {
    /// Byte offset within the rejected text, not a document coordinate.
    #[must_use]
    pub const fn byte_offset(self) -> usize {
        match self {
            Self::LineBreak { byte_offset } | Self::MediaDelimiter { byte_offset } => byte_offset,
        }
    }
}

/// Borrowed text admitted as a plain segment of media-bearing content.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BulletTextSlice<'text>(&'text str);

/// A static spelling admitted before constructing owned text.
pub type BulletTextLiteral = BulletTextSlice<'static>;

impl<'text> BulletTextSlice<'text> {
    /// Admit text through the same structural-byte check as owned input.
    ///
    /// # Errors
    /// Returns [`InvalidBulletText`] for the first CR, LF or media delimiter.
    pub const fn new(text: &'text str) -> Result<Self, InvalidBulletText> {
        match check_bullet_text(text) {
            Ok(()) => Ok(Self(text)),
            Err(error) => Err(error),
        }
    }

    /// Materialize the checked bytes without repeating admission.
    #[must_use]
    pub fn into_owned(self) -> BulletContentText {
        BulletContentText {
            text: self.0.into(),
        }
    }
}

/// Untrusted text object admitted through the checked content constructor.
#[derive(Deserialize)]
struct RawBulletContentText {
    text: smol_str::SmolStr,
}

impl TryFrom<RawBulletContentText> for BulletContentText {
    type Error = InvalidBulletText;

    fn try_from(raw: RawBulletContentText) -> Result<Self, Self::Error> {
        Self::new(raw.text)
    }
}

impl BulletContentText {
    /// Admit a plain text run, preserving every byte.
    ///
    /// # Errors
    /// Returns [`InvalidBulletText`] for the first CR, LF or media delimiter.
    pub fn new(text: impl Into<smol_str::SmolStr>) -> Result<Self, InvalidBulletText> {
        let text = text.into();
        check_bullet_text(&text)?;
        Ok(Self { text })
    }

    /// Consume a static admission proof without repeating its check.
    #[must_use]
    pub const fn from_literal(text: BulletTextLiteral) -> Self {
        Self {
            text: smol_str::SmolStr::new_static(text.0),
        }
    }

    /// Borrow the admitted text; there is no mutable raw-string access.
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.text.as_str()
    }

    /// Existing free-text spacing policy, performed on admitted text. Removing
    /// ASCII spaces cannot introduce a structural byte, so the proof is retained.
    pub(super) fn normalize_spacing(self) -> Option<Self> {
        let mut normalized = String::with_capacity(self.text.len());
        let mut space = false;
        for ch in self.text.chars() {
            if ch == ' ' {
                space = true;
            } else {
                if space && !normalized.is_empty() {
                    normalized.push(' ');
                }
                normalized.push(ch);
                space = false;
            }
        }
        if normalized.is_empty() {
            None
        } else {
            Some(Self {
                text: normalized.into(),
            })
        }
    }
}

const fn check_bullet_text(text: &str) -> Result<(), InvalidBulletText> {
    let bytes = text.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'\r' || bytes[index] == b'\n' {
            return Err(InvalidBulletText::LineBreak { byte_offset: index });
        }
        if bytes[index] == b'\x15' {
            return Err(InvalidBulletText::MediaDelimiter { byte_offset: index });
        }
        index += 1;
    }
    Ok(())
}

impl JsonSchema for BulletContentText {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "BulletContentText".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "description": "A plain text run without CR, LF or media delimiters. Use explicit continuation, bullet or picture segments for structural content.",
            "type": "object",
            "properties": {
                "text": { "type": "string", "not": { "pattern": "[\r\n\u{0015}]" } }
            },
            "required": ["text"]
        })
    }
}

/// A media timing bullet within a bullet-content segment.
///
/// This is an alias of [`WrittenTiming`], reused here to keep timing semantics
/// consistent across headers, main tiers, and dependent-tier bullet payloads.
pub type BulletContentBullet = WrittenTiming;

/// A picture reference within a bullet content segment.
///
/// References:
/// - <https://talkbank.org/0info/manuals/CHAT.html#Internal_Media>
/// - <https://talkbank.org/0info/manuals/CHAT.html#Working_with_Media>
#[derive(
    Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift,
)]
pub struct BulletContentPicture {
    /// The picture filename (e.g., `"photo.jpg"`).
    pub filename: super::PictureFilename,
}
