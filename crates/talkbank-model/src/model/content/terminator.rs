//! Utterance terminator tokens.
//!
//! Terminators encode sentence-final punctuation and interruption/completion
//! state.
//!
//! # CHAT Format References
//!
//! - [Terminators](https://talkbank.org/0info/manuals/CHAT.html#Terminators)
//! - [CA Intonation](https://talkbank.org/0info/manuals/CHAT.html#CA_Intonation)

use super::WriteChat;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talkbank_derive::{SemanticEq, SpanShift};

/// End-of-utterance token variant.
///
/// # Standard Terminators
///
/// - `.` - Period (declarative)
/// - `?` - Question mark (interrogative)
/// - `!` - Exclamation (imperative/exclamatory)
///
/// # Interruption Terminators
///
/// - `+...` - Trailing off (incomplete thought)
/// - `+/.` - Interruption by another speaker
/// - `+//.` - Self-interruption
/// - `+/?` - Interrupted question
/// - `+//?` - Self-interrupted question
/// - `+!?` - Broken off question
///
/// # CHAT Format Examples
///
/// ```text
/// *CHI: I want that .         Standard declarative
/// *MOT: what do you want ?    Question
/// *CHI: look at this !        Exclamation
/// *CHI: I was going to +...   Trailing off
/// *MOT: did you +/.          Interrupted by CHI
/// *CHI: yes I did .          Next speaker's utterance
/// *CHI: um the +//.          Self-interruption
/// *CHI: the dog .            Next utterance
/// ```
///
/// # References
///
/// - [Terminators](https://talkbank.org/0info/manuals/CHAT.html#Terminators)
/// - [Interruption Terminator](https://talkbank.org/0info/manuals/CHAT.html#Interruption_Terminator)
/// - [CA Intonation](https://talkbank.org/0info/manuals/CHAT.html#CA_Intonation)
#[derive(
    Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift,
)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Terminator {
    /// Period `.` - declarative statement
    /// Reference: <https://talkbank.org/0info/manuals/CHAT.html#Period_Terminator>
    Period {
        #[serde(skip, default = "crate::Location::unlocated")]
        #[schemars(skip)]
        #[semantic_eq(skip)]
        /// Source span for error reporting.
        location: crate::Location,
    },
    /// Question mark `?` - interrogative
    /// Reference: <https://talkbank.org/0info/manuals/CHAT.html#QuestionMark_Terminator>
    Question {
        #[serde(skip, default = "crate::Location::unlocated")]
        #[schemars(skip)]
        #[semantic_eq(skip)]
        /// Source span for error reporting.
        location: crate::Location,
    },
    /// Exclamation `!` - imperative/exclamatory
    /// Reference: <https://talkbank.org/0info/manuals/CHAT.html#ExclamationMark_Terminator>
    Exclamation {
        #[serde(skip, default = "crate::Location::unlocated")]
        #[schemars(skip)]
        #[semantic_eq(skip)]
        /// Source span for error reporting.
        location: crate::Location,
    },
    /// +... - trailing off (incomplete utterance)
    /// Reference: <https://talkbank.org/0info/manuals/CHAT.html#TrailingOff_Terminator>
    TrailingOff {
        #[serde(skip, default = "crate::Location::unlocated")]
        #[schemars(skip)]
        #[semantic_eq(skip)]
        /// Source span for error reporting.
        location: crate::Location,
    },
    /// +/. - interruption (interrupted by another speaker)
    /// Reference: <https://talkbank.org/0info/manuals/CHAT.html#Interruption_Terminator>
    Interruption {
        #[serde(skip, default = "crate::Location::unlocated")]
        #[schemars(skip)]
        #[semantic_eq(skip)]
        /// Source span for error reporting.
        location: crate::Location,
    },
    /// +//. - self-interruption
    /// Reference: <https://talkbank.org/0info/manuals/CHAT.html#Self_Interruption_Terminator>
    SelfInterruption {
        #[serde(skip, default = "crate::Location::unlocated")]
        #[schemars(skip)]
        #[semantic_eq(skip)]
        /// Source span for error reporting.
        location: crate::Location,
    },
    /// +/? - interrupted question
    /// Reference: <https://talkbank.org/0info/manuals/CHAT.html#Interrupted_Question_Terminator>
    InterruptedQuestion {
        #[serde(skip, default = "crate::Location::unlocated")]
        #[schemars(skip)]
        #[semantic_eq(skip)]
        /// Source span for error reporting.
        location: crate::Location,
    },
    /// +!? - broken-off question
    /// Reference: <https://talkbank.org/0info/manuals/CHAT.html#BrokenQuestion_Terminator>
    BrokenQuestion {
        #[serde(skip, default = "crate::Location::unlocated")]
        #[schemars(skip)]
        #[semantic_eq(skip)]
        /// Source span for error reporting.
        location: crate::Location,
    },
    /// +"/. - SUTNL - quoted utterance, next line (quote-slash-period)
    /// Reference: <https://talkbank.org/0info/manuals/CHAT.html#QuotedNewLine_Terminator>
    #[serde(rename = "quoted_new_line")]
    QuotedNewLine {
        #[serde(skip, default = "crate::Location::unlocated")]
        #[schemars(skip)]
        #[semantic_eq(skip)]
        /// Source span for error reporting.
        location: crate::Location,
    },
    /// +". - SUTQP - quoted utterance with period (quote-period, no slash)
    /// Reference: <https://talkbank.org/0info/manuals/CHAT.html#QuotedPeriod_Terminator>
    #[serde(rename = "quoted_period_simple")]
    QuotedPeriodSimple {
        #[serde(skip, default = "crate::Location::unlocated")]
        #[schemars(skip)]
        #[semantic_eq(skip)]
        /// Source span for error reporting.
        location: crate::Location,
    },
    /// +//? - self-interrupted question
    /// Reference: <https://talkbank.org/0info/manuals/CHAT.html#SelfInterruptedQuestion_Terminator>
    #[serde(rename = "self_interrupted_question")]
    SelfInterruptedQuestion {
        #[serde(skip, default = "crate::Location::unlocated")]
        #[schemars(skip)]
        #[semantic_eq(skip)]
        /// Source span for error reporting.
        location: crate::Location,
    },
    /// +..? - trailing off question
    /// Reference: <https://talkbank.org/0info/manuals/CHAT.html#TrailingOffQuestion_Terminator>
    #[serde(rename = "trailing_off_question")]
    TrailingOffQuestion {
        #[serde(skip, default = "crate::Location::unlocated")]
        #[schemars(skip)]
        #[semantic_eq(skip)]
        /// Source span for error reporting.
        location: crate::Location,
    },
    /// +. - break for coding
    /// Reference: <https://talkbank.org/0info/manuals/CHAT.html#BreakForCoding>
    #[serde(rename = "break_for_coding")]
    BreakForCoding {
        #[serde(skip, default = "crate::Location::unlocated")]
        #[schemars(skip)]
        #[semantic_eq(skip)]
        /// Source span for error reporting.
        location: crate::Location,
    },
}

