//! Speaker-code validation: the typed chain that admits a speaker code.
//!
//! A speaker code is ASCII with no colon and no whitespace, wherever it
//! appears. Where it names the speaker of a main tier (`*CHI:`) it is also at
//! most [`MAX_MAIN_TIER_SPEAKER_LEN`] characters: CLAN's tier reader
//! (`getspeaker` in CLAN's `cutt.cpp`) refuses a main-tier name longer than
//! eight characters after its `*`, and CLAN CHECK stops on such a file. A
//! code declared in `@Participants` or `@ID` and never used on a main tier has
//! no length limit, as CLAN CHECK accepts it there.
//!
//! The two rules are two consuming steps, so the order and the site live in
//! the types rather than in a flag:
//!
//! ```text
//! SpeakerCode --SpeakerSpelling::admit--> SpeakerSpelling --on_main_tier--> MainTierSpeaker
//!              (character rule)                            (length rule)
//! ```
//!
//! A header site stops at [`SpeakerSpelling`]; a main tier's speaker goes on
//! to [`MainTierSpeaker`]. The length step accepts only a `SpeakerSpelling`,
//! so it never sees a non-ASCII code and may count bytes as characters.
//! [`report_invalid_speaker`] reports either step's refusal as E307.
//!
//! Reference: <https://talkbank.org/0info/manuals/CHAT.html#Speaker_ID>

use crate::{
    DiagnosticLocation, ErrorCode, ErrorContext, ErrorSink, ParseError, Span, SpeakerCode,
};

/// The longest speaker code a main tier can carry, in characters.
///
/// CLAN counts the bytes of a tier name. The length step runs only on a
/// [`SpeakerSpelling`], which is ASCII, so bytes and characters agree.
pub const MAX_MAIN_TIER_SPEAKER_LEN: usize = 8;

/// The character rule's refusal: a non-ASCII character, a colon (the tier
/// delimiter) or whitespace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error(
    "contains invalid character '{character}'. Speaker IDs must be ASCII and cannot contain colon (:) or whitespace"
)]
pub struct ReservedSpeakerCharacter {
    /// The first refused character.
    pub character: char,
}

/// The main-tier length rule's refusal: a code longer than
/// [`MAX_MAIN_TIER_SPEAKER_LEN`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error(
    "is {length} characters long; a main-tier speaker code is at most {MAX_MAIN_TIER_SPEAKER_LEN} characters, the longest tier name CLAN reads"
)]
pub struct SpeakerTooLongForAMainTier {
    /// The code's length in characters.
    pub length: usize,
}

/// Why a code cannot be a main tier's speaker: the refusal of either step of
/// [`MainTierSpeaker::admit`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum InvalidMainTierSpeaker {
    /// The character rule refused the code.
    #[error(transparent)]
    ReservedCharacter(#[from] ReservedSpeakerCharacter),
    /// The code is well spelled but too long for a main tier.
    #[error(transparent)]
    TooLong(#[from] SpeakerTooLongForAMainTier),
}

/// A speaker code that meets the character rule: ASCII, with no colon and no
/// whitespace. This is all a code declared in a header must meet.
///
/// Only [`SpeakerSpelling::admit`] makes one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpeakerSpelling(SpeakerCode);

impl SpeakerSpelling {
    /// Admit `code` by the character rule, refusing it for its first
    /// non-ASCII, colon or whitespace character.
    ///
    /// Other ASCII characters keep their existing policy, including lowercase
    /// and corpus-specific punctuation; grammar admission is separate.
    ///
    /// # Errors
    /// [`ReservedSpeakerCharacter`] naming the first refused character.
    pub fn admit(code: SpeakerCode) -> Result<Self, ReservedSpeakerCharacter> {
        match code
            .as_str()
            .chars()
            .find(|c| !c.is_ascii() || *c == ':' || c.is_whitespace())
        {
            Some(character) => Err(ReservedSpeakerCharacter { character }),
            None => Ok(Self(code)),
        }
    }

    /// The admitted code.
    #[must_use]
    pub const fn as_code(&self) -> &SpeakerCode {
        &self.0
    }

    /// Take this spelling on to a main tier, where it must also be at most
    /// [`MAX_MAIN_TIER_SPEAKER_LEN`] characters.
    ///
    /// `str::len` counts bytes; a `SpeakerSpelling` is ASCII, so that is
    /// the character count.
    ///
    /// # Errors
    /// [`SpeakerTooLongForAMainTier`] with the code's length.
    pub fn on_main_tier(self) -> Result<MainTierSpeaker, SpeakerTooLongForAMainTier> {
        match self.0.as_str().len() {
            length if length > MAX_MAIN_TIER_SPEAKER_LEN => {
                Err(SpeakerTooLongForAMainTier { length })
            }
            _ => Ok(MainTierSpeaker(self)),
        }
    }
}

/// A speaker code that can stand as a main tier's speaker (`*CHI:`): a
/// [`SpeakerSpelling`] of at most [`MAX_MAIN_TIER_SPEAKER_LEN`] characters.
///
/// Only [`SpeakerSpelling::on_main_tier`] makes one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MainTierSpeaker(SpeakerSpelling);

impl MainTierSpeaker {
    /// Both steps in order: the character rule, then the length rule.
    ///
    /// # Errors
    /// [`InvalidMainTierSpeaker`] with the refusal of the step that failed.
    pub fn admit(code: SpeakerCode) -> Result<Self, InvalidMainTierSpeaker> {
        Ok(SpeakerSpelling::admit(code)?.on_main_tier()?)
    }

    /// The admitted code.
    #[must_use]
    pub const fn as_code(&self) -> &SpeakerCode {
        self.0.as_code()
    }
}

/// Report one step's refusal of a retained speaker code as E307.
///
/// Parsed models retain malformed codes so diagnostics can quote and
/// round-trip recoverable source; a validator admits the code by the step its
/// site needs and hands any refusal here. `location` is the location in the
/// original file. Diagnostic context uses a code-local span because its
/// `source_text` is only the code, not the full file.
pub fn report_invalid_speaker(
    speaker: &SpeakerCode,
    refusal: &impl std::fmt::Display,
    location: crate::Location,
    errors: &impl ErrorSink,
) {
    let speaker = speaker.as_str();
    let local_span = Span::new(0, speaker.len());
    errors.report(ParseError::new(
        ErrorCode::InvalidSpeaker,
        DiagnosticLocation::from(location),
        ErrorContext::new(speaker, local_span, speaker),
        format!("Speaker ID '{speaker}' {refusal}"),
    ));
}
