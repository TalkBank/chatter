//! Phon tier admission and validation shared by both parser backends.
//!
//! # The admission order is the type graph
//!
//! The specification evaluates each companion tier in this order: the source
//! words (rule 4.1), then source presence (1.5, 2.6, 3.7), then a pause
//! inside a phonetic group (1.6, 2.7, 3.8), then, on `%phoaln` alone, the
//! pause positions of `%mod` and `%pho` (2.8), then grammar (1.1, 2.1, 3.1),
//! then the rest; exactly one of the steps before the rest stops the tier.
//! Each step is a consuming transition in the [`sources`] module, whose chain
//! types are private to it:
//!
//! ```text
//! SourceEvidence --admit_source_words--> WordedEvidence --require--> PresentSource
//!     PresentSource --admit_groups--> GroupSafeSource
//!     (%phoaln) GroupSafeSource x2 --PauseAlignedSources::admit--> PauseAlignedSources
//!     PhonTierInput --grammar(GroupSafeSource)--> (parsed tier, GrammaticalSource)
//!         GrammaticalSource --admit_words(PhonBindingTrust)--> ReconstructionSource
//!     PhonTierInput --grammar(PauseAlignedSources)--> (parsed tier, GrammaticalSources)
//!         GrammaticalSources --admit_words(PhonBindingTrust)--> AlignmentSources
//! ```
//!
//! This module never holds a companion tier itself. It receives each one as
//! the chain's input ([`sources::CompanionInput`]), whose tier is private to
//! the chain, and reaches the parsed tier only through the chain's steps, so
//! it cannot reorder or skip one. Which source tiers a companion reads is
//! not restated here either, nor which `DependentTier` variant is which
//! companion: both are the companion's row in the relation table
//! (`model/dependent_tier/phon/identity.rs`).
//!
//! A companion body the section grammar refused arrives as
//! [`RefusedPhonTier`], carrying its typed reason from the parser. Its grammar
//! diagnostic is minted only on the grammar step, after presence and group
//! pause, and names its rule number. Nothing else reports it: this edge is
//! the one owner of the companion's stopping diagnostic.
//!
//! A source word that D8 does not accept is the SOURCE tier's failure (rule
//! 4.1 when the utterance holds a companion, D8 alone when it does not). It is reported once per refused word, by the source
//! ([`JudgedSources::report_source_words`]), and it stops every companion
//! built from that source ([`CompanionStop::SourceRefused`]): no rule of
//! sections 1 to 3 runs on them, so the word is reported once, by its own
//! rule. A source retained as unparsed text stops its companions the same
//! way; its parse diagnostic is its report.
//!
//! # Withheld trust
//!
//! When parse health does not vouch for binding a companion to its sources
//! (a tier was recovered, or the utterance's parse provenance is unknown),
//! the rules that compare the companion with its source words are not run.
//! That is said out loud, by one warning per companion, for all four kinds
//! and by one predicate ([`PhonAnalysis::withheld`]): the companion and
//! every source tier it names are parsed. Parse health is asked once per
//! companion ([`PhonAnalysis::enter`]); its answer names the recovered tiers
//! of the binding, and the warning names and marks exactly those. The
//! warning is a finding of the admission like any rule diagnostic. It is
//! never read back from a cache.
//!
//! # One admission, two readers
//!
//! [`PhonAdmission`] admits every companion of an utterance exactly once
//! and hands each result to both of its readers: the findings, and the
//! recorded binding outcome of the first companion of each kind.
//!
//! - [`PhonAdmission::validate`] reports the findings and records nothing.
//! - [`PhonAdmission::record`] records the outcomes and builds no
//!   diagnostic, because nobody reads one and an outcome holds none: a
//!   count mismatch is recorded as its two counts.
//! - [`PhonAdmission::record_carrying`] does both, returning the findings as
//!   [`PhonFindings`] for the validation that follows in the same call.
//!
//! Specification: <https://github.com/speechmetrics/phon-chat-tiers/tree/c9fc896612fe251e4b147e32e1a8c97904335f83>

mod content;
mod sources;
#[cfg(test)]
mod tests;
mod timing;

use std::fmt;

