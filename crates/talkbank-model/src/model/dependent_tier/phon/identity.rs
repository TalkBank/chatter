//! What each Phon companion tier is bound to, stated once.
//!
//! The generated [`PhonTierKind`] owns the four companion names. This module
//! adds the facts every consumer otherwise restates by hand:
//!
//! - the four **relations** ([`PhonRelation`]): the type-level identity of a
//!   companion tier, carrying its kind, its section grammar and the
//!   `DependentTier` variants that hold it, all generated from one table
//!   (`phon_relations!`);
//! - the **source tiers** each relation reads ([`BoundRelation`]), as types
//!   ([`ModSource`], [`PhoSource`]) and as the value-level [`PhonSources`];
//! - the **rule numbers** of the specification ([`PhonRule`]), and which of
//!   them is the presence, group-pause and grammar rule of each kind.
//!
//! Validation, the alignment cache, the parse-health gates and the refused
//! tier's diagnostic all derive from these tables.
//!
//! # Start here: which trait is which
//!
//! Two families of uninhabited marker types carry identity at compile time,
//! and a handful of traits read them. The public ones are identity a
//! downstream crate may name; the crate-private ones are plumbing that only
//! the admission and the alignment computation use.
//!
//! | Trait | Visibility | Implemented by | What it says |
//! |---|---|---|---|
//! | [`PhonSource`] | public, sealed | [`ModSource`], [`PhoSource`] | which source tier a value belongs to: its index space, its name and its main-tier codes |
//! | [`PhonItemIndex`] | public, sealed | `ModItemIndex`, `PhoItemIndex` | the index space of a source tier's items |
//! | [`PhonRelation`] | public, sealed | the four relations | which companion tier: its kind, its section grammar, its parsed tier type and the two `DependentTier` variants that hold it |
//! | [`BoundRelation`] | crate | the four relations | which source tiers the companion reads; public code asks `PhonTierKind::binding_health_tiers` instead |
//! | [`PhonSourceSet`] | crate | a source, or the `(ModSource, PhoSource)` pair | the type-level form of [`PhonSources`], so `BoundRelation::Sources` can be one source or both |
//! | [`SylRelation`] | crate | `ModsylRelation`, `PhosylRelation` | the two relations that share the syllabification grammar, with the codes that differ between them |
//!
//! Two more live with the admission chain
//! (`validation/utterance/phon_tier/sources.rs`) and are private to it:
//! `Side`, which finds a source's evidence in the utterance-wide inputs, and
//! `GrammarReady`, the proof that every step before the grammar has passed:
//! the group-pause step for one source, or for `%phoaln` the group-pause
//! step of both sources and then the pause-position step (rule 2.8).
//!
//! The split is deliberate. `PhonRelation` and `PhonSource` are public
//! because public types are generic over them (`RefusedPhonTier<K>`,
//! `PhonCompanion<K>`, `PhonologyTierRef<S>`), and sealing them keeps the
//! sets closed. What a relation is bound to stays crate-private because it
//! is a fact of the specification the admission enforces, not an extension
//! point: a caller that could name `BoundRelation::Sources` could write a
//! second admission.

use std::fmt;

use crate::alignment::{ModItemIndex, PhoItemIndex};
use crate::generated::phon_tier_labels::PhonTierKind;
use crate::model::dependent_tier::{DependentTier, ObservedTierLine};
use crate::model::{ParseHealthTier, PhoTierType};
use crate::{ErrorCode, ErrorSink};

use super::companion::{PhonCompanion, PhonCompanionTier};
use super::refused::{
    PhoalnGrammar, PhointGrammar, PhonBodyGrammar, PhonLineSyntax, RefusedPhonTier, SylGrammar,
    lower_line,
};
use super::{PhoalnTier, PhointTier, SylTier};

mod sealed {
    /// The relations and the source tiers are closed sets owned here.
    pub trait Sealed {}
}

// ---------------------------------------------------------------------------
// Rule numbers
// ---------------------------------------------------------------------------

