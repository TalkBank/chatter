//! Utterance-scoped validation orchestration.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Participants_Header>
//!
//! This module acts as the canonical entrypoint for main-tier + dependent-tier
//! validation for a single utterance so callers (for example parsers or aligners)
//! can retain a single `ValidationContext`.

use super::Utterance;
use crate::ErrorSink;
use crate::validation::Validate;
use crate::validation::ValidationContext;
use crate::validation::utterance::{PhonAdmission, PhonFindings};

/// Where an utterance's Phon diagnostics come from during validation.
///
/// The carried variant holds the findings of the alignment phase's Phon
/// admission of this same utterance: the phase pairs each utterance with its
/// own findings, in one pass over a file nothing can edit in between.
enum PhonEvidence<'u> {
    /// Nothing was carried: admit the companion tiers now.
    Admit(&'u Utterance),
    /// The alignment phase admitted them; absence means it found nothing.
    Carried(&'u Utterance, Option<PhonFindings>),
}

impl<'u> PhonEvidence<'u> {
    const fn utterance(&self) -> &'u Utterance {
        match self {
            Self::Admit(utterance) | Self::Carried(utterance, _) => utterance,
        }
    }

    fn report(self, errors: &impl ErrorSink) {
        match self {
            Self::Admit(utterance) => PhonAdmission::validate(utterance, errors),
            Self::Carried(_, Some(findings)) => findings.report(errors),
            Self::Carried(_, None) => {}
        }
    }
}

impl Validate for Utterance {
    /// Performs utterance-local validation checks and reports diagnostics.
    ///
    /// This pass handles speaker consistency, main-tier structure, dependent-tier
    /// invariants, and already-computed alignment diagnostics for the utterance.
    /// Rule ordering is deliberate: foundational parse/speaker issues are
    /// reported first so later tier-level diagnostics have clearer context.
    ///
    /// The Phon companion tiers are admitted here, from the tiers as they
    /// now stand.
    fn validate(&self, context: &ValidationContext, errors: &impl ErrorSink) {
        Self::validate_with_phon(PhonEvidence::Admit(self), context, errors);
    }
}

impl Utterance {
    /// The one utterance validation pass. `phon` says where the Phon
    /// diagnostics come from: a fresh admission, or the findings of the
    /// alignment computation that has just run on this utterance.
    fn validate_with_phon(
        phon: PhonEvidence<'_>,
        context: &ValidationContext,
        errors: &impl ErrorSink,
    ) {
        let observed = crate::validation::utterance::ObservedUtterance::of(phon.utterance());
        let utterance = observed.utterance();
        // Membership is declaration evidence, independent of ID enrichment.
        if context
            .shared()
            .participant_roster()
            .membership(&utterance.main.speaker)
            == crate::model::SpeakerMembership::Undeclared
        {
            let speaker_str = utterance.main.speaker.as_str();
            errors.report(
                crate::ParseError::at_location(
                    crate::ErrorCode::SpeakerNotDefined,
                    utterance.main.speaker_location,
                    format!(
                        "Speaker '{speaker_str}' used on main tier but not declared in @Participants"
                    ),
                )
                .with_suggestion(format!(
                    "Add '{speaker_str}' to the @Participants line, or correct the speaker code on this utterance"
                )),
            );
        }

        // Main-tier lexical and structural checks. The context learns
        // whether THIS utterance's main tier was parse-recovered, so
        // content-structure claims (E305/E306) do not fire over content the
        // parser never materialized.
        let main_context =
            context
                .clone()
                .with_main_tier_parse(crate::validation::MainTierParse::of_health(
                    observed.health(),
                ));
        utterance.main.validate(&main_context, errors);

        crate::validation::utterance::check_markup(utterance, errors);

        crate::validation::utterance::check_spacing(utterance, errors);

        let content =
            crate::validation::utterance::check_dependent_tier_structure(&observed, errors);

        // Phon companion tiers (`%modsyl`, `%phosyl`, `%phoaln`, `%phoint`):
        // admission in the specification's order (presence, group pause,
        // grammar), then every content, count and timing rule, then the
        // warning for each companion whose comparison was skipped for want
        // of parse trust. This pass states every Phon diagnostic; the stored
        // alignment diagnostics below hold none.
        //
        // The admission runs once: here, unless this utterance's alignments
        // were computed a moment ago and that admission's findings carried.
        phon.report(errors);

        // The stored diagnostics of the main-tier and `%mor`/`%gra`
        // alignments, collected when alignments were last computed.
        for diagnostic in utterance.alignment_errors() {
            errors.report(diagnostic.clone());
        }

        content.report(context, errors);
    }
}

impl Utterance {
    /// Validate an utterance whose alignments the alignment phase computed,
    /// reporting `findings`, the Phon findings of that same computation.
    pub(crate) fn validate_aligned(
        &self,
        findings: Option<PhonFindings>,
        context: &ValidationContext,
        errors: &impl ErrorSink,
    ) {
        Self::validate_with_phon(PhonEvidence::Carried(self, findings), context, errors);
    }
}