use crate::alignment::{
    Ordinal, PhonAlignmentOutcome, PhonAlignmentOutcomes, PhonBinding, unknown_alignment_warning,
};
use crate::generated::phon_tier_labels::PhonTierKind;
use crate::model::dependent_tier::{
    BoundRelation, PhoalnRelation, PhoalnTier, PhointGroup, PhointRelation, PhointTier,
    PhonPauseRef, PhonRelation, PhonRule, PhonSources, RefusedPhonTier, SylRelation, SylTier,
    SylWordError, SylWordRef, SylWordText, WithWords, WordAlignment, is_one_phone_or_pause,
};
use crate::model::{
    NonEmptyVec, ParseHealthState, PhoTierType, PhonBindingTrust, RecoveredPhonTier, RecoveredTier,
    Utterance, recovered_tiers_warning,
};
use crate::{ErrorCode, ErrorSink, Location, ParseError};
use sources::{
    AlignmentSources, CompanionInput, CompanionNeed, PhonTierInput, ReconstructionSource,
    admit_companion, admit_paired_companion,
};
pub(crate) use sources::{
    JudgedSources, JudgedTier, ObservedPhonTiers, PhonUnitCounts, Side, SourceInputs,
};
use timing::RecordInterval;

// ---------------------------------------------------------------------------
// Findings
// ---------------------------------------------------------------------------

/// Where the diagnostics of an admission go.
///
/// Every diagnostic is offered as a closure, so a reader that wants none
/// ([`Unread`]) costs no formatting: the alignment computation behind an
/// editor's inlay hints runs the admission for its outcomes alone.
trait Findings {
    /// Whether anyone reads these findings. A walk that exists only to
    /// state findings is not made when nobody does.
    const READ: bool;

    /// Report one finding.
    fn find(&mut self, finding: impl FnOnce() -> ParseError);

    /// Keep a finding back, in `held`, until a verdict that is ordered
    /// before it is known. A walk that finds per-word mismatches before it
    /// can know its count uses this to report the count first.
    fn hold(&mut self, held: &mut Vec<ParseError>, finding: impl FnOnce() -> ParseError) {
        if Self::READ {
            held.push(finding());
        }
    }

    /// Report every held finding, in the order it was held.
    fn release(&mut self, held: Vec<ParseError>);
}

/// Findings that are reported to an error sink.
struct Reported<'e, E>(&'e E);

impl<E: ErrorSink> Findings for Reported<'_, E> {
    const READ: bool = true;

    fn find(&mut self, finding: impl FnOnce() -> ParseError) {
        self.0.report(finding());
    }

    fn release(&mut self, held: Vec<ParseError>) {
        self.0.report_all(held);
    }
}

/// A private, exclusively borrowed buffer retained for file validation.
impl Findings for Vec<ParseError> {
    const READ: bool = true;

    fn find(&mut self, finding: impl FnOnce() -> ParseError) {
        self.push(finding());
    }

    fn release(&mut self, held: Vec<ParseError>) {
        self.extend(held);
    }
}

/// Findings nobody reads: no diagnostic is built.
struct Unread;

impl Findings for Unread {
    const READ: bool = false;

    fn find(&mut self, _finding: impl FnOnce() -> ParseError) {}
    fn release(&mut self, _held: Vec<ParseError>) {}
}

/// Each item with the ordinal a message gives it.
fn numbered<T>(items: impl IntoIterator<Item = T>) -> impl Iterator<Item = (Ordinal, T)> {
    items
        .into_iter()
        .enumerate()
        .map(|(position, item)| (Ordinal::of(position), item))
}

// ---------------------------------------------------------------------------
// The stopping diagnostic
// ---------------------------------------------------------------------------

/// A refused companion tier, as far as its grammar failure needs it: the
/// relation it belongs to is erased, its diagnostic is not.
trait RefusedCompanion {
    /// The grammar-rule diagnostic of the parser's refusal.
    fn grammar_diagnostic(&self) -> ParseError;
}

impl<K: PhonRelation> RefusedCompanion for RefusedPhonTier<K> {
    fn grammar_diagnostic(&self) -> ParseError {
        Self::grammar_diagnostic(self)
    }
}