// NOTE: CA-prosody arrows (⇗ ↗ → ↘ ⇘) and CA TCU markers (≋ +≋ ≈ +≈) are
// modeled as ``Separator`` variants, not as ``Terminator`` variants. The
// grammar dispatches them to ``non_colon_separator``; the parser builds
// ``Separator::Level``, ``Separator::RisingToMid``, etc. CHECK accepts
// them anywhere on the main tier; they are NOT utterance-final tokens.
// The previous ``Terminator::Ca*`` variants were the bug behind BUG-009
// (the morphotag pipeline propagated ⇗↗→↘⇘ into ``%mor`` because they
// were typed as terminators); they were retired once the parser was
// fixed to dispatch them as separators.

// Exact lookup, bounded suffix selection and writing share the spelling table.
// The two groups also own the token class used by the main and flow tiers.
macro_rules! terminator_spellings {
    (
        bare { $( $bare_variant:ident => $bare:literal ),+ $(,)? }
        compound { $( $compound_variant:ident => $compound:literal ),+ $(,)? }
    ) => {
        const _: () = { $(assert!($bare.len() == 1);)+ };

        impl Terminator {
            const MAX_CHAT_SPELLING_BYTES: usize = {
                let mut longest = 1;
                $(if $compound.len() > longest {
                    longest = $compound.len();
                })+
                longest
            };

            /// Parse the exact CHAT spelling at the supplied location.
            ///
            /// Each accepted spelling is the one [`WriteChat`] emits.
            pub fn try_from_chat_str(location: impl Into<crate::Location>, s: &str) -> Option<Self> {
                let location = location.into();
                match s {
                    $($bare => Some(Self::$bare_variant { location }),)+
                    $($compound => Some(Self::$compound_variant { location }),)+
                    _ => None,
                }
            }

            /// This terminator's spacing rule.
            #[must_use]
            pub const fn spacing(&self) -> TerminatorSpacing {
                match self {
                    $(Self::$bare_variant { .. })|+ => TerminatorSpacing::MayTouchWord,
                    $(Self::$compound_variant { .. })|+ => TerminatorSpacing::NeedsSpaceBeforeIt,
                }
            }

            /// Detect a bare terminator byte in a flow-tier token.
            pub(crate) fn contains_bare_marker(text: &str) -> bool {
                const BYTES: &[u8] = &[$($bare.as_bytes()[0]),+];
                text.as_bytes().iter().any(|byte| BYTES.contains(byte))
            }
        }

        impl WriteChat for Terminator {
            fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
                match self {
                    $(Self::$bare_variant { .. } => w.write_char(char::from($bare.as_bytes()[0])),)+
                    $(Self::$compound_variant { .. } => w.write_str($compound),)+
                }
            }
        }
    };
}

