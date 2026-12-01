//! The admission chain of a Phon companion tier, as consuming transitions.
//!
//! The specification evaluates a companion in a fixed order. First rule
//! 4.1: every word of each source tier the companion is built from is a
//! pause token or accepted by D8; a source that fails it (a refused word, or
//! a tier retained as unparsed text) stops every companion built from it,
//! and only the source reports. Then its source tiers are present, then no
//! phonetic group of a source holds a pause, then, for `%phoaln` alone, the
//! two sources hold their pauses at the same positions (rule 2.8), then the
//! companion's body is grammatical, and last parse health decides whether
//! the admitted words may be compared. Each step here consumes the proof of
//! the step before:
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
//! Because rule 4.1 comes first, every later step holds a source whose words
//! are admitted ([`AdmittedTier`]): no step after it has an unparsed or
//! refused source to consider.
//!
//! The grammar step takes the proof of exactly the sources its relation
//! reads ([`BoundRelation::Sources`]): `%phoaln` can present only
//! [`PauseAlignedSources`], so rule 2.8 cannot be skipped.
//!
//! Every type of the chain is private to this module. The parent never
//! holds a companion tier: [`CompanionInput::of`] reads a dependent tier as
//! the chain's input, and the tier inside that input is private here. The
//! parent sees two functions, [`admit_companion`] for a companion with one
//! source and [`admit_paired_companion`] for `%phoaln`, and gets the parsed
//! tier only from them, so it cannot reorder the steps, skip one, or read a
//! companion body before presence and group pause have been judged.
//!
//! The two source tiers are distinct types here ([`ModSource`],
//! [`PhoSource`]): evidence, proofs and admitted words of one cannot be used
//! as the other's.

use crate::generated::phon_tier_labels::PhonTierKind;
pub(crate) use crate::model::dependent_tier::JudgedTier;
use crate::model::dependent_tier::{
    BoundRelation, DependentTier, ModSource, ModsylRelation, PhoSource, PhoalnRelation,
    PhointRelation, PhonCompanion, PhonCompanionRole, PhonCompanionTier, PhonPauseRef,
    PhonRelation, PhonRule, PhonSource, PhonSourceWords, PhosylRelation, SourceAdmission,
    SourceReading, SourceTier, SourceVerdict, VerdictOnly, WithWords,
};
use crate::model::{NonEmptyVec, ParseHealthState, PhoTierType, PhonBindingTrust, Utterance};
use crate::{ErrorCode, Location, ParseError};
use smallvec::SmallVec;

use super::{
    AdmissionFailure, CompanionStop, Findings, GrammarFailure, NotPause, Ordinal, PauseSide,
    citing_definition,
};

/// What a companion asks of a source tier: who is asking, and where the
/// answer is reported. Its numbered prerequisites follow from the kind.
#[derive(Clone, Copy)]
pub(super) struct CompanionNeed {
    pub(super) kind: PhonTierKind,
    pub(super) location: Location,
}

impl CompanionNeed {
    pub(super) const fn label(self) -> &'static str {
        self.kind.prefix()
    }
}

/// A companion tier as the parser left it: parsed by its section grammar, or
/// refused with the typed reason. `K` is the relation the tier stands for.
///
/// It wraps the model's [`PhonCompanion`] and keeps it private: a parsed
/// tier is handed out only by [`Self::grammar`], which needs the proof that
/// presence and group pause have passed. Built only by
/// [`CompanionInput::of`].
pub(crate) struct PhonTierInput<'a, K: PhonRelation>(PhonCompanion<'a, K>);