/// Declares [`PhonRule`] from one table, so the variants, their numbers and
/// the list of all of them cannot drift apart: a rule added here is in all
/// three, and there is nowhere else to add it.
macro_rules! phon_rules {
    ($( $(#[$doc:meta])* $name:ident = ($section:literal, $item:literal), )+) => {
        /// One numbered rule of the Phon CHAT tier specification (1.0 draft,
        /// commit `c9fc8966`).
        ///
        /// The closed set of rule numbers, owned here so that no diagnostic,
        /// table or test spells a number by hand. [`Self::citation`] is how a
        /// diagnostic message names its rule.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum PhonRule {
            $( $(#[$doc])* $name, )+
        }

        impl PhonRule {
            /// Every rule, in the specification's order.
            pub const ALL: &'static [Self] = &[ $( Self::$name, )+ ];

            /// The one table of rule numbers: section, then item.
            const fn section_and_item(self) -> (u8, u8) {
                match self {
                    $( Self::$name => ($section, $item), )+
                }
            }
        }

        // Admit the immutable metadata at compilation. Strict ordering also
        // excludes duplicate rule numbers before any runtime consumer exists.
        const _: () = {
            let mut index = 1;
            while index < PhonRule::ALL.len() {
                let (previous_section, previous_item) =
                    PhonRule::ALL[index - 1].section_and_item();
                let (section, item) = PhonRule::ALL[index].section_and_item();
                assert!(
                    previous_section < section
                        || (previous_section == section && previous_item < item),
                    "Phon rule numbers must be distinct and in specification order"
                );
                index += 1;
            }
        };
    };
}

phon_rules! {
    /// 1.1: the syllabification grammar.
    SylGrammar = (1, 1),
    /// 1.2: constituent codes come from the closed vocabulary.
    SylCode = (1, 2),
    /// 1.3: a word reconstructs its source word's comparison text.
    SylReconstruction = (1, 3),
    /// 1.4: one syllabification word per source word.
    SylCount = (1, 4),
    /// 1.5: the source tier is present.
    SylSource = (1, 5),
    /// 1.6: no pause inside a phonetic group of the source.
    SylGroupPause = (1, 6),
    /// 2.1: the alignment grammar.
    AlignmentGrammar = (2, 1),
    /// 2.2: no pair of two nulls.
    AlignmentNullPair = (2, 2),
    /// 2.3: the model sides reconstruct the `%mod` word's phones.
    AlignmentModel = (2, 3),
    /// 2.4: the actual sides reconstruct the `%pho` word's phones.
    AlignmentActual = (2, 4),
    /// 2.5: one alignment word per D5 slot.
    AlignmentCount = (2, 5),
    /// 2.6: both source tiers are present.
    AlignmentSources = (2, 6),
    /// 2.7: no pause inside a phonetic group of either source.
    AlignmentGroupPause = (2, 7),
    /// 2.8: at each D5 slot, the `%mod` word is a pause exactly when the
    /// `%pho` word is one; a missing word is not a pause.
    AlignmentPausePosition = (2, 8),
    /// 3.1: the interval grammar.
    IntervalGrammar = (3, 1),
    /// 3.2: a group's texts are the timed elements of its `%pho` word.
    IntervalElements = (3, 2),
    /// 3.3: an interval starts before it ends.
    IntervalDuration = (3, 3),
    /// 3.4: intervals do not overlap.
    IntervalOrder = (3, 4),
    /// 3.5: intervals lie inside the record interval.
    IntervalBounds = (3, 5),
    /// 3.6: one group per `%pho` word.
    IntervalCount = (3, 6),
    /// 3.7: the `%pho` tier is present.
    IntervalSource = (3, 7),
    /// 3.8: no pause inside a phonetic group of `%pho`.
    IntervalGroupPause = (3, 8),
    /// 4.1: when the utterance holds a companion tier, every `%mod` and
    /// `%pho` word is a pause token or accepted by D8.
    SourceWords = (4, 1),
}

impl PhonRule {
    /// The section of the specification: 1 (syllabification), 2 (alignment),
    /// 3 (intervals) or 4 (source words).
    #[must_use]
    pub const fn section(self) -> u8 {
        self.section_and_item().0
    }

    /// The rule's number within its section.
    #[must_use]
    pub const fn item(self) -> u8 {
        self.section_and_item().1
    }

    /// How a diagnostic message names this rule: `Phon rule N.M`.
    #[must_use]
    pub const fn citation(self) -> PhonRuleCitation {
        PhonRuleCitation(self)
    }

    /// Every error code a diagnostic citing this rule can carry.
    ///
    /// The one table from rule to code. Most rules have a code of their
    /// own; the two syllabification relationships have one each for rules
    /// 1.3 and 1.4; and a grammar rule is also reported with a general CHAT
    /// code ([`Self::GENERAL_CHAT_CODES`]) when the line never became a
    /// parsed tier.
    #[must_use]
    pub const fn codes(self) -> &'static [ErrorCode] {
        match self {
            Self::SylGrammar => &[ErrorCode::SylUnitMalformed, ErrorCode::InvalidDependentTier],
            Self::SylCode => &[ErrorCode::SylIllegalConstituentCode],
            Self::SylReconstruction => &[
                ErrorCode::ModsylReconstructionMismatch,
                ErrorCode::PhosylReconstructionMismatch,
            ],
            Self::SylCount => &[
                ErrorCode::ModsylModCountMismatch,
                ErrorCode::PhosylPhoCountMismatch,
            ],
            Self::SylSource | Self::AlignmentSources | Self::IntervalSource => {
                &[ErrorCode::PhonSourceMissing]
            }
            Self::SylGroupPause | Self::AlignmentGroupPause | Self::IntervalGroupPause => {
                &[ErrorCode::PhonGroupPause]
            }
            Self::AlignmentGrammar => &[
                ErrorCode::PhoalnPairMalformed,
                ErrorCode::InvalidDependentTier,
            ],
            Self::AlignmentNullPair => &[ErrorCode::PhoalnPairMalformed],
            Self::AlignmentModel => &[ErrorCode::PhoalnModReconstructionMismatch],
            Self::AlignmentActual => &[ErrorCode::PhoalnPhoReconstructionMismatch],
            Self::AlignmentCount => &[ErrorCode::PhoalnSlotCountMismatch],
            Self::AlignmentPausePosition => &[ErrorCode::PhoalnOneSidedPause],
            Self::IntervalGrammar => &[
                ErrorCode::InvalidDependentTier,
                ErrorCode::UnparsableContent,
            ],
            Self::IntervalElements => &[ErrorCode::PhointPhoneReconstructionMismatch],
            Self::IntervalDuration => &[ErrorCode::PhointBulletInvalid],
            Self::IntervalOrder => &[ErrorCode::PhointIntervalNotMonotonic],
            Self::IntervalBounds => &[ErrorCode::PhointMediaBoundsViolation],
            Self::IntervalCount => &[ErrorCode::PhointGroupCountMismatch],
            Self::SourceWords => &[ErrorCode::PhonSourceMalformed],
        }
    }

    /// The codes among [`Self::codes`] that are not specific to the Phon
    /// tiers: ordinary CHAT tier diagnostics a grammar rule is reported
    /// with when a companion line is retained as text or declares nothing.
    pub const GENERAL_CHAT_CODES: &'static [ErrorCode] = &[
        ErrorCode::InvalidDependentTier,
        ErrorCode::UnparsableContent,
    ];

    /// Every code only a check on the Phon tiers reports, each once: the
    /// codes of every rule, in rule order, without the general CHAT codes.
    #[must_use]
    pub fn phon_specific_codes() -> Vec<ErrorCode> {
        let mut codes = Vec::new();
        for code in Self::ALL
            .iter()
            .flat_map(|rule| rule.codes())
            .filter(|code| !Self::GENERAL_CHAT_CODES.contains(code))
        {
            if !codes.contains(code) {
                codes.push(*code);
            }
        }
        codes
    }
}

/// The number alone, as the specification writes it: `N.M`.
impl fmt::Display for PhonRule {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}.{}", self.section(), self.item())
    }
}