terminator_spellings! {
    bare {
        Period => ".",
        Question => "?",
        Exclamation => "!",
    }
    compound {
        TrailingOff => "+...",
        Interruption => "+/.",
        SelfInterruption => "+//.",
        InterruptedQuestion => "+/?",
        BrokenQuestion => "+!?",
        QuotedNewLine => "+\"/.",
        QuotedPeriodSimple => "+\".",
        SelfInterruptedQuestion => "+//?",
        TrailingOffQuestion => "+..?",
        BreakForCoding => "+.",
    }
}

impl Terminator {
    /// Whether the given string is a recognized CHAT utterance terminator.
    ///
    /// Thin helper over [`Terminator::try_from_chat_str`] for the common
    /// callsite pattern "does this string terminate an utterance?".
    /// Returns `false` for content punctuation (`,`, `;`, `:`, etc.).
    #[must_use]
    pub fn is_chat_terminator(s: &str) -> bool {
        Self::try_from_chat_str(crate::Location::Unlocated, s).is_some()
    }

    /// Read the longest terminator suffix and the text that precedes it.
    ///
    /// The shared spelling table bounds the search. Only the final few bytes
    /// can start an accepted token, and UTF-8 continuation bytes are skipped.
    #[must_use]
    pub fn ending(text: &str) -> Option<(&str, Self)> {
        let earliest = text.len().saturating_sub(Self::MAX_CHAT_SPELLING_BYTES);
        (earliest..text.len()).find_map(|at| {
            let (before, suffix) = text.split_at_checked(at)?;
            Self::try_from_chat_str(crate::Location::Unlocated, suffix)
                .map(|terminator| (before, terminator))
        })
    }

    /// Returns the source location of this terminator.
    #[must_use]
    pub const fn location(&self) -> crate::Location {
        match self {
            Self::Period { location }
            | Self::Question { location }
            | Self::Exclamation { location }
            | Self::TrailingOff { location }
            | Self::Interruption { location }
            | Self::SelfInterruption { location }
            | Self::InterruptedQuestion { location }
            | Self::BrokenQuestion { location }
            | Self::QuotedNewLine { location }
            | Self::QuotedPeriodSimple { location }
            | Self::SelfInterruptedQuestion { location }
            | Self::TrailingOffQuestion { location }
            | Self::BreakForCoding { location } => *location,
        }
    }
}

/// Whether a terminator may be written directly after the word before it.
///
/// Ruled 2026-11-18: missing whitespace where CHAT separates tokens is an
/// error, so a terminator spelled with a leading `+` needs a space before it
/// (`tower+/.` also reads as a compound part). The plain `.`, `?` and `!`
/// may touch the word (`hi.`), a long-standing convention.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TerminatorSpacing {
    /// `.`, `?`, `!`: may touch the word.
    MayTouchWord,
    /// Every `+` terminator: needs whitespace before it (E776).
    NeedsSpaceBeforeIt,
}

impl std::fmt::Display for Terminator {
    /// Formats the exact CHAT token for the current terminator variant.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.write_chat(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Guards: Exact terminator lookup refuses content punctuation, CA markers,
    ///   plain words, and incomplete compound spellings.
    /// Kind: boundary
    /// Not a type: The closed table binds tokens to variants and writers after
    ///   admission. Raw external punctuation and words still need classification.
    /// State: none
    /// Concurrency: each lookup consumes only the local input value.
    #[test]
    fn exact_lookup_refuses_tokens_outside_the_terminator_vocabulary() {
        for spelling in [
            ",",
            ";",
            ":",
            "-",
            "\"",
            "'",
            "(",
            ")",
            "[",
            "]",
            "„",
            "‡",
            "&",
            "%",
            "hello",
            "",
            "...",
            "+not_a_term",
            "⇗",
            "↗",
            "→",
            "↘",
            "⇘",
            "≈",
            "≋",
            "+≈",
            "+≋",
        ] {
            assert!(
                Terminator::try_from_chat_str(crate::Location::Unlocated, spelling).is_none(),
                "{spelling:?} is outside the terminator vocabulary"
            );
        }
    }

    /// Whitespace does not accidentally match.
    /// Guards: Padded period markers are refused by exact lookup.
    /// Kind: policy
    /// Not a type: The closed generated Terminator vocabulary owns exact marker lookup and
    ///   rendering. Trimming is an explicit caller choice and exact admission must preserve that
    ///   distinction.
    /// State: none
    /// Concurrency: none
    #[test]
    fn trailing_whitespace_not_accepted() {
        // Callers must trim before calling; this ensures we don't accept
        // `". "` (with trailing space) as a terminator silently.
        assert!(Terminator::try_from_chat_str(crate::Location::Unlocated, ". ").is_none());
        assert!(Terminator::try_from_chat_str(crate::Location::Unlocated, " .").is_none());
    }
}