/// The one thing that stops a companion tier: a presence rule, a group-pause
/// rule, the pause-position rule of `%phoaln` or a grammar rule, in that
/// order of precedence.
///
/// A description, not a diagnostic: the message is formatted by
/// [`Self::diagnostic`] and only for a reader.
enum AdmissionFailure<'a> {
    /// A source tier the companion names is not in the utterance.
    SourceMissing {
        need: CompanionNeed,
        source: PhoTierType,
    },
    /// A phonetic group of a source tier holds a pause.
    GroupPause {
        need: CompanionNeed,
        source: PhoTierType,
        location: Location,
        /// The source word whose group holds the pause.
        word: Ordinal,
        pause: PhonPauseRef<'a>,
    },
    /// `%phoaln` only: a D5 slot holds a pause on one source tier and no
    /// pause on the other (rule 2.8).
    OneSidedPause {
        need: CompanionNeed,
        /// Which source tier's word at the slot is the pause, and where that
        /// tier is.
        pause_on: PauseSide,
        location: Location,
        /// The slot, which is the same word position on both tiers.
        slot: Ordinal,
        pause: PhonPauseRef<'a>,
        /// What the other source tier holds at the slot.
        opposite: NotPause,
    },
    /// The companion's body breaks its section grammar.
    Grammar(GrammarFailure<'a>),
}

/// Why a companion's admission stopped before its remaining rules.
enum CompanionStop<'a> {
    /// One of the companion's own rules stopped it, with that rule's
    /// diagnostic.
    Rule(AdmissionFailure<'a>),
    /// Rule 4.1: a source tier the companion is built from holds a word D8
    /// does not accept, or is retained as unparsed text. The source reports
    /// its own failure; the companion reports nothing and is not checked.
    SourceRefused,
}

impl<'a> From<AdmissionFailure<'a>> for CompanionStop<'a> {
    fn from(failure: AdmissionFailure<'a>) -> Self {
        Self::Rule(failure)
    }
}

/// The source tier that holds the pause of a one-sided pause. The other
/// tier follows from it, so a failure cannot name one tier twice.
#[derive(Clone, Copy)]
enum PauseSide {
    /// The pause is on `%mod`.
    Model,
    /// The pause is on `%pho`.
    Actual,
}

impl PauseSide {
    /// The tier with the pause, then the tier without it.
    const fn tiers(self) -> (PhoTierType, PhoTierType) {
        match self {
            Self::Model => (PhoTierType::Mod, PhoTierType::Pho),
            Self::Actual => (PhoTierType::Pho, PhoTierType::Mod),
        }
    }
}

/// What a source tier holds at a D5 slot when it is not a pause token: a
/// word, or nothing because the tier has ended. Rule 2.8 treats the two
/// alike, and a message names which.
#[derive(Clone, Copy)]
enum NotPause {
    /// A word that is not a pause token (a phonetic group among them).
    Word,
    /// The tier has no word at this slot.
    Missing,
}

/// Why a companion's body is not grammatical.
enum GrammarFailure<'a> {
    /// The parser refused the body, or the line it stands on.
    Refused(&'a dyn RefusedCompanion),
    /// The tier declares no word or group at all.
    EmptyBody(CompanionNeed),
    /// A syllabification word is not `phone:CODE` units and bare marks.
    SylWord {
        need: CompanionNeed,
        word: Ordinal,
        error: SylWordError,
    },
    /// A non-null alignment side is not one phone or one pause.
    AlignmentSide { need: CompanionNeed, side: &'a str },
}

impl AdmissionFailure<'_> {
    /// The diagnostic of this failure, naming its rule.
    fn diagnostic(self) -> ParseError {
        match self {
            Self::SourceMissing { need, source } => ParseError::at_location(
                ErrorCode::PhonSourceMissing,
                need.location,
                format!(
                    "{} requires {} in the same utterance ({})",
                    need.label(),
                    source.prefix(),
                    need.kind.presence_rule().citation()
                ),
            ),
            Self::GroupPause {
                need,
                source,
                location,
                word,
                pause,
            } => ParseError::at_location(
                ErrorCode::PhonGroupPause,
                location,
                format!(
                    "{} cannot use {} word {word}: its phonetic group contains pause '{}' ({})",
                    need.label(),
                    source.prefix(),
                    pause.as_str(),
                    need.kind.group_pause_rule().citation()
                ),
            ),
            Self::OneSidedPause {
                need,
                pause_on,
                location,
                slot,
                pause,
                opposite,
            } => {
                let (source, other) = pause_on.tiers();
                let holds = match opposite {
                    NotPause::Word => format!("{} word {slot} is not a pause", other.prefix()),
                    NotPause::Missing => format!("{} has no word {slot}", other.prefix()),
                };
                ParseError::at_location(
                    ErrorCode::PhoalnOneSidedPause,
                    location,
                    format!(
                        "{} cannot pair {} word {slot}, pause '{}': {holds} ({})",
                        need.label(),
                        source.prefix(),
                        pause.as_str(),
                        PhonRule::AlignmentPausePosition.citation()
                    ),
                )
            }
            Self::Grammar(failure) => failure.diagnostic(),
        }
    }
}