/// A rule as a diagnostic message cites it: `Phon rule N.M`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PhonRuleCitation(PhonRule);

impl PhonRuleCitation {
    /// The words that precede the number in every citation.
    pub const PREFIX: &'static str = "Phon rule ";
}

impl fmt::Display for PhonRuleCitation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}{}", Self::PREFIX, self.0)
    }
}

// ---------------------------------------------------------------------------
// Source tiers
// ---------------------------------------------------------------------------

/// One of the two source tiers a companion reads, as a type.
///
/// A value tagged with a source (admitted source words, a position in the
/// tier) cannot be passed where the other source's value belongs: `%mod`
/// words and `%pho` words have the same representation and different types.
///
/// Sealed: [`ModSource`] and [`PhoSource`] are the only two.
pub trait PhonSource: sealed::Sealed + 'static {
    /// The index space of this tier's items.
    type Index: PhonItemIndex;
    /// The tier, as a value.
    const TIER: PhoTierType;
    /// How a main-tier alignment diagnostic names this tier.
    const TIER_NAME: &'static str;
    /// The main-tier alignment code when this tier has too few items.
    const COUNT_TOO_FEW: ErrorCode;
    /// The main-tier alignment code when this tier has too many items.
    const COUNT_TOO_MANY: ErrorCode;
    /// What to do about too few items.
    const SUGGESTION_TOO_FEW: &'static str;
    /// What to do about too many items.
    const SUGGESTION_TOO_MANY: &'static str;
}