/// A companion tier of an utterance as the admission takes it up: the input
/// of the one relation the tier belongs to.
#[derive(Clone, Copy)]
pub(crate) enum CompanionInput<'a> {
    Modsyl(PhonTierInput<'a, ModsylRelation>),
    Phosyl(PhonTierInput<'a, PhosylRelation>),
    Phoaln(PhonTierInput<'a, PhoalnRelation>),
    Phoint(PhonTierInput<'a, PhointRelation>),
}

impl<'a> CompanionInput<'a> {
    /// `tier` as an admission input, or `None` for a tier that is no Phon
    /// companion.
    ///
    /// The only place a companion is wrapped as an input, and the wrapped
    /// tier never leaves this module: whoever holds the input can reach the
    /// tier's body only through the chain. The role is the model's one
    /// classification, so each variant here holds the relation the role
    /// names, by type.
    pub(super) const fn of(tier: &'a DependentTier) -> Option<Self> {
        match tier.phon_companion_role() {
            PhonCompanionRole::Modsyl(companion) => Some(Self::Modsyl(PhonTierInput(companion))),
            PhonCompanionRole::Phosyl(companion) => Some(Self::Phosyl(PhonTierInput(companion))),
            PhonCompanionRole::Phoaln(companion) => Some(Self::Phoaln(PhonTierInput(companion))),
            PhonCompanionRole::Phoint(companion) => Some(Self::Phoint(PhonTierInput(companion))),
            PhonCompanionRole::NotCompanion => None,
        }
    }
}

// Manual impls: the input is a reference, copyable whatever `K` is.
impl<K: PhonRelation> Clone for PhonTierInput<'_, K> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<K: PhonRelation> Copy for PhonTierInput<'_, K> {}

/// One word or group of the parsed tier of the relation `K`.
pub(super) type CompanionItem<K> = <<K as PhonRelation>::Tier as PhonCompanionTier>::Item;

impl<'a, K: PhonRelation> PhonTierInput<'a, K> {
    /// Where the companion is, parsed or not.
    pub(super) fn location(self) -> Location {
        self.0.location()
    }

    /// Where the companion is when it is a parsed tier, and `None` when it
    /// is retained as refused source.
    pub(super) fn parsed_location(self) -> Option<Location> {
        self.0.parsed().map(PhonCompanionTier::location)
    }

    /// What this companion asks of its sources.
    fn need(self) -> CompanionNeed {
        CompanionNeed {
            kind: K::KIND,
            location: self.location(),
        }
    }

    /// The grammar step: the parser's refusal, then the empty body, then
    /// the body's own grammar (`body`).
    ///
    /// This is the one place a tier that declares nothing is reported as a
    /// grammar failure: `body` receives the declared words or groups with
    /// the proof that there is at least one, so no section asks again.
    ///
    /// It takes the group-safe proof of every source the companion reads,
    /// so it cannot run before presence and group pause, and it returns the
    /// proof [`GrammaticalSource::admit_words`] needs, so no source word is
    /// asked for before it.
    fn grammar<P, A>(
        self,
        sources: P,
        body: impl FnOnce(
            &'a K::Tier,
            &'a NonEmptyVec<CompanionItem<K>>,
        ) -> Result<A, GrammarFailure<'a>>,
    ) -> Result<(A, P::Grammatical), AdmissionFailure<'a>>
    where
        K: BoundRelation,
        P: GrammarReady<Sources = K::Sources>,
    {
        let admitted = match self.0.read() {
            Ok(tier) => match tier.body().declared() {
                Some(items) => body(tier, items),
                None => Err(GrammarFailure::EmptyBody(self.need())),
            },
            Err(refused) => Err(GrammarFailure::Refused(refused)),
        }
        .map_err(AdmissionFailure::Grammar)?;
        Ok((admitted, sources.past_grammar()))
    }
}

enum SourcePresence<'a, S: PhonSource, R: SourceReading> {
    Missing,
    /// The tier is retained as unparsed text: present, with no items.
    Unparsed,
    Parsed(SourceAdmission<'a, S, R>),
}

/// The first observed source of each kind, including recovery, each judged
/// once under rule 4.1. `R` is how much of an admitted source is kept.
/// This owner borrows the utterance; mutation cannot coexist with its facts.
pub(crate) struct SourceInputs<'a, R: SourceReading> {
    model: SourceEvidence<'a, ModSource, R>,
    actual: SourceEvidence<'a, PhoSource, R>,
}

/// One of the two sources, as the slot of [`SourceInputs`] that holds it.
/// Implemented for [`ModSource`] and [`PhoSource`] and nothing else.
pub(crate) trait Side: PhonSource + Sized {
    /// This source's evidence.
    fn evidence<'s, 'a, R: SourceReading>(
        inputs: &'s SourceInputs<'a, R>,
    ) -> &'s SourceEvidence<'a, Self, R>;
}

impl Side for ModSource {
    fn evidence<'s, 'a, R: SourceReading>(
        inputs: &'s SourceInputs<'a, R>,
    ) -> &'s SourceEvidence<'a, Self, R> {
        &inputs.model
    }
}

impl Side for PhoSource {
    fn evidence<'s, 'a, R: SourceReading>(
        inputs: &'s SourceInputs<'a, R>,
    ) -> &'s SourceEvidence<'a, Self, R> {
        &inputs.actual
    }
}

impl<'a, R: SourceReading> SourceInputs<'a, R> {
    /// The parsed `S` tier with rule 4.1's verdict on it, or `None` when the
    /// utterance has no parsed `S` tier.
    pub(crate) fn judged<S: Side>(&self) -> Option<JudgedTier<'_, 'a, S>> {
        match &S::evidence(self).presence {
            SourcePresence::Parsed(parsed) => Some(parsed.judged()),
            SourcePresence::Missing | SourcePresence::Unparsed => None,
        }
    }

    /// Build source evidence from the first occurrence of either kind.
    fn from_selected(
        model: Option<SourceTier<'a, ModSource>>,
        actual: Option<SourceTier<'a, PhoSource>>,
    ) -> Self {
        Self {
            model: SourceEvidence::of(model),
            actual: SourceEvidence::of(actual),
        }
    }

    /// Where the named source tier is, when the utterance holds it as a
    /// parsed tier. `None` for a missing source and for one retained as
    /// text.
    pub(super) const fn parsed_location(&self, tier: PhoTierType) -> Option<Location> {
        match tier {
            PhoTierType::Mod => self.model.parsed_location(),
            PhoTierType::Pho => self.actual.parsed_location(),
        }
    }

    /// Report each source's D8 refusals, once per refused word, on the
    /// `ground` the message cites.
    ///
    /// Every `%mod` and `%pho` word follows Phon's rules, whether or not a
    /// companion tier is present. The source
    /// reports each word D8 refuses, however many companions are built
    /// from it; the companions it stopped report nothing of their own.
    fn report_source_words(&self, ground: SourceWordsGround, findings: &mut impl Findings) {
        self.model.report_source_words(ground, findings);
        self.actual.report_source_words(ground, findings);
    }
}

/// D8's verdict on an utterance's two source tiers, judged once and read by
/// the main-tier alignment and by the Phon admission.
///
/// Whether any companion tier is present decides how much is kept: only a
/// companion compares itself with the source words, so only then are they
/// built. The companions found are carried, so the admission does not
/// classify the tiers again. It also decides what a refused word's message
/// cites ([`SourceWordsGround`]): this type is the only route to the
/// sources' report, so the citation follows the variant and no caller
/// chooses it.
pub(crate) struct JudgedSources<'buffer, 'a> {
    utterance: &'a Utterance,
    evidence: JudgedSourceEvidence<'buffer, 'a>,
}

enum JudgedSourceEvidence<'buffer, 'a> {
    /// No Phon companion tier: the verdict alone.
    Uncompanioned(SourceInputs<'a, VerdictOnly>),
    /// The companion tiers, in tier order, and the sources with their
    /// admitted words.
    Companioned {
        companions: CompanionOccurrences<'buffer, 'a>,
        sources: SourceInputs<'a, WithWords>,
        health: ParseHealthState,
    },
}

/// At least one companion, in the order retained by capture.
pub(super) struct CompanionOccurrences<'buffer, 'a>(&'buffer [CompanionInput<'a>]);

impl<'buffer, 'a> CompanionOccurrences<'buffer, 'a> {
    fn admit(values: &'buffer [CompanionInput<'a>]) -> Option<Self> {
        if values.is_empty() {
            None
        } else {
            Some(Self(values))
        }
    }

    pub(super) fn iter(&self) -> std::slice::Iter<'buffer, CompanionInput<'a>> {
        self.0.iter()
    }
}

/// Written counts of the selected Phon tiers, before admission judges their
/// semantics. A refused first occurrence contributes no parsed units.
pub(crate) struct PhonUnitCounts {
    pub(crate) model: usize,
    pub(crate) actual: usize,
    pub(crate) modsyl: usize,
    pub(crate) phosyl: usize,
    pub(crate) phoaln: usize,
}

/// First source tiers and all competing companion occurrences, from one
/// traversal of the owning utterance. Reporting visits every companion;
/// the first one of each kind supplies its recorded counts.
pub(crate) struct ObservedPhonTiers<'a> {
    utterance: &'a Utterance,
    model: Option<SourceTier<'a, ModSource>>,
    actual: Option<SourceTier<'a, PhoSource>>,
    companions: SmallVec<[CompanionInput<'a>; 4]>,
}

impl<'a> ObservedPhonTiers<'a> {
    /// Observe tiers and let the caller collect other alignment evidence
    /// from the exact same occurrences in the same traversal.
    pub(crate) fn capture(
        utterance: &'a Utterance,
        mut observe_tier: impl FnMut(&'a DependentTier),
    ) -> Self {
        let mut observed = Self {
            utterance,
            model: None,
            actual: None,
            companions: SmallVec::new(),
        };
        for entry in &utterance.dependent_tiers {
            let tier = &entry.tier;
            observe_tier(tier);
            if observed.model.is_none() {
                observed.model = tier.phonology_source::<ModSource>();
            }
            if observed.actual.is_none() {
                observed.actual = tier.phonology_source::<PhoSource>();
            }
            if let Some(companion) = CompanionInput::of(tier) {
                observed.companions.push(companion);
            }
        }
        observed
    }

    pub(crate) fn unit_counts(&self) -> PhonUnitCounts {
        use CompanionInput::{Modsyl, Phoaln, Phoint, Phosyl};
        let mut modsyl = None;
        let mut phosyl = None;
        let mut phoaln = None;
        for companion in &self.companions {
            match companion {
                Modsyl(input) if modsyl.is_none() => {
                    modsyl = Some(input.0.parsed().map_or(0, |tier| tier.word_count()));
                }
                Phosyl(input) if phosyl.is_none() => {
                    phosyl = Some(input.0.parsed().map_or(0, |tier| tier.word_count()));
                }
                Phoaln(input) if phoaln.is_none() => {
                    phoaln = Some(input.0.parsed().map_or(0, |tier| tier.word_count()));
                }
                Modsyl(_) | Phosyl(_) | Phoaln(_) | Phoint(_) => {}
            }
        }
        PhonUnitCounts {
            model: self
                .model
                .as_ref()
                .and_then(SourceTier::parsed_ref)
                .map_or(0, |tier| tier.body().items.len()),
            actual: self
                .actual
                .as_ref()
                .and_then(SourceTier::parsed_ref)
                .map_or(0, |tier| tier.body().items.len()),
            modsyl: modsyl.unwrap_or(0),
            phosyl: phosyl.unwrap_or(0),
            phoaln: phoaln.unwrap_or(0),
        }
    }

    /// Consume the observations into a D8 judgment scoped to the original
    /// companion storage. The user of that judgment cannot move it out.
    pub(crate) fn with_judged<T>(
        self,
        use_judgment: impl FnOnce(&JudgedSources<'_, 'a>) -> T,
    ) -> T {
        let evidence = match CompanionOccurrences::admit(&self.companions) {
            Some(companions) => JudgedSourceEvidence::Companioned {
                companions,
                sources: SourceInputs::from_selected(self.model, self.actual),
                health: self.utterance.parse_health(),
            },
            None => JudgedSourceEvidence::Uncompanioned(SourceInputs::from_selected(
                self.model,
                self.actual,
            )),
        };
        use_judgment(&JudgedSources {
            utterance: self.utterance,
            evidence,
        })
    }
}

impl<'buffer, 'a> JudgedSources<'buffer, 'a> {
    /// Report each source's D8 refusals, citing rule 4.1 only in an
    /// utterance with a companion tier, the only one rule 4.1 covers.
    pub(super) fn report_source_words(&self, findings: &mut impl Findings) {
        match &self.evidence {
            JudgedSourceEvidence::Uncompanioned(sources) => {
                sources.report_source_words(SourceWordsGround::DefinitionOnly, findings);
            }
            JudgedSourceEvidence::Companioned { sources, .. } => {
                sources.report_source_words(SourceWordsGround::SourceWordsRule, findings);
            }
        }
    }

    /// Reuse the parse health already read for companion admission. An
    /// alignment also needs main-tier health when there are no companions.
    pub(crate) fn health(&self) -> ParseHealthState {
        match self.evidence {
            JudgedSourceEvidence::Uncompanioned(_) => self.utterance.parse_health(),
            JudgedSourceEvidence::Companioned { health, .. } => health,
        }
    }

    /// The utterance whose tiers supplied this evidence.
    pub(super) const fn utterance(&self) -> &'a Utterance {
        self.utterance
    }

    /// The classified companions and their source evidence belong to the same utterance.
    pub(super) const fn companions(
        &self,
    ) -> Option<(
        &CompanionOccurrences<'buffer, 'a>,
        &SourceInputs<'a, WithWords>,
    )> {
        match &self.evidence {
            JudgedSourceEvidence::Uncompanioned(_) => None,
            JudgedSourceEvidence::Companioned {
                companions,
                sources,
                ..
            } => Some((companions, sources)),
        }
    }

    /// The parsed `S` tier with D8's verdict on it.
    pub(crate) fn judged<S: Side>(&self) -> Option<JudgedTier<'_, 'a, S>> {
        match &self.evidence {
            JudgedSourceEvidence::Uncompanioned(sources) => sources.judged(),
            JudgedSourceEvidence::Companioned { sources, .. } => sources.judged(),
        }
    }
}

/// Why a source word D8 refuses is an error, as its message cites it.
///
/// The specification's rule 4.1 judges `%mod` and `%pho` words only in an
/// utterance that holds a companion tier (`%modsyl`, `%phosyl`, `%phoaln`
/// or `%phoint`). Chatter asks D8 of every `%mod` and `%pho` word, with a
/// companion or without one, so the same refusal stands on rule 4.1 in one
/// utterance and on D8 alone in another. [`JudgedSources`] picks the
/// ground from the variant it is, so no message cites a rule that does not
/// cover its utterance.
#[derive(Clone, Copy, Debug)]
enum SourceWordsGround {
    /// The utterance holds a companion tier: Phon rule 4.1, which asks
    /// every word for D8.
    SourceWordsRule,
    /// No companion tier: definition D8 alone, which rule 4.1 does not
    /// reach and Chatter requires.
    DefinitionOnly,
}

impl std::fmt::Display for SourceWordsGround {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::SourceWordsRule => citing_definition(PhonRule::SourceWords, "D8").fmt(formatter),
            Self::DefinitionOnly => formatter.write_str("D8"),
        }
    }
}