impl GrammarFailure<'_> {
    fn diagnostic(self) -> ParseError {
        let (code, need, message) = match self {
            Self::Refused(refused) => return refused.grammar_diagnostic(),
            // A body with no words is a declared tier the grammar cannot
            // match. Each section says so in its own words and code, both
            // read from the companion's row of the relation table.
            Self::EmptyBody(need) => {
                let (code, says) = need.kind.empty_body();
                (
                    code,
                    need,
                    format!(
                        "{} {says} ({})",
                        need.label(),
                        need.kind.grammar_rule().citation()
                    ),
                )
            }
            Self::SylWord { need, word, error } => (
                ErrorCode::SylUnitMalformed,
                need,
                format!(
                    "{} word {word}: {error} ({})",
                    need.label(),
                    need.kind.grammar_rule().citation()
                ),
            ),
            Self::AlignmentSide { need, side } => (
                ErrorCode::PhoalnPairMalformed,
                need,
                format!(
                    "{} side '{side}' is not one phone or a pause ({})",
                    need.label(),
                    citing_definition(need.kind.grammar_rule(), "D8")
                ),
            ),
        };
        ParseError::at_location(code, need.location, message)
    }
}

// ---------------------------------------------------------------------------
// Carried findings
// ---------------------------------------------------------------------------

/// Every Phon diagnostic of one utterance, as the admission that also
/// decided its alignment outcomes found them.
///
/// A proof that the admission ran, handed from the alignment computation to
/// the validation that follows it, so the same tiers are not admitted twice.
/// The alignment phase stores a row only for an utterance with findings.
/// The aligned document stays immutable until validation consumes the rows.
/// Findings stay out of the alignment cache.
/// This payload is not `Clone`, and reporting consumes it.
#[must_use = "carried Phon findings are the utterance's Phon diagnostics; report them"]
#[derive(Debug)]
pub(crate) struct PhonFindings(NonEmptyVec<ParseError>);

impl PhonFindings {
    /// Report the carried diagnostics, in the order the admission found them.
    pub(crate) fn report(self, errors: &impl ErrorSink) {
        errors.report_all(self.0.into_vec());
    }
}

// ---------------------------------------------------------------------------
// Analysis
// ---------------------------------------------------------------------------

/// A companion whose binding parse health does not vouch for, while the
/// companion and every source tier it names are parsed: the tiers are there
/// and their comparison is skipped.
///
/// A description, like [`AdmissionFailure`]: the warning is formatted only
/// for a reader.
struct Withheld {
    kind: PhonTierKind,
    companion: Location,
    cause: WithheldCause,
}

/// Why a binding's comparison was skipped. The two causes are different
/// facts and get different wording.
enum WithheldCause {
    /// The utterance's parse provenance is unknown, so nothing vouches for
    /// any tier of it.
    UnknownProvenance {
        /// The first source tier the companion names, marked beside it.
        first_source: Location,
    },
    /// These tiers of the binding were recovered from parse damage: the
    /// companion, a source, or several, each with where it is. At least
    /// one, by the type.
    Recovered(NonEmptyVec<RecoveredTier>),
}

impl Withheld {
    /// The skipped-alignment (or unknown-provenance) warning.
    ///
    /// The labels come from the companion's own source table, so the warning
    /// cannot name a tier the binding does not read; a recovered tier is
    /// named and marked itself, never its neighbour.
    fn warning(&self) -> ParseError {
        let sources = self.kind.sources();
        let name = format!("{}\u{2194}{sources}", self.kind.prefix());
        match &self.cause {
            WithheldCause::UnknownProvenance { first_source } => {
                let noun = match sources {
                    PhonSources::One(_) => "tier",
                    PhonSources::ModelAndActual => "tiers",
                };
                unknown_alignment_warning(
                    &name,
                    &format!("{} tier", self.kind.prefix()),
                    self.companion,
                    &format!("{sources} {noun}"),
                    Some(*first_source),
                )
            }
            WithheldCause::Recovered(recovered) => {
                recovered_tiers_warning(&name, self.companion, recovered)
            }
        }
    }
}