/// The index space of a `%mod` or `%pho` tier's items.
///
/// Sealed: [`ModItemIndex`] and [`PhoItemIndex`] are the only two, so a
/// type generic over "a position in a phonology tier" (the main-tier
/// alignment [`PhonologyAlignment`](crate::alignment::PhonologyAlignment))
/// cannot be instantiated with any other index.
pub trait PhonItemIndex:
    sealed::Sealed + From<usize> + Into<usize> + Copy + PartialEq + 'static
{
}

impl sealed::Sealed for ModItemIndex {}
impl sealed::Sealed for PhoItemIndex {}
impl PhonItemIndex for ModItemIndex {}
impl PhonItemIndex for PhoItemIndex {}

/// The `%mod` tier as a companion's source: the model (target) form.
pub enum ModSource {}

/// The `%pho` tier as a companion's source: the actual (produced) form.
pub enum PhoSource {}

impl sealed::Sealed for ModSource {}
impl sealed::Sealed for PhoSource {}

impl PhonSource for ModSource {
    type Index = ModItemIndex;
    const TIER: PhoTierType = PhoTierType::Mod;
    const TIER_NAME: &'static str = "%mod tier";
    const COUNT_TOO_FEW: ErrorCode = ErrorCode::ModCountMismatchTooFew;
    const COUNT_TOO_MANY: ErrorCode = ErrorCode::ModCountMismatchTooMany;
    const SUGGESTION_TOO_FEW: &'static str =
        "Add phonological tokens to %mod tier to match main tier words";
    const SUGGESTION_TOO_MANY: &'static str = "Remove extra phonological tokens from %mod tier";
}

impl PhonSource for PhoSource {
    type Index = PhoItemIndex;
    const TIER: PhoTierType = PhoTierType::Pho;
    const TIER_NAME: &'static str = "%pho tier";
    const COUNT_TOO_FEW: ErrorCode = ErrorCode::PhoCountMismatchTooFew;
    const COUNT_TOO_MANY: ErrorCode = ErrorCode::PhoCountMismatchTooMany;
    const SUGGESTION_TOO_FEW: &'static str =
        "Add phonological tokens to %pho tier to match main tier words";
    const SUGGESTION_TOO_MANY: &'static str = "Remove extra phonological tokens from %pho tier";
}

/// The source tiers one companion kind is bound to, as a value.
///
/// Two variants because those are the two shapes the specification has: a
/// companion reads one source, or it reads the model and the actual form
/// together. There is no companion without a source, so no empty case.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PhonSources {
    /// The companion reads this one tier.
    One(PhoTierType),
    /// The companion reads `%mod` and `%pho` together.
    ModelAndActual,
}

impl PhonSources {
    /// The first source named: the only one, or the model.
    pub(crate) const fn first(self) -> PhoTierType {
        match self {
            Self::One(tier) => tier,
            Self::ModelAndActual => PhoTierType::Mod,
        }
    }

    /// Every source named, the model before the actual form.
    pub(crate) fn tiers(self) -> impl Iterator<Item = PhoTierType> {
        let (first, second) = match self {
            Self::One(tier) => (tier, None),
            Self::ModelAndActual => (PhoTierType::Mod, Some(PhoTierType::Pho)),
        };
        std::iter::once(first).chain(second)
    }

    /// Whether `holds` is true of every source named.
    pub(crate) fn all(self, holds: impl Fn(PhoTierType) -> bool) -> bool {
        match self {
            Self::One(tier) => holds(tier),
            Self::ModelAndActual => holds(PhoTierType::Mod) && holds(PhoTierType::Pho),
        }
    }
}

/// The sources as a message names them: `%mod`, `%pho` or `%mod/%pho`.
impl fmt::Display for PhonSources {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::One(tier) => formatter.write_str(tier.prefix()),
            Self::ModelAndActual => write!(
                formatter,
                "{}/{}",
                PhoTierType::Mod.prefix(),
                PhoTierType::Pho.prefix()
            ),
        }
    }
}