/// Presence is distinct from validity; unparsed source is still present.
pub(crate) struct SourceEvidence<'a, S: PhonSource, R: SourceReading> {
    presence: SourcePresence<'a, S, R>,
}

impl<'a, S: PhonSource, R: SourceReading> SourceEvidence<'a, S, R> {
    /// What the utterance holds of this source.
    fn of(tier: Option<SourceTier<'a, S>>) -> Self {
        let presence = match tier {
            None => SourcePresence::Missing,
            Some(tier) => match tier.parsed() {
                Some(parsed) => SourcePresence::Parsed(SourceAdmission::of(parsed)),
                None => SourcePresence::Unparsed,
            },
        };
        Self { presence }
    }

    /// Where this source tier is, when the utterance holds it as a parsed
    /// tier.
    const fn parsed_location(&self) -> Option<Location> {
        match &self.presence {
            SourcePresence::Parsed(parsed) => Some(parsed.body().location),
            SourcePresence::Missing | SourcePresence::Unparsed => None,
        }
    }

    fn report_source_words(&self, ground: SourceWordsGround, findings: &mut impl Findings) {
        let SourcePresence::Parsed(parsed) = &self.presence else {
            return;
        };
        for refused in parsed.refused() {
            findings.find(|| {
                // At the refused word; a word read from JSON has no position,
                // so the report falls back to its tier.
                ParseError::at_location(
                    ErrorCode::PhonSourceMalformed,
                    refused.location().or(parsed.body().location),
                    format!(
                        "{} word {} cannot supply Phon phones ({ground}): {}",
                        S::TIER.prefix(),
                        Ordinal::of(refused.item()),
                        refused.error()
                    ),
                )
            });
        }
    }
}

