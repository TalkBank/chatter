//! Source-bound dependent-tier inventory and ordered validation.

use std::collections::HashSet;

use smallvec::SmallVec;

use crate::model::dependent_tier::{
    DependentTier, DependentTierKey, DependentTierLabelKind, GraStructure, GraTier,
    UnsupportedDependentTier, UnsupportedTim, WorTier,
};
use crate::model::{ParseHealthTier, Utterance};
use crate::validation::{Validate, ValidationContext};
use crate::{ErrorCode, ErrorSink, ParseError};

use super::gra_relation_vocabulary::check_gra_relation_vocabulary;

enum MorphologyAvailability {
    Missing,
    ParseUncertain,
    Declared,
}

enum GraTiers<'a> {
    Missing,
    RetainedSource,
    Parsed {
        first: &'a GraTier,
        additional: Vec<&'a GraTier>,
    },
}

impl<'a> GraTiers<'a> {
    fn retain_source(&mut self) {
        if matches!(self, Self::Missing) {
            *self = Self::RetainedSource;
        }
    }

    fn add_parsed(&mut self, tier: &'a GraTier) {
        match self {
            Self::Missing | Self::RetainedSource => {
                *self = Self::Parsed {
                    first: tier,
                    additional: Vec::new(),
                };
            }
            Self::Parsed { additional, .. } => additional.push(tier),
        }
    }

    fn parsed(&self) -> impl Iterator<Item = &'a GraTier> + '_ {
        let (first, additional) = match self {
            Self::Parsed { first, additional } => (Some(*first), additional.as_slice()),
            Self::Missing | Self::RetainedSource => (None, &[][..]),
        };
        first.into_iter().chain(additional.iter().copied())
    }
}

/// Whether an utterance carries morphosyntax (`%mor` or `%gra`, read or
/// not), and the first such tier's place: the one fact the terminator edge
/// below needs, recorded in the inventory walk that already visits every
/// tier, so no later pass looks for these tiers again.
enum Morphosyntax {
    /// Neither `%mor` nor `%gra`.
    Absent,
    /// At least one, the first at this place.
    Carried(crate::Location),
}

impl Morphosyntax {
    /// Note a `%mor` or `%gra` tier at `location`; the first one is kept.
    fn record(&mut self, location: crate::Location) {
        if matches!(self, Self::Absent) {
            *self = Self::Carried(location);
        }
    }
}

/// E707 when an utterance whose main tier has no terminator carries `%mor`
/// or `%gra` in any form. The CHAT manual's MOR rules preserve the
/// utterance's delimiter on `%mor` (and `%gra` gives it a relation), so the
/// morphosyntactic tiers exist only for a terminated utterance: a CA
/// utterance written without one carries neither, whether its `%mor` invents
/// a period (CLAN CHECK rejects it, error 140) or honestly has none (CHECK
/// accepts it under its CA waiver of delimiters; Chatter is stricter, as CA
/// transcripts are not given `%mor`). This is the single edge that reads
/// the main tier's terminator for these tiers; the tiers' own checks (E305
/// for an unterminated `%mor` body, E716 for a different terminator) are
/// about their content, not this presence.
fn check_morphosyntax_needs_terminator(
    utterance: &Utterance,
    morphosyntax: Morphosyntax,
    errors: &impl ErrorSink,
) {
    match (&utterance.main.content.terminator, morphosyntax) {
        (Some(_), _) | (None, Morphosyntax::Absent) => {}
        (None, Morphosyntax::Carried(location)) => errors.report(
            ParseError::at_location(
                ErrorCode::MorTerminatorPresenceMismatch,
                location,
                "%mor and %gra need an utterance with a terminator, and this main tier has none",
            )
            .with_label_at(utterance.main.location, "Main tier")
            .with_suggestion(
                "Remove %mor and %gra from this utterance (a CA transcript is not given them), or end the main tier with its terminator",
            ),
        ),
    }
}

/// The original tier sequence after duplicate, vocabulary, presence, graph
/// and local WOR checks. Its later checks straddle alignment reporting.
pub(crate) struct DependentTierContents<'a>(&'a Utterance);