/// The utterance-wide facts every companion's admission reads: the first
/// source tier of each kind, and the parse health asked once.
struct PhonAnalysis<'b, 'a> {
    health: ParseHealthState,
    sources: &'b SourceInputs<'a, WithWords>,
}

impl PhonAnalysis<'_, '_> {
    /// Whether parse health vouches for binding this companion to its
    /// sources. This is the ONE question asked of parse health per
    /// companion; the answer is handed to every step that needs it.
    fn trust<K: PhonRelation>(&self, _companion: PhonTierInput<'_, K>) -> PhonBindingTrust {
        self.health.phon_binding_trust(K::KIND)
    }

    /// Whether this companion's comparison with its sources is skipped for
    /// want of trust, and the description of that if so.
    ///
    /// One predicate for all four kinds: the companion is a parsed tier,
    /// every source tier its kind names is a parsed tier, and parse health
    /// does not vouch for the binding. A refused companion, a missing source
    /// and a source retained as text are not skipped: each has its own
    /// diagnostic and its own outcome.
    fn withheld<K: PhonRelation>(
        &self,
        input: PhonTierInput<'_, K>,
        trust: &PhonBindingTrust,
    ) -> Option<Withheld> {
        let companion = input.parsed_location()?;
        let sources = K::KIND.sources();
        // Where each named source is, if every one of them is parsed.
        let source_location = |source| self.sources.parsed_location(source);
        let cause = match trust {
            PhonBindingTrust::Vouched => return None,
            PhonBindingTrust::UnknownProvenance => {
                let first_source = source_location(sources.first())?;
                if !sources.all(|source| source_location(source).is_some()) {
                    return None;
                }
                WithheldCause::UnknownProvenance { first_source }
            }
            PhonBindingTrust::Recovered(recovered) => {
                if !sources.all(|source| source_location(source).is_some()) {
                    return None;
                }
                // Each recovered tier is located by its own identity.
                let located = |tier: &RecoveredPhonTier| {
                    let location = match tier {
                        RecoveredPhonTier::Companion(_) => companion,
                        RecoveredPhonTier::Source(source) => source_location(*source)?,
                    };
                    Some(RecoveredTier {
                        label: format!("{} tier", tier.prefix()),
                        location,
                    })
                };
                let first = located(recovered.first())?;
                let rest = recovered
                    .iter()
                    .skip(1)
                    .map(located)
                    .collect::<Option<Vec<_>>>()?;
                WithheldCause::Recovered(NonEmptyVec::new(first, rest))
            }
        };
        Some(Withheld {
            kind: K::KIND,
            companion,
            cause,
        })
    }