impl<'a, S: PhonSource> SourceEvidence<'a, S, WithWords> {
    /// Rule 4.1, the first step of the chain: every word of this source is a
    /// pause token or accepted by D8.
    ///
    /// A missing source has no words to judge, so it passes on to the
    /// presence step, which reports it. A source retained as unparsed text
    /// cannot have its words accepted, and a parsed one may hold a word D8
    /// refuses; either stops the companion, and the source reports its own
    /// failure (its parse diagnostic, or [`JudgedSources::report_source_words`]).
    /// A phonetic group holding a pause is not rule 4.1's to judge: it passes
    /// on to the group-pause step.
    const fn admit_source_words<'s>(
        &'s self,
    ) -> Result<WordedEvidence<'s, 'a, S>, CompanionStop<'s>> {
        match &self.presence {
            SourcePresence::Missing => Ok(WordedEvidence::Missing),
            SourcePresence::Unparsed => Err(CompanionStop::SourceRefused),
            SourcePresence::Parsed(parsed) => match parsed.verdict() {
                SourceVerdict::Admitted(words) => Ok(WordedEvidence::Present(
                    PresentTier::Admitted(AdmittedTier { parsed, words }),
                )),
                // Retained in the source, which reports it.
                SourceVerdict::Refused(_) => Err(CompanionStop::SourceRefused),
                SourceVerdict::GroupPause { item, pause } => {
                    Ok(WordedEvidence::Present(PresentTier::GroupPause {
                        location: parsed.body().location,
                        item: *item,
                        pause: *pause,
                    }))
                }
            },
        }
    }
}