pub(crate) fn check_dependent_tier_structure<'a>(
    observed: &super::ObservedUtterance<'a>,
    errors: &impl ErrorSink,
) -> DependentTierContents<'a> {
    let utterance = observed.utterance();
    let mut seen = HashSet::<DependentTierKey<'_>>::new();
    let mut gra = GraTiers::Missing;
    let mut word_timing = SmallVec::<[&WorTier; 1]>::new();
    let mut morphosyntax = Morphosyntax::Absent;
    let mut mor = if observed.health().is_tier_tainted(ParseHealthTier::Mor) {
        MorphologyAvailability::ParseUncertain
    } else {
        MorphologyAvailability::Missing
    };

    for entry in &utterance.dependent_tiers {
        let tier = &entry.tier;
        if !seen.insert(tier.key()) {
            let kind = tier.kind();
            errors.report(
                ParseError::at_location(
                    ErrorCode::DuplicateDependentTier,
                    tier.location(),
                    format!(
                        "Duplicate dependent tier: %{kind} appears more than once for this utterance"
                    ),
                )
                .with_suggestion(format!("Remove or merge the duplicate %{kind} tier")),
            );
        }
        match tier {
            DependentTier::Gra(gra_tier) => {
                morphosyntax.record(tier.location());
                gra.add_parsed(gra_tier);
            }
            DependentTier::UnparsedGra(_) => {
                morphosyntax.record(tier.location());
                gra.retain_source();
            }
            DependentTier::Mor(_) | DependentTier::UnparsedMor(_) => {
                morphosyntax.record(tier.location());
                mor = MorphologyAvailability::Declared;
            }
            DependentTier::Wor(tier) => word_timing.push(tier),
            DependentTier::UnparsedPho(_)
            | DependentTier::UnparsedMod(_)
            | DependentTier::UnparsedSin(_)
            | DependentTier::UnparsedWor(_)
            | DependentTier::UnparsedPhoaln(_)
            | DependentTier::UnparsedModsyl(_)
            | DependentTier::UnparsedPhosyl(_)
            | DependentTier::UnparsedPhoint(_)
            | DependentTier::UnreadableText(_)
            | DependentTier::Pho(_)
            | DependentTier::Mod(_)
            | DependentTier::Sin(_)
            | DependentTier::Act(_)
            | DependentTier::Cod(_)
            | DependentTier::Add(_)
            | DependentTier::Com(_)
            | DependentTier::Exp(_)
            | DependentTier::Gpx(_)
            | DependentTier::Int(_)
            | DependentTier::Sit(_)
            | DependentTier::Spa(_)
            | DependentTier::Alt(_)
            | DependentTier::Coh(_)
            | DependentTier::Def(_)
            | DependentTier::Eng(_)
            | DependentTier::Err(_)
            | DependentTier::Fac(_)
            | DependentTier::Flo(_)
            | DependentTier::Modsyl(_)
            | DependentTier::Phosyl(_)
            | DependentTier::Phoaln(_)
            | DependentTier::Phoint(_)
            | DependentTier::Gls(_)
            | DependentTier::Ort(_)
            | DependentTier::Par(_)
            | DependentTier::Tim(_)
            | DependentTier::UserDefined(_)
            | DependentTier::Unsupported(_) => {}
        }
    }
    check_morphosyntax_needs_terminator(utterance, morphosyntax, errors);
    for tier in gra.parsed() {
        check_gra_relation_vocabulary(tier, errors);
    }
    if !matches!(gra, GraTiers::Missing) && matches!(mor, MorphologyAvailability::Missing) {
        errors.report(
            ParseError::at_location(
                ErrorCode::GraWithoutMor,
                utterance.main.location,
                "%gra tier requires %mor tier to be present",
            )
            .with_suggestion("Add %mor tier before %gra, or remove %gra tier"),
        );
    }
    for tier in gra.parsed() {
        // Dropping a relation cannot create a second root or close a cycle.
        // Whole-tier checks also need evidence that no relation was dropped.
        let structure = GraStructure::analyze(tier);
        structure.report_monotone(errors);
        if let Some(whole) = structure.into_whole(utterance.alignment_errors()) {
            whole.validate_whole_tier(errors);
        }
    }
    for tier in word_timing {
        tier.validate_word_intervals(errors);
        // A `%wor` word is a word: an undeclared form marker (`he@llo`) is
        // E203 there as on the main tier. A parser that cannot read one
        // refuses the tier instead.
        for word in tier.words() {
            if let Some(diagnostic) = word
                .form_type()
                .and_then(|form| form.recovery_diagnostic(word.location))
            {
                errors.report(diagnostic);
            }
        }
    }
    DependentTierContents(utterance)
}