/// A type-level set of source tiers: one source, or the model and actual
/// pair. Its value-level reading is [`PhonSources`].
pub(crate) trait PhonSourceSet {
    /// The same set, as a value.
    const SET: PhonSources;
}

impl<S: PhonSource> PhonSourceSet for S {
    const SET: PhonSources = PhonSources::One(S::TIER);
}

impl PhonSourceSet for (ModSource, PhoSource) {
    const SET: PhonSources = PhonSources::ModelAndActual;
}

// ---------------------------------------------------------------------------
// Relations
// ---------------------------------------------------------------------------

/// One Phon companion tier as a type: its kind, the section grammar its
/// body must satisfy, and the two [`DependentTier`] variants that hold it.
///
/// The two syllabification tiers share a grammar and are still two relations,
/// because they are two tiers: a line retained for `%modsyl` is not a
/// `%phosyl` line, and a `%modsyl` word is not bound to a `%pho` item. Sealed:
/// the four relations of the table below are the only implementations.
pub trait PhonRelation: sealed::Sealed + Sized + 'static {
    /// The companion tier.
    const KIND: PhonTierKind;
    /// The section grammar of its body.
    type Grammar: PhonBodyGrammar;
    /// The parsed tier, whose body holds what the section grammar parses.
    type Tier: PhonCompanionTier<Item = <Self::Grammar as PhonBodyGrammar>::Item>;

    /// A parsed tier of this relation, as the [`DependentTier`] variant
    /// that holds it.
    fn parsed_tier(tier: Self::Tier) -> DependentTier;

    /// A refused line of this relation, as the recovery variant that holds
    /// it.
    fn refused_tier(refused: RefusedPhonTier<Self>) -> DependentTier;

    /// The companion of this relation, when `role` is one.
    fn select(role: PhonCompanionRole<'_>) -> Option<PhonCompanion<'_, Self>>;
}

/// The source tiers a relation reads.
///
/// This is the one table of companion
/// sources: [`PhonTierKind::sources`], the parse-health gates and the
/// admission's source lookups are all derived from the `sources` entries of
/// the table below.
pub(crate) trait BoundRelation: PhonRelation {
    /// The source tier, or the model and actual pair.
    type Sources: PhonSourceSet;
}