/// A source past rule 4.1: absent, or present with its rule 4.1 verdict.
enum WordedEvidence<'s, 'a, S: PhonSource> {
    Missing,
    Present(PresentTier<'s, 'a, S>),
}

impl<'s, 'a, S: PhonSource> WordedEvidence<'s, 'a, S> {
    /// The presence step (rules 1.5, 2.6, 3.7).
    const fn require(
        self,
        need: CompanionNeed,
    ) -> Result<PresentSource<'s, 'a, S>, AdmissionFailure<'s>> {
        match self {
            Self::Missing => Err(AdmissionFailure::SourceMissing {
                need,
                source: S::TIER,
            }),
            Self::Present(tier) => Ok(PresentSource { tier, need }),
        }
    }
}

/// A present source past rule 4.1: every word admitted, or a phonetic group
/// holding a pause for the group-pause step to report.
enum PresentTier<'s, 'a, S: PhonSource> {
    Admitted(AdmittedTier<'s, 'a, S>),
    GroupPause {
        /// Where the source tier is.
        location: Location,
        /// The source item whose group holds the pause.
        item: S::Index,
        pause: PhonPauseRef<'a>,
    },
}

/// A parsed source tier whose every word rule 4.1 admitted. Every step
/// after rule 4.1 holds one, so none of them can meet an unparsed source or
/// a refused word.
struct AdmittedTier<'s, 'a, S: PhonSource> {
    parsed: &'s SourceAdmission<'a, S, WithWords>,
    words: &'s PhonSourceWords<'a, S>,
}