    /// Admit a syllabification companion: rule 1.5, then 1.6, then 1.1.
    ///
    /// `F` is the reader of the findings. When nobody reads them the words
    /// are only checked against rule 1.1 and counted; their tokens, which
    /// exist to state rules 1.2 and 1.3, are not built.
    fn syllables<'s, R: SylRelation, F: Findings>(
        &'s self,
        input: PhonTierInput<'s, R>,
        trust: &PhonBindingTrust,
    ) -> Result<AdmittedSyllables<'s, R>, CompanionStop<'s>>
    where
        R::Sources: Side,
    {
        let ((need, words), source) = admit_companion(
            self.sources,
            input,
            trust,
            |_tier: &'s SylTier<R>, words: &'s NonEmptyVec<SylWordText>, need| {
                let refused = |word, error| GrammarFailure::SylWord { need, word, error };
                let words = if F::READ {
                    SylWords::Tokenized(
                        numbered(words)
                            .map(|(word, text)| {
                                SylWordRef::new(text).map_err(|error| refused(word, error))
                            })
                            .collect::<Result<Vec<_>, _>>()?,
                    )
                } else {
                    for (word, text) in numbered(words) {
                        SylWordRef::check(text).map_err(|error| refused(word, error))?;
                    }
                    SylWords::Counted(words.len())
                };
                Ok((need, words))
            },
        )?;
        Ok(AdmittedSyllables {
            location: need.location,
            words,
            source,
        })
    }

    /// Admit `%phoaln`: rule 2.6 for both sources, then 2.7 for both, then
    /// 2.8, then 2.1.
    fn alignment<'s, F: Findings>(
        &'s self,
        input: PhonTierInput<'s, PhoalnRelation>,
        trust: &PhonBindingTrust,
    ) -> Result<AdmittedAlignment<'s>, CompanionStop<'s>> {
        let ((location, grammar), sources) = admit_paired_companion(
            self.sources,
            input,
            trust,
            |tier: &'s PhoalnTier, words: &'s NonEmptyVec<WordAlignment>, need| {
                AlignmentGrammar::check::<F>(words, need).map(|grammar| (tier.location, grammar))
            },
        )?;
        Ok(AdmittedAlignment {
            location,
            grammar,
            sources,
        })
    }

    /// Admit `%phoint`: rule 3.7, then 3.8, then 3.1.
    fn intervals<'s>(
        &'s self,
        input: PhonTierInput<'s, PhointRelation>,
        record: Option<RecordInterval<'s>>,
        trust: &PhonBindingTrust,
    ) -> Result<AdmittedIntervals<'s>, CompanionStop<'s>> {
        // A group is never empty, and its texts are admitted tokens: their
        // types say so. The grammar step has nothing more to judge.
        let ((location, groups), source) = admit_companion(
            self.sources,
            input,
            trust,
            |tier: &'s PhointTier, groups: &'s NonEmptyVec<PhointGroup>, _need| {
                Ok((tier.location, groups))
            },
        )?;
        Ok(AdmittedIntervals {
            location,
            groups,
            source,
            record,
        })
    }
}

/// The words of an admitted syllabification tier, as much of them as the
/// reader of the findings needs.
enum SylWords<'a> {
    /// Every word, tokenized: what rules 1.2 and 1.3 are stated from.
    Tokenized(Vec<SylWordRef<'a>>),
    /// Every word passed rule 1.1 and nobody reads the other rules, so only
    /// their number is kept.
    Counted(usize),
}

impl SylWords<'_> {
    const fn len(&self) -> usize {
        match self {
            Self::Tokenized(words) => words.len(),
            Self::Counted(count) => *count,
        }
    }
}

/// A syllabification companion past presence, group pause and grammar, for
/// the relationship `R`: its tokenized words and what its source can supply.
struct AdmittedSyllables<'a, R: SylRelation> {
    location: Location,
    words: SylWords<'a>,
    source: ReconstructionSource<'a, R::Sources>,
}

/// `%phoaln` past presence, group pause, pause positions and grammar: its
/// words, at least one, and what its two sources can supply.
struct AdmittedAlignment<'a> {
    location: Location,
    grammar: AlignmentGrammar<'a>,
    sources: AlignmentSources<'a>,
}

/// Checked rule 2.1 sides and their pending rule 2.2 witnesses.
/// Only a complete grammar walk can release its observed null pairs.
struct AlignmentGrammar<'a> {
    words: &'a NonEmptyVec<WordAlignment>,
    null_pairs: Vec<Ordinal>,
}

impl<'a> AlignmentGrammar<'a> {
    fn check<F: Findings>(
        words: &'a NonEmptyVec<WordAlignment>,
        need: CompanionNeed,
    ) -> Result<Self, GrammarFailure<'a>> {
        use crate::model::dependent_tier::{AlignmentPair, AlignmentSegment};

        let check = |segment: &'a AlignmentSegment| {
            let side = segment.as_str();
            if is_one_phone_or_pause(side) {
                Ok(())
            } else {
                Err(GrammarFailure::AlignmentSide { need, side })
            }
        };
        let mut null_pairs = Vec::new();
        for (ordinal, word) in numbered(words) {
            let mut has_null_pair = false;
            for pair in &word.pairs {
                match pair {
                    AlignmentPair::Correspondence { source, target } => {
                        check(source)?;
                        check(target)?;
                    }
                    AlignmentPair::Insertion { target } => check(target)?,
                    AlignmentPair::Deletion { source } => check(source)?,
                    AlignmentPair::NullPair => has_null_pair = true,
                }
            }
            if F::READ && has_null_pair {
                null_pairs.push(ordinal);
            }
        }
        Ok(Self { words, null_pairs })
    }
}

