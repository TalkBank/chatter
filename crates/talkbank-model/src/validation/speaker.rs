//! Speaker-code validation: the typed chain that admits a speaker code.
//!
//! A speaker code is one or more ASCII letters, digits, `_` and `'`,
//! wherever it appears. Both parsers also read `+` and `-` inside a speaker
//! token (the grammar's `speaker` token and CLAN's `WHO` class), so a code
//! such as `S+1` or `S-1` parses and is then refused here as E307, by the
//! maintainer's rulings of 2026-12-03. `+` once joined speakers to give one
//! utterance to several, a use ruled nonsensical; CLAN CHECK rejects it in
//! any speaker code (its error 16). CLAN CHECK rejects `-` in the speaker of
//! a main tier (its error 18) and accepts it in a code only declared; Chatter
//! refuses it everywhere, so one alphabet holds at every site.
//! A model built by hand or read from JSON is held to the same class, so it
//! never writes a code this validator would refuse. Where it names the speaker of a main tier (`*CHI:`) it is also at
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

/// The character rule's refusal of one character: anything outside the
/// speaker class (ASCII letters, digits, `_`, `'`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("contains invalid character '{character}'. Speaker IDs are ASCII letters, digits, _ or '")]
pub struct ReservedSpeakerCharacter {
    /// The first refused character.
    pub character: char,
}

/// Why a code is not a speaker spelling: it is empty, or it has a character
/// outside the speaker class.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum UnspellableSpeaker {
    /// The code has no characters.
    #[error("is empty")]
    Empty,
    /// The code has a character outside the speaker class.
    #[error(transparent)]
    ReservedCharacter(#[from] ReservedSpeakerCharacter),
}

/// Whether `c` is in the speaker class: the grammar's `speaker` token
/// `[A-Za-z0-9_'+-]` without `+` and `-`, which the parsers read and this
/// rule refuses (see the module documentation).
const fn is_speaker_character(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '\'')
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
    Unspellable(#[from] UnspellableSpeaker),
    /// The code is well spelled but too long for a main tier.
    #[error(transparent)]
    TooLong(#[from] SpeakerTooLongForAMainTier),
}

/// A speaker code that meets the character rule: one or more characters of
/// the speaker class. This is all a code declared in a header must meet.
///
/// Only [`SpeakerSpelling::admit`] makes one. It compares and hashes as its
/// code, so a declared participant and a main tier's speaker
/// ([`MainTierSpeaker::spelling`]) key one map.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SpeakerSpelling(SpeakerCode);

impl SpeakerSpelling {
    /// Admit `code` by the character rule: nonempty, every character in the
    /// speaker class.
    ///
    /// # Errors
    /// [`UnspellableSpeaker::Empty`] for an empty code;
    /// [`UnspellableSpeaker::ReservedCharacter`] naming the first character
    /// outside the class.
    pub fn admit(code: SpeakerCode) -> Result<Self, UnspellableSpeaker> {
        if code.as_str().is_empty() {
            return Err(UnspellableSpeaker::Empty);
        }
        match code.as_str().chars().find(|&c| !is_speaker_character(c)) {
            Some(character) => Err(ReservedSpeakerCharacter { character }.into()),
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
/// Only [`SpeakerSpelling::on_main_tier`] makes one. It compares and hashes
/// as its code.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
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

    /// The character-rule proof this speaker carries: what a code declared
    /// in `@Participants` or `@ID` is admitted as, so a main tier's speaker
    /// compares with a declared participant without admitting either again.
    #[must_use]
    pub const fn spelling(&self) -> &SpeakerSpelling {
        &self.0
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Guards: The character rule admits exactly the speaker class (the
    ///   parsers' class without `+` and `-`) and refuses an empty code and the first
    ///   character outside it, `+` and `-` included.
    /// Kind: boundary
    /// Not a type: The raw code arrives as text from JSON, builders and flags;
    ///   which characters the class holds is the grammar's choice narrowed by
    ///   a ruling, an external fact a type can only restate, so the
    ///   admission's verdicts on real spellings are the evidence.
    /// State: none
    /// Concurrency: none
    #[test]
    fn character_rule_is_the_speaker_class() {
        let admit = |code: &str| SpeakerSpelling::admit(SpeakerCode::new(code));
        for legal in ["CHI", "Mot_2", "A'B", "lowercase", "9"] {
            assert!(admit(legal).is_ok(), "{legal}");
        }
        assert_eq!(admit(""), Err(UnspellableSpeaker::Empty));
        for (code, character) in [
            ("C@I", '@'),
            ("A:B", ':'),
            ("A B", ' '),
            ("Ché", 'é'),
            ("a.b", '.'),
            ("M+F", '+'),
            ("CH-I", '-'),
        ] {
            assert_eq!(
                admit(code),
                Err(UnspellableSpeaker::ReservedCharacter(
                    ReservedSpeakerCharacter { character }
                )),
                "{code}"
            );
        }
    }
}