// Manual impls: the tier is two references, copyable whatever `S` is.
impl<S: PhonSource> Clone for AdmittedTier<'_, '_, S> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<S: PhonSource> Copy for AdmittedTier<'_, '_, S> {}

struct PresentSource<'s, 'a, S: PhonSource> {
    tier: PresentTier<'s, 'a, S>,
    need: CompanionNeed,
}

impl<'s, 'a, S: PhonSource> PresentSource<'s, 'a, S> {
    /// The group-pause step (rules 1.6, 2.7, 3.8). Rule 4.1 found any group
    /// pause on its pass over the tier, so this step reads its verdict.
    fn admit_groups(self) -> Result<GroupSafeSource<'s, 'a, S>, AdmissionFailure<'s>> {
        match self.tier {
            PresentTier::Admitted(tier) => Ok(GroupSafeSource(tier)),
            PresentTier::GroupPause {
                location,
                item,
                pause,
            } => Err(AdmissionFailure::GroupPause {
                need: self.need,
                source: S::TIER,
                location: location.or(self.need.location),
                word: Ordinal::of(item),
                pause,
            }),
        }
    }
}

/// No observed group pause remains.
struct GroupSafeSource<'s, 'a, S: PhonSource>(AdmittedTier<'s, 'a, S>);

/// `%mod` and `%pho` past the group-pause step and the pause-position step
/// (rule 2.8): the only proof that lets `%phoaln` reach its grammar.
///
/// Built only by [`Self::admit`], so the grammar of a paired companion
/// cannot be judged before its sources' pauses have been.
struct PauseAlignedSources<'s, 'a> {
    model: GroupSafeSource<'s, 'a, ModSource>,
    actual: GroupSafeSource<'s, 'a, PhoSource>,
}