/// Declares the four relations from ONE table, so that everything that pairs
/// a companion kind with something else is generated from the same row:
///
/// - the relation type and its [`PhonRelation`] and [`BoundRelation`] impls;
/// - [`PhonCompanionRole`] and [`DependentTier::phon_companion_role`], the
///   one reading of a `DependentTier` variant as a companion tier;
/// - [`PhonTierKind::sources`], [`PhonTierKind::health_tier`],
///   [`PhonTierKind::binding_health_tiers`] and [`PhonTierKind::lower`];
/// - the three stopping rules of the kind, in evaluation order:
///   [`PhonTierKind::presence_rule`], [`PhonTierKind::group_pause_rule`]
///   and [`PhonTierKind::grammar_rule`];
/// - the code and wording of a tier of the kind that declares nothing
///   (`PhonTierKind::empty_body`).
///
/// A row names its variant once (`Modsyl`), and that one identifier is the
/// `PhonTierKind` variant, the parsed `DependentTier` variant, the
/// parse-health domain and the role variant. The recovery variant is checked
/// by its payload type, which carries the relation. So no row can pair one
/// tier's parsed variant with another tier's relation and still compile,
/// and there is no second table to keep in step.
macro_rules! phon_relations {
    ($(
        $(#[$doc:meta])*
        $relation:ident {
            tier: $variant:ident($tier:ty),
            refused: $refused:ident,
            grammar: $grammar:ty,
            sources: $sources:ty,
            rules: {
                presence: $presence:ident,
                group_pause: $group_pause:ident,
                grammar: $grammar_rule:ident $(,)?
            },
            empty_body: ($empty_code:ident, $empty_says:literal) $(,)?
        }
    )+) => {
        $(
            $(#[$doc])*
            #[derive(Clone, Copy, Debug, PartialEq, Eq)]
            pub enum $relation {}

            impl sealed::Sealed for $relation {}

            impl PhonRelation for $relation {
                const KIND: PhonTierKind = PhonTierKind::$variant;
                type Grammar = $grammar;
                type Tier = $tier;

                fn parsed_tier(tier: $tier) -> DependentTier {
                    DependentTier::$variant(tier)
                }

                fn refused_tier(refused: RefusedPhonTier<Self>) -> DependentTier {
                    DependentTier::$refused(refused)
                }

                fn select(role: PhonCompanionRole<'_>) -> Option<PhonCompanion<'_, Self>> {
                    // A yes-or-no question about one variant, not a
                    // classification: every other role is simply not this
                    // relation's.
                    if let PhonCompanionRole::$variant(companion) = role {
                        Some(companion)
                    } else {
                        None
                    }
                }
            }

            impl BoundRelation for $relation {
                type Sources = $sources;
            }
        )+

        /// What a dependent tier is to the Phon companion family: a tier of
        /// one of the four relations, parsed or refused, or no companion.
        ///
        /// Built only by [`DependentTier::phon_companion_role`].
        pub enum PhonCompanionRole<'a> {
            $(
                $(#[$doc])*
                $variant(PhonCompanion<'a, $relation>),
            )+
            /// Any other tier, the two source tiers `%mod` and `%pho`
            /// included.
            NotCompanion,
        }

        impl DependentTier {
            /// This tier as a Phon companion tier.
            ///
            /// The one place a `DependentTier` variant is read as a
            /// companion and paired with its relation. The match is
            /// exhaustive, so a new variant has to say here whether it is
            /// one.
            pub const fn phon_companion_role(&self) -> PhonCompanionRole<'_> {
                match self {
                    $(
                        Self::$variant(tier) => {
                            PhonCompanionRole::$variant(PhonCompanion::of_parsed(tier))
                        }
                        Self::$refused(refused) => {
                            PhonCompanionRole::$variant(PhonCompanion::of_refused(refused))
                        }
                    )+
                    Self::Mor(_)
                    | Self::UnparsedMor(_)
                    | Self::UnparsedGra(_)
                    | Self::UnparsedPho(_)
                    | Self::UnparsedMod(_)
                    | Self::UnparsedSin(_)
                    | Self::UnparsedWor(_)
                    | Self::UnreadableText(_)
                    | Self::Gra(_)
                    | Self::Pho(_)
                    | Self::Mod(_)
                    | Self::Sin(_)
                    | Self::Act(_)
                    | Self::Cod(_)
                    | Self::Add(_)
                    | Self::Com(_)
                    | Self::Exp(_)
                    | Self::Gpx(_)
                    | Self::Int(_)
                    | Self::Sit(_)
                    | Self::Spa(_)
                    | Self::Alt(_)
                    | Self::Coh(_)
                    | Self::Def(_)
                    | Self::Eng(_)
                    | Self::Err(_)
                    | Self::Fac(_)
                    | Self::Flo(_)
                    | Self::Gls(_)
                    | Self::Ort(_)
                    | Self::Par(_)
                    | Self::Tim(_)
                    | Self::Wor(_)
                    | Self::UserDefined(_)
                    | Self::Unsupported(_) => PhonCompanionRole::NotCompanion,
                }
            }
        }

        impl PhonTierKind {
            /// The source tiers this companion is bound to.
            pub(crate) const fn sources(self) -> PhonSources {
                match self {
                    $(
                        Self::$variant => {
                            <<$relation as BoundRelation>::Sources as PhonSourceSet>::SET
                        }
                    )+
                }
            }

            /// The parse-health domain that says whether this tier was
            /// recovered.
            pub(crate) const fn health_tier(self) -> ParseHealthTier {
                match self {
                    $( Self::$variant => ParseHealthTier::$variant, )+
                }
            }

            /// The rule that requires this companion's source tiers to be
            /// present. First in the specification's evaluation order.
            pub const fn presence_rule(self) -> PhonRule {
                match self {
                    $( Self::$variant => PhonRule::$presence, )+
                }
            }

            /// The rule that forbids a pause inside a phonetic group of a
            /// source. Second in the evaluation order.
            pub const fn group_pause_rule(self) -> PhonRule {
                match self {
                    $( Self::$variant => PhonRule::$group_pause, )+
                }
            }

            /// The grammar rule of this companion's section. Third in the
            /// evaluation order.
            pub const fn grammar_rule(self) -> PhonRule {
                match self {
                    $( Self::$variant => PhonRule::$grammar_rule, )+
                }
            }

            /// The code a tier of this kind that declares nothing is
            /// reported with, under its grammar rule, and what the message
            /// says of the tier (the words after its label).
            pub(crate) const fn empty_body(self) -> (ErrorCode, &'static str) {
                match self {
                    $( Self::$variant => (ErrorCode::$empty_code, $empty_says), )+
                }
            }

            /// The parse-health domains a binding of this companion
            /// depends on: the companion's own, then each source tier's,
            /// the model before the actual form. Read from the relation
            /// table, like the gate that consults them
            /// (`ParseHealthState::can_bind_phon_companion`).
            pub fn binding_health_tiers(self) -> impl Iterator<Item = ParseHealthTier> {
                std::iter::once(self.health_tier())
                    .chain(self.sources().tiers().map(PhoTierType::health_tier))
            }

            /// Lower one Phon companion line into the shared model.
            ///
            /// This is the only route from a companion line to a
            /// [`DependentTier`], and it is total: every line comes back as
            /// exactly one tier, so no line can vanish from the model or
            /// from a roundtrip.
            ///
            /// - A clean line whose body satisfies the section grammar is
            ///   the parsed tier; a clean line with no body is the parsed
            ///   tier that declares nothing.
            /// - Any other line of this kind is the matching recovery
            ///   variant carrying its typed refusal. Nothing is reported
            ///   for it here: the backend reports its own syntax damage,
            ///   and validation reports the Phon rule.
            /// - A line that does not carry this kind's label is a defect
            ///   of the calling backend, which chose the kind. It is
            ///   reported to `errors` as an internal error and the line
            ///   becomes the unreadable-text marker under the label it
            ///   carries. Both backends therefore keep the same slot and
            ///   report the same diagnostic for it.
            ///
            /// `line` is the complete observed tier line (prefix and ending
            /// included) with the tier's location.
            pub fn lower(
                self,
                line: ObservedTierLine<'_>,
                syntax: PhonLineSyntax,
                errors: &(impl ErrorSink + ?Sized),
            ) -> DependentTier {
                match self {
                    $( Self::$variant => lower_line::<$relation>(line, syntax, errors), )+
                }
            }
        }
    };
}

phon_relations! {
    /// `%modsyl` syllabifies `%mod`.
    ModsylRelation {
        tier: Modsyl(SylTier<ModsylRelation>),
        refused: UnparsedModsyl,
        grammar: SylGrammar,
        sources: ModSource,
        rules: {
            presence: SylSource,
            group_pause: SylGroupPause,
            grammar: SylGrammar,
        },
        empty_body: (SylUnitMalformed, "contains no syllabification words"),
    }
    /// `%phosyl` syllabifies `%pho`.
    PhosylRelation {
        tier: Phosyl(SylTier<PhosylRelation>),
        refused: UnparsedPhosyl,
        grammar: SylGrammar,
        sources: PhoSource,
        rules: {
            presence: SylSource,
            group_pause: SylGroupPause,
            grammar: SylGrammar,
        },
        empty_body: (SylUnitMalformed, "contains no syllabification words"),
    }
    /// `%phoaln` aligns the phones of `%mod` with those of `%pho`.
    PhoalnRelation {
        tier: Phoaln(PhoalnTier),
        refused: UnparsedPhoaln,
        grammar: PhoalnGrammar,
        sources: (ModSource, PhoSource),
        rules: {
            presence: AlignmentSources,
            group_pause: AlignmentGroupPause,
            grammar: AlignmentGrammar,
        },
        empty_body: (PhoalnPairMalformed, "requires nonempty words of alignment pairs"),
    }
    /// `%phoint` times the elements of `%pho`.
    PhointRelation {
        tier: Phoint(PhointTier),
        refused: UnparsedPhoint,
        grammar: PhointGrammar,
        sources: PhoSource,
        rules: {
            presence: IntervalSource,
            group_pause: IntervalGroupPause,
            grammar: IntervalGrammar,
        },
        empty_body: (UnparsableContent, "requires nonempty groups of text and bullet pairs"),
    }
}

/// One of the two syllabification relationships: `%modsyl` to `%mod`, or
/// `%phosyl` to `%pho`.
///
/// Code generic over a syllabification relationship cannot bind a `%modsyl`
/// word to a `%pho` position, or report it with the other tier's code: the
/// companion, its one source, the source's index space and the codes arrive
/// together or not at all.
pub(crate) trait SylRelation:
    SyllabifiedRelation
    + PhonRelation<Grammar = SylGrammar, Tier = SylTier<Self>>
    + BoundRelation<Sources: PhonSource>
{
    /// Phon rule 1.4 for this relationship.
    const COUNT_MISMATCH: ErrorCode;
    /// Phon rule 1.3 for this relationship.
    const RECONSTRUCTION_MISMATCH: ErrorCode;
}

/// One of the two syllabification relationships, as the public parameter of
/// [`SylTier`]. Sealed: `%modsyl` ([`ModsylRelation`]) and `%phosyl`
/// ([`PhosylRelation`]) are the only implementations.
pub trait SyllabifiedRelation: PhonRelation {
    /// The schema definition name of this relation's tier.
    const TIER_SCHEMA_NAME: &'static str;
}

impl SyllabifiedRelation for ModsylRelation {
    const TIER_SCHEMA_NAME: &'static str = "ModsylTier";
}

impl SyllabifiedRelation for PhosylRelation {
    const TIER_SCHEMA_NAME: &'static str = "PhosylTier";
}

impl SylRelation for ModsylRelation {
    const COUNT_MISMATCH: ErrorCode = ErrorCode::ModsylModCountMismatch;
    const RECONSTRUCTION_MISMATCH: ErrorCode = ErrorCode::ModsylReconstructionMismatch;
}

impl SylRelation for PhosylRelation {
    const COUNT_MISMATCH: ErrorCode = ErrorCode::PhosylPhoCountMismatch;
    const RECONSTRUCTION_MISMATCH: ErrorCode = ErrorCode::PhosylReconstructionMismatch;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Phon-specific codes are the nineteen codes E725 to E727, E735
    /// to E746 and E771 to E774, with none repeated and no general code.
    /// Guards: The Phon code inventory contains nineteen unique specific codes and excludes general
    ///   CHAT codes.
    /// Kind: contract
    /// Not a type: Sealed Phon relations and generated rule variants carry tier identity and source
    ///   tags through every consumer. The actual table-to-inventory projection must preserve
    ///   membership and uniqueness across generated metadata.
    /// State: none
    /// Concurrency: none
    #[test]
    fn the_phon_specific_codes_are_each_listed_once() {
        let codes = PhonRule::phon_specific_codes();
        assert_eq!(codes.len(), 19, "{codes:?}");
        for (position, code) in codes.iter().enumerate() {
            assert!(!codes[..position].contains(code), "{code:?} repeated");
            assert!(!PhonRule::GENERAL_CHAT_CODES.contains(code));
        }
        // Every rule can be reported.
        assert!(PhonRule::ALL.iter().all(|rule| !rule.codes().is_empty()));
    }

    /// Guards: Rule numbers and citations emit the intended section/item labels.
    /// Kind: transcript
    /// Not a type: Sealed Phon relations and generated rule variants carry tier identity and source
    ///   tags through every consumer. The concrete 1.1, 2.7 and Phon rule 3.8 strings remain
    ///   diagnostic output contracts.
    /// State: none
    /// Concurrency: none
    #[test]
    fn a_rule_is_written_and_cited_by_its_section_and_item() {
        assert_eq!(PhonRule::SylGrammar.to_string(), "1.1");
        assert_eq!(PhonRule::AlignmentGroupPause.to_string(), "2.7");
        assert_eq!(
            PhonRule::IntervalGroupPause.citation().to_string(),
            "Phon rule 3.8"
        );
    }

    /// Guards: Source sets display mod, pho and ordered mod/pho labels.
    /// Kind: transcript
    /// Not a type: Sealed Phon relations and generated rule variants carry tier identity and source
    ///   tags through every consumer. Sealed source types establish identity while rendering the
    ///   requested names and order remains observable.
    /// State: none
    /// Concurrency: none
    #[test]
    fn the_source_set_is_named_as_messages_name_it() {
        assert_eq!(PhonTierKind::Modsyl.sources().to_string(), "%mod");
        assert_eq!(PhonTierKind::Phoint.sources().to_string(), "%pho");
        assert_eq!(PhonTierKind::Phoaln.sources().to_string(), "%mod/%pho");
        assert_eq!(PhonTierKind::Phoaln.sources().first(), PhoTierType::Mod);
    }
}