impl DependentTierContents<'_> {
    pub(crate) fn report(self, context: &ValidationContext, errors: &impl ErrorSink) {
        let mut timing = SmallVec::<[UnsupportedTim<'_>; 1]>::new();
        let mut unsupported = SmallVec::<[&UnsupportedDependentTier; 1]>::new();
        for entry in &self.0.dependent_tiers {
            // A refused Phon companion has no generic report here: its one
            // diagnostic comes from the Phon admission, in the spec's order.
            if let Some(location) = entry
                .tier
                .unparsed_recovery()
                .and_then(|recovery| recovery.generic_diagnostic_location())
            {
                errors.report(crate::ParseError::at_location(
                    crate::ErrorCode::UnparsableContent,
                    location,
                    format!(
                        "%{} source is unparsed; repair or regenerate this tier before validation",
                        entry.kind()
                    ),
                ));
            }
            if let Some((content, location)) = entry.tier.bullet_content() {
                let context = context
                    .clone()
                    .with_field_location(location.or(context.field_location));
                content.segments.validate(&context, errors);
            }
            if let DependentTier::Sin(tier) = &entry.tier {
                tier.validate(context, errors);
            }
            if let DependentTier::Flo(tier) = &entry.tier {
                check_flo_terminator(tier, context, errors);
            }
            if let DependentTier::Wor(tier) = &entry.tier {
                check_wor_terminator(tier, &self.0.main.content, errors);
            }
            // W111 reads the label alone, so a user-defined line whose body
            // could not be read is asked the same question as a parsed one.
            if let DependentTier::UserDefined(tier) = &entry.tier {
                crate::validation::check_commented_standard_tier(
                    &tier.label,
                    tier.location,
                    errors,
                );
            }
            if let DependentTier::UnreadableText(text) = &entry.tier
                && let DependentTierLabelKind::UserDefined(label) =
                    DependentTierLabelKind::of(text.label())
            {
                crate::validation::check_commented_standard_tier(&label, text.location(), errors);
            }
            if let Some(location) = entry.tier.empty_content_location() {
                crate::validation::check_dependent_tier_content(entry.kind(), location, errors);
            }

            if let DependentTier::Tim(tier) = &entry.tier {
                timing.extend(tier.unsupported());
            }
            if let DependentTier::Unsupported(tier) = &entry.tier {
                unsupported.push(tier);
            }
        }
        for finding in timing {
            finding.report(errors);
        }
        for tier in unsupported {
            errors.report(
                ParseError::at_location(
                    ErrorCode::UnsupportedDependentTier,
                    tier.location,
                    format!("Unsupported dependent tier '%{}'", tier.label),
                )
                .with_suggestion(
                    "Use a standard tier name (e.g., %mor, %gra) or prefix with 'x' for user-defined tiers (e.g., %xfoo)",
                ),
            );
        }
    }
}

/// E305 when a `%wor` tier ends in no terminator while its main tier has one.
/// `%wor` is generated from the main tier and mirrors it (the utterance's
/// words with their timing, ended as the utterance is ended), so it may lack
/// a terminator exactly when the main tier does, which only a CA transcript
/// allows. A main tier that lacks one where that is not allowed has its own
/// E305; its `%wor` adds none. CLAN CHECK requires the terminator outside CA
/// (its error 21).
fn check_wor_terminator(
    tier: &crate::model::WorTier,
    main: &crate::model::TierContent,
    errors: &impl ErrorSink,
) {
    match (&tier.terminator, &main.terminator) {
        (Some(_), _) | (None, None) => {}
        (None, Some(_)) => errors.report(
            ParseError::at_location(
                ErrorCode::MissingTerminator,
                tier.location,
                "%wor does not end with a terminator",
            )
            .with_suggestion("End %wor with the utterance's terminator, such as . ? or +..."),
        ),
    }
}

/// The terminator rules of a `%flo` tier. The flowing version of an
/// utterance is the utterance itself, rewritten free of transcription
/// conventions (the CHAT manual's Flow Tier), so it is one utterance with one
/// terminator, at its end:
///
/// - E305 when it ends in none (CLAN CHECK error 21). A CA transcript waives
///   it, as it waives the main tier's.
/// - E779 when a terminator character stands anywhere before that end
///   (`I wanna. go .`, `Mr. Smith`, `3.5`, `go . .`; CHECK errors 36 and 50),
///   in every mode. A pause is not a terminator (`(.)`, `(1.5)`, and one with
///   a separator comma written against it, `(.),`).
///
/// Both read the tier through [`crate::model::FlowReading`], so a media bullet after the
/// terminator (`go . •0_1000•`) is the utterance's timing, as on the main
/// tier, and neither hides the terminator nor counts as text after it. An
/// empty tier is E756's.
fn check_flo_terminator(
    tier: &crate::model::TextTier,
    context: &crate::validation::ValidationContext,
    errors: &impl ErrorSink,
) {
    let Some(reading) = crate::model::FlowReading::of(tier.as_str()) else {
        return;
    };
    match reading.terminator() {
        Some(_) => {}
        None => {
            if !context
                .shared()
                .conversation_mode()
                .has_effect(crate::model::CaOptionEffect::TerminatorRequirementWaived)
            {
                errors.report(
                    ParseError::at_location(
                        ErrorCode::MissingTerminator,
                        tier.location,
                        "%flo does not end with a terminator",
                    )
                    .with_suggestion(
                        "End the flowing version of the utterance with its terminator, such as . ? or +...",
                    ),
                );
            }
        }
    }
    if let Some(token) = reading.misplaced_terminator() {
        errors.report(
            ParseError::at_location(
                ErrorCode::FlowTierTerminatorNotAtEnd,
                tier.location,
                format!("%flo has a terminator before its end, in `{token}`"),
            )
            .with_suggestion(
                "Keep one terminator, at the end of %flo; write abbreviations without periods (Mr) and numbers in words",
            ),
        );
    }
}