impl<'s, 'a> PauseAlignedSources<'s, 'a> {
    /// The pause-position step compares the ordered observations at D5 slot
    /// indices. The first position present on just one side refuses the tier.
    ///
    /// Both sources are parsed: rule 4.1 stopped the companion at the first
    /// step if either was not.
    fn admit(
        model: GroupSafeSource<'s, 'a, ModSource>,
        actual: GroupSafeSource<'s, 'a, PhoSource>,
        need: CompanionNeed,
    ) -> Result<Self, AdmissionFailure<'s>> {
        let (model_source, actual_source) = (model.0.parsed, actual.0.parsed);
        let (model_tier, actual_tier) = (model_source.body(), actual_source.body());
        let mut model_pauses = model_source
            .pauses()
            .iter()
            .map(|pause| (usize::from(pause.position()), pause.token()));
        let mut actual_pauses = actual_source
            .pauses()
            .iter()
            .map(|pause| (usize::from(pause.position()), pause.token()));
        let one_sided = |side,
                         (position, pause),
                         source: &crate::model::PhoTier,
                         opposite: &crate::model::PhoTier| {
            Err(AdmissionFailure::OneSidedPause {
                need,
                pause_on: side,
                location: source.location.or(need.location),
                slot: Ordinal::of(position),
                pause,
                opposite: if position < opposite.items.len() {
                    NotPause::Word
                } else {
                    NotPause::Missing
                },
            })
        };
        loop {
            match (model_pauses.next(), actual_pauses.next()) {
                (Some((model, _)), Some((actual, _))) if model == actual => {}
                (Some(model), Some(actual)) if actual.0 < model.0 => {
                    return one_sided(PauseSide::Actual, actual, actual_tier, model_tier);
                }
                (Some(model), _) => {
                    return one_sided(PauseSide::Model, model, model_tier, actual_tier);
                }
                (None, Some(actual)) => {
                    return one_sided(PauseSide::Actual, actual, actual_tier, model_tier);
                }
                (None, None) => return Ok(Self { model, actual }),
            }
        }
    }
}

/// A source whose companion has passed its grammar step: the only state that
/// can be asked for D8 words.
struct GrammaticalSource<'s, 'a, S: PhonSource>(AdmittedTier<'s, 'a, S>);

/// The proof that every step before the grammar has passed for the sources
/// a companion reads: one group-safe source, or the model and actual
/// sources past the pause-position step. Only [`PhonTierInput::grammar`]
/// turns it into the proof of the next step.
trait GrammarReady {
    /// Which sources the proof is of: the relation table's
    /// [`BoundRelation::Sources`], so a companion's grammar can take the
    /// proof of its own sources and of nothing else.
    type Sources;
    /// The same sources, past the companion's grammar step.
    type Grammatical;
    fn past_grammar(self) -> Self::Grammatical;
}

impl<'s, 'a, S: PhonSource> GrammarReady for GroupSafeSource<'s, 'a, S> {
    type Sources = S;
    type Grammatical = GrammaticalSource<'s, 'a, S>;
    fn past_grammar(self) -> Self::Grammatical {
        GrammaticalSource(self.0)
    }
}

impl<'s, 'a> GrammarReady for PauseAlignedSources<'s, 'a> {
    type Sources = (ModSource, PhoSource);
    type Grammatical = GrammaticalSources<'s, 'a>;
    fn past_grammar(self) -> Self::Grammatical {
        GrammaticalSources {
            model: self.model.0,
            actual: self.actual.0,
        }
    }
}

/// The pair whose positions and companion grammar have both been admitted.
struct GrammaticalSources<'s, 'a> {
    model: AdmittedTier<'s, 'a, ModSource>,
    actual: AdmittedTier<'s, 'a, PhoSource>,
}

impl<'s> GrammaticalSources<'s, '_> {
    /// One trust decision applies to the entire relationship.
    const fn admit_words(self, trust: &PhonBindingTrust) -> AlignmentSources<'s> {
        match trust {
            PhonBindingTrust::Vouched => AlignmentSources::Admitted {
                model: self.model.words,
                actual: self.actual.words,
            },
            PhonBindingTrust::UnknownProvenance | PhonBindingTrust::Recovered(_) => {
                AlignmentSources::Withheld
            }
        }
    }
}