/// `%phoint` past presence, group pause and grammar: its groups, at least
/// one, and what `%pho` can supply.
struct AdmittedIntervals<'a> {
    location: Location,
    groups: &'a NonEmptyVec<PhointGroup>,
    source: ReconstructionSource<'a, <PhointRelation as BoundRelation>::Sources>,
    /// The record interval of the utterance, when its main line ends with a
    /// usable bullet (rule 3.5).
    record: Option<RecordInterval<'a>>,
}

// ---------------------------------------------------------------------------
// Settling one companion
// ---------------------------------------------------------------------------

/// An admitted companion, on its way to its findings.
trait Admitted: Sized {
    /// Report every content, count, reconstruction and timing rule this
    /// companion breaks.
    fn report(self, findings: &mut impl Findings);
}

/// An admitted companion whose relationship the alignment set records.
trait Bound: Admitted {
    /// What an aligned outcome of this relationship holds.
    type Bindings: PhonBinding;
    /// Report the same rules as [`Admitted::report`] and build the outcome,
    /// from one pass over the companion.
    fn conclude(self, findings: &mut impl Findings) -> PhonAlignmentOutcome<Self::Bindings>;
}

/// Report what one companion's admission established: its rules, or the one
/// diagnostic that stopped it, or nothing when its source stopped it.
fn report_admission<A: Admitted>(
    admission: Result<A, CompanionStop<'_>>,
    findings: &mut impl Findings,
) {
    match admission {
        Ok(admitted) => admitted.report(findings),
        Err(CompanionStop::Rule(failure)) => findings.find(|| failure.diagnostic()),
        Err(CompanionStop::SourceRefused) => {}
    }
}

/// The withheld-trust warning to keep for a companion: none when rule 4.1
/// stopped it, since then no comparison was ever in question.
fn keep_withheld<A>(
    withheld: Option<Withheld>,
    admission: &Result<A, CompanionStop<'_>>,
) -> Option<Withheld> {
    match admission {
        Err(CompanionStop::SourceRefused) => None,
        Ok(_) | Err(CompanionStop::Rule(_)) => withheld,
    }
}

/// Settle a companion whose relationship is not recorded (or not by this
/// tier): its findings, and its withheld warning kept for the end of the run.
fn settle<A: Admitted>(
    withheld: Option<Withheld>,
    admission: Result<A, CompanionStop<'_>>,
    findings: &mut impl Findings,
    skipped: &mut Vec<Withheld>,
) {
    skipped.extend(keep_withheld(withheld, &admission));
    report_admission(admission, findings);
}

/// Settle a companion whose relationship is recorded: the same findings as
/// [`settle`], and, when this is the first companion of its kind and there
/// is a recording to fill, the relationship's outcome from the same pass.
fn settle_bound<A: Bound>(
    withheld: Option<Withheld>,
    admission: Result<A, CompanionStop<'_>>,
    slot: Option<&mut Option<PhonAlignmentOutcome<A::Bindings>>>,
    findings: &mut impl Findings,
    skipped: &mut Vec<Withheld>,
) {
    // Nothing to record, or an earlier companion of the kind already
    // decided the outcome.
    let Some(vacant) = slot.filter(|slot| slot.is_none()) else {
        return settle(withheld, admission, findings, skipped);
    };
    let withheld = keep_withheld(withheld, &admission);
    let outcome = match (&withheld, admission) {
        // Withheld trust is decided first: whatever the admission says, the
        // tiers are there and their comparison was skipped.
        // The warning itself is a finding, said at the end of the run; the
        // outcome records only that the binding was skipped.
        (Some(_), admission) => {
            report_admission(admission, findings);
            PhonAlignmentOutcome::Skipped {}
        }
        (None, Ok(admitted)) => admitted.conclude(findings),
        (None, Err(CompanionStop::Rule(failure))) => {
            findings.find(|| failure.diagnostic());
            PhonAlignmentOutcome::Refused {}
        }
        // Rule 4.1 stopped it before any rule of its own: its source cannot
        // supply D8 words, and the source reports why.
        (None, Err(CompanionStop::SourceRefused)) => PhonAlignmentOutcome::SourceUnavailable {},
    };
    *vacant = Some(outcome);
    skipped.extend(withheld);
}

// ---------------------------------------------------------------------------
// The admission
// ---------------------------------------------------------------------------

/// The single admission of an utterance's Phon companion tiers.
pub(crate) struct PhonAdmission;

