//! On request: every bare-`@s` word of a transcript, read under the
//! transcriber's `@Languages` order and under the order its words support.
//!
//! A bare `@s` means "the other of the first two declared codes", so a
//! reorder changes what each such word is in. The order comparison
//! ([`super::orders`]) counts those words; this reading lists them, one by
//! one, for a person deciding an order: the word, where it is, the
//! utterance's language and the word's under both orders, and what the
//! detector read. It reuses the comparison whole (the same detection per
//! word, the same judgement, the same proposal), so the list and the counts
//! cannot disagree.

use serde::Serialize;
use talkbank_model::ShortcutScope;
use talkbank_transform::language_vetting::{MainTierLine, SourceDigest};

use super::detector::{Confidence, DetectorFamily};
use super::findings::{FileAbstention, ReadingAbstention};
use super::orders::{HeaderOrder, OrderProposal, ReadInputs, WordUnderOrder};
use super::plan::Detected;
use super::policy::Detection;
use super::runs::{Declared, OrderInputs};

/// What the file's detector read one bare-`@s` word as, whatever it is
/// labelled with.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "reading", rename_all = "snake_case")]
pub enum WordDetection {
    /// The detector's best language among the declared ones.
    Read {
        /// The language.
        detected: Detected,
        /// Its confidence; a judgement needs check 3's bar (0.9).
        confidence: Confidence,
    },
    /// Not read.
    NotJudged {
        /// Why (most single words are too short).
        reason: ReadingAbstention,
    },
}

impl WordDetection {
    fn of(detection: &Detection) -> Self {
        match detection {
            Ok((detected, confidence)) => Self::Read {
                detected: detected.clone(),
                confidence: *confidence,
            },
            Err(reason) => Self::NotJudged { reason: *reason },
        }
    }
}

/// One bare-`@s` word.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ShortcutVerdict {
    /// Its utterance's main-tier line.
    pub line: MainTierLine,
    /// The word as the detector reads it.
    pub word: String,
    /// Where the bare `@s` sits: the word's own, or an enclosing span's.
    pub scope: ShortcutScope,
    /// What it is under the transcriber's order.
    pub transcriber: WordUnderOrder,
    /// What it is under the proposed order (the transcriber's, when that
    /// stands).
    pub proposed: WordUnderOrder,
    /// What the detector read.
    pub detector: WordDetection,
}

/// A transcript's bare-`@s` words, read.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ShortcutsRead {
    /// The order comparison's proposal.
    pub proposal: OrderProposal,
    /// The order each word's `proposed` reading is under: the proposed
    /// order, or the transcriber's when it stands.
    pub proposed: HeaderOrder,
    /// Every bare-`@s` word, in file order.
    pub items: Vec<ShortcutVerdict>,
}

/// The bare-`@s` words of one transcript.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum ShortcutReadings {
    /// The words were read.
    Read(Box<ShortcutsRead>),
    /// The declaration gives the detector fewer than two languages: there
    /// is no proposal and no word is read (check 1's abstention).
    Abstained(FileAbstention),
}

/// One file's bare-`@s` words, bound to the bytes judged: the `shortcuts`
/// evidence record.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ShortcutVetting {
    /// The transcript's path, for a person; never a lookup key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    /// The digest of the bytes judged.
    pub source: SourceDigest,
    /// The transcriber's `@Languages`, each code once.
    pub declared: Declared,
    /// The words.
    #[serde(flatten)]
    pub readings: ShortcutReadings,
}

/// Read every bare-`@s` word of one transcript.
pub(super) fn read_shortcuts(
    inputs: OrderInputs<'_>,
    source: SourceDigest,
    detectors: &dyn DetectorFamily,
) -> ShortcutVetting {
    let declared = inputs.declared.clone();
    let readings = match ReadInputs::of(inputs, detectors) {
        Ok(read) => {
            let (_, _, proposal) = read.assess();
            let transcriber = &read.orders.transcriber;
            let proposed = proposal.order_or(transcriber).clone();
            let items = read
                .words
                .iter()
                .map(|(word, detection)| ShortcutVerdict {
                    line: word.line,
                    word: word.text.as_str().to_owned(),
                    scope: word.scope,
                    transcriber: WordUnderOrder::of(&read.plan, word, detection, transcriber).0,
                    proposed: WordUnderOrder::of(&read.plan, word, detection, &proposed).0,
                    detector: WordDetection::of(detection),
                })
                .collect();
            ShortcutReadings::Read(Box::new(ShortcutsRead {
                proposal,
                proposed,
                items,
            }))
        }
        Err(abstention) => ShortcutReadings::Abstained(abstention),
    };
    ShortcutVetting {
        file: None,
        source,
        declared,
        readings,
    }
}