/// What a source tier gives a companion that needs its D8 words: the words,
/// or nothing.
///
/// The words are admitted by then (rule 4.1 is the first step), so they are
/// withheld for one reason only: parse health does not vouch for binding the
/// companion to them.
pub(super) enum ReconstructionSource<'s, S: PhonSource> {
    /// Every source word was admitted under D8.
    Admitted(&'s PhonSourceWords<'s, S>),
    /// The source's words are not available to compare.
    Withheld,
}

impl<'s, S: PhonSource> GrammaticalSource<'s, '_, S> {
    /// The last step of the chain: parse health decides whether the words
    /// rule 4.1 admitted may be compared with the companion.
    const fn admit_words(self, trust: &PhonBindingTrust) -> ReconstructionSource<'s, S> {
        match trust {
            PhonBindingTrust::Vouched => ReconstructionSource::Admitted(self.0.words),
            PhonBindingTrust::UnknownProvenance | PhonBindingTrust::Recovered(_) => {
                ReconstructionSource::Withheld
            }
        }
    }
}

/// What `%mod` and `%pho` together can supply to `%phoaln`.
pub(super) enum AlignmentSources<'s> {
    /// Both sources supplied their D8 words, each tagged with its tier.
    Admitted {
        model: &'s PhonSourceWords<'s, ModSource>,
        actual: &'s PhonSourceWords<'s, PhoSource>,
    },
    /// Parse health withholds both sources from this relationship.
    Withheld,
}

/// Admit a companion that reads one source tier: rule 4.1 on the source,
/// presence, group pause, grammar, then parse health, in that order.
///
/// Which source it reads is not a parameter: it is `K`'s entry in the
/// relation table. `body` is the companion's own grammar over its parsed
/// tier; it runs third, and the parsed tier is available nowhere else.
pub(super) fn admit_companion<'s, K, A>(
    inputs: &'s SourceInputs<'_, WithWords>,
    input: PhonTierInput<'s, K>,
    trust: &PhonBindingTrust,
    body: impl FnOnce(
        &'s K::Tier,
        &'s NonEmptyVec<CompanionItem<K>>,
        CompanionNeed,
    ) -> Result<A, GrammarFailure<'s>>,
) -> Result<(A, ReconstructionSource<'s, K::Sources>), CompanionStop<'s>>
where
    K: BoundRelation,
    K::Sources: Side,
{
    let need = input.need();
    let source = K::Sources::evidence(inputs)
        .admit_source_words()?
        .require(need)?
        .admit_groups()?;
    let (admitted, source) = input.grammar(source, |tier, items| body(tier, items, need))?;
    Ok((admitted, source.admit_words(trust)))
}

/// Admit a companion that reads the model and the actual source together
/// (`%phoaln`): rule 4.1 on both, then presence of both, then group pause of
/// both, then the pause positions of the two (rule 2.8), then grammar, then
/// parse health.
///
/// The bound on `K` ties this function to the relation table: it accepts
/// only a relation whose sources are that pair.
pub(super) fn admit_paired_companion<'s, K, A>(
    inputs: &'s SourceInputs<'_, WithWords>,
    input: PhonTierInput<'s, K>,
    trust: &PhonBindingTrust,
    body: impl FnOnce(
        &'s K::Tier,
        &'s NonEmptyVec<CompanionItem<K>>,
        CompanionNeed,
    ) -> Result<A, GrammarFailure<'s>>,
) -> Result<(A, AlignmentSources<'s>), CompanionStop<'s>>
where
    K: BoundRelation<Sources = (ModSource, PhoSource)>,
{
    let need = input.need();
    // Both sources are judged under rule 4.1 before either is required, so
    // each owns and reports its own refused word.
    let (model, actual) = (
        inputs.model.admit_source_words(),
        inputs.actual.admit_source_words(),
    );
    let (model, actual) = (model?.require(need)?, actual?.require(need)?);
    let sources = PauseAlignedSources::admit(model.admit_groups()?, actual.admit_groups()?, need)?;
    let (admitted, sources) = input.grammar(sources, |tier, items| body(tier, items, need))?;
    Ok((admitted, sources.admit_words(trust)))
}