impl PhonAdmission {
    /// Admit every companion once, in the specification's order, sending
    /// every Phon finding to `findings`. When there is a `recording` to
    /// fill, the first companion of each recorded kind also decides that
    /// relationship's outcome, from the same admission.
    ///
    /// Three kinds of finding, in this order: each companion's rules, in
    /// tier order; then each source's own D8 failure, once per source
    /// however many companions needed it; then one warning per companion
    /// whose comparison was skipped for want of trust.
    fn run<F: Findings>(
        judged: &JudgedSources<'_, '_>,
        findings: &mut F,
        mut recording: Option<&mut PhonAlignmentOutcomes>,
    ) {
        let Some((companions, sources)) = judged.companions() else {
            judged.report_source_words(findings);
            return;
        };
        let analysis = PhonAnalysis {
            health: judged.health(),
            sources,
        };
        let mut skipped = Vec::new();
        // Each companion was paired with its relation once, by the chain's
        // one classification. The input carries that relation, so the slot
        // named beside it must hold that relation's bindings to compile.
        // Each relation projects its required trust from the same parse-health observation.
        for companion in companions.iter() {
            match *companion {
                CompanionInput::Modsyl(input) => {
                    let trust = analysis.trust(input);
                    settle_bound(
                        analysis.withheld(input, &trust),
                        analysis.syllables::<_, F>(input, &trust),
                        recording.as_deref_mut().map(|record| &mut record.modsyl),
                        findings,
                        &mut skipped,
                    );
                }
                CompanionInput::Phosyl(input) => {
                    let trust = analysis.trust(input);
                    settle_bound(
                        analysis.withheld(input, &trust),
                        analysis.syllables::<_, F>(input, &trust),
                        recording.as_deref_mut().map(|record| &mut record.phosyl),
                        findings,
                        &mut skipped,
                    );
                }
                CompanionInput::Phoaln(input) => {
                    let trust = analysis.trust(input);
                    settle_bound(
                        analysis.withheld(input, &trust),
                        analysis.alignment::<F>(input, &trust),
                        recording.as_deref_mut().map(|record| &mut record.phoaln),
                        findings,
                        &mut skipped,
                    );
                }
                // `%phoint` has no recorded relationship: its rules are all
                // diagnostics. Its withheld warning is settled like the rest.
                CompanionInput::Phoint(input) => {
                    let trust = analysis.trust(input);
                    settle(
                        analysis.withheld(input, &trust),
                        analysis.intervals(input, RecordInterval::of(judged.utterance()), &trust),
                        findings,
                        &mut skipped,
                    );
                }
            }
        }
        judged.report_source_words(findings);
        for withheld in skipped {
            findings.find(|| withheld.warning());
        }
    }

    /// Validate: report every Phon finding of the utterance as its tiers
    /// now stand, and record nothing.
    pub(crate) fn validate(utterance: &Utterance, errors: &impl ErrorSink) {
        ObservedPhonTiers::capture(utterance, |_| {})
            .with_judged(|judged| Self::run(judged, &mut Reported(errors), None));
    }

    /// Record the alignment outcomes alone, from the sources the alignment
    /// computation judged. No diagnostic is built: a later validation admits
    /// the tiers as they then are.
    pub(crate) fn record(judged: &JudgedSources<'_, '_>) -> PhonAlignmentOutcomes {
        let mut recording = PhonAlignmentOutcomes::empty();
        Self::run(judged, &mut Unread, Some(&mut recording));
        recording
    }

    /// Record the alignment outcomes, and return the findings of the same
    /// admission for the validation that follows it.
    pub(crate) fn record_carrying(
        judged: &JudgedSources<'_, '_>,
    ) -> (PhonAlignmentOutcomes, Option<PhonFindings>) {
        let mut found = Vec::new();
        let mut recording = PhonAlignmentOutcomes::empty();
        Self::run(judged, &mut found, Some(&mut recording));
        (
            recording,
            NonEmptyVec::try_from(found).ok().map(PhonFindings),
        )
    }
}

/// The citation of a rule that also names a definition: `Phon rule N.M and DK`.
fn citing_definition(rule: PhonRule, definition: &str) -> impl fmt::Display {
    struct Cited<'d>(PhonRule, &'d str);
    impl fmt::Display for Cited<'_> {
        fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(formatter, "{} and {}", self.0.citation(), self.1)
        }
    }
    Cited(rule, definition)
}
