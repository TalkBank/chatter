//! Source-bound snapshots of the quiet metadata and fresh validation adapters.

use super::*;
use std::marker::PhantomData;
use talkbank_model::generated::phon_tier_labels::PhonTierKind;
use talkbank_model::model::AlignmentSet;
use talkbank_model::model::dependent_tier::PhonCompanionRole;
use talkbank_model::{ParseError, Utterance, ValidationContext};

pub(super) struct Quiet;
pub(super) struct Unexamined;
pub(super) struct Unknown;

struct NamedWarning {
    kind: PhonTierKind,
    diagnostic: ParseError,
}

/// Whether validation reported a source word that Phon rule 4.1 refuses
/// (E773). Rule 4.1 stops every companion built from that source, so its
/// outcome is `SourceUnavailable` even when every tier is parsed.
#[derive(Clone, Copy, PartialEq, Eq)]
enum SourceRefusal {
    NoneReported,
    Reported,
}

enum PhonWarnings {
    NoCompanions,
    Observed {
        warnings: Vec<NamedWarning>,
        source_refusal: SourceRefusal,
    },
}

impl PhonWarnings {
    fn entries(&self) -> &[NamedWarning] {
        match self {
            Self::NoCompanions => &[],
            Self::Observed { warnings, .. } => warnings,
        }
    }

    /// A refusal can be observed only where a companion asked for words.
    fn source_refusal(&self) -> SourceRefusal {
        match self {
            Self::NoCompanions => SourceRefusal::NoneReported,
            Self::Observed { source_refusal, .. } => *source_refusal,
        }
    }
}

pub(super) struct Reported<Origin> {
    warnings: PhonWarnings,
    origin: PhantomData<Origin>,
}

/// The only constructor computes metadata for this exact borrowed source.
/// The borrow prevents mutation while metadata and findings are inspected.
pub(super) struct Snapshot<'u, Findings = Quiet> {
    source: &'u Utterance,
    metadata: &'u AlignmentSet,
    context: &'u ValidationContext,
    findings: Findings,
}

impl<'u, Findings> Snapshot<'u, Findings> {
    pub(super) fn source(&self) -> &'u Utterance {
        self.source
    }

    pub(super) fn metadata(&self) -> &'u AlignmentSet {
        self.metadata
    }
}

impl<'u> Snapshot<'u> {
    pub(super) fn compute(source: &'u mut Utterance, context: &'u ValidationContext) -> Self {
        let health = source.parse_health();
        source.compute_alignments();
        assert_eq!(
            source.parse_health(),
            health,
            "metadata must retain input provenance"
        );
        Self {
            source,
            metadata: source.alignments().expect("computed metadata"),
            context,
            findings: Quiet,
        }
    }

    /// Consume the quiet phase, using fresh validation once for present companions.
    pub(super) fn report(self) -> Snapshot<'u, Reported<Unexamined>> {
        let warnings = match self.source.dependent_tiers.iter().find(|entry| {
            !matches!(
                entry.tier.phon_companion_role(),
                PhonCompanionRole::NotCompanion
            )
        }) {
            None => PhonWarnings::NoCompanions,
            Some(_) => {
                let found = ErrorCollector::new();
                talkbank_model::Validate::validate(self.source, self.context, &found);
                let found = found.into_vec();
                let source_refusal = if found
                    .iter()
                    .any(|diagnostic| diagnostic.code == ErrorCode::PhonSourceMalformed)
                {
                    SourceRefusal::Reported
                } else {
                    SourceRefusal::NoneReported
                };
                let warnings = found
                    .into_iter()
                    .filter_map(|diagnostic| {
                        if diagnostic.code != ErrorCode::AlignmentNotChecked {
                            return None;
                        }
                        let (_, named) = diagnostic.message.split_once("skipped ")?;
                        let (label, _) = named.split_once('↔')?;
                        let kind = PhonTierKind::from_label(label.strip_prefix('%')?)?;
                        Some(NamedWarning { kind, diagnostic })
                    })
                    .collect();
                PhonWarnings::Observed {
                    warnings,
                    source_refusal,
                }
            }
        };
        Snapshot {
            source: self.source,
            metadata: self.metadata,
            context: self.context,
            findings: Reported {
                warnings,
                origin: PhantomData,
            },
        }
    }
}

impl<'u> Snapshot<'u, Reported<Unexamined>> {
    pub(super) fn require_unknown(self) -> Snapshot<'u, Reported<Unknown>> {
        assert!(
            self.source.parse_health().is_unknown(),
            "wire input must withdraw provenance"
        );
        Snapshot {
            source: self.source,
            metadata: self.metadata,
            context: self.context,
            findings: Reported {
                warnings: self.findings.warnings,
                origin: PhantomData,
            },
        }
    }
}

impl<Origin> Snapshot<'_, Reported<Origin>> {
    pub(super) fn phon_warnings(&self) -> impl Iterator<Item = &ParseError> {
        self.findings
            .warnings
            .entries()
            .iter()
            .map(|warning| &warning.diagnostic)
    }

    pub(super) fn warning(&self, kind: PhonTierKind) -> &ParseError {
        let mut named = self
            .findings
            .warnings
            .entries()
            .iter()
            .filter(|warning| warning.kind == kind);
        let warning = named
            .next()
            .unwrap_or_else(|| panic!("missing warning for {kind:?}"));
        assert!(named.next().is_none(), "one warning for the first {kind:?}");
        &warning.diagnostic
    }
}

/// Whether a Phon relationship is not error-free. Every Phon diagnostic,
/// the skipped-binding warning included, is a finding of validation's Phon
/// admission, so none of them is among the stored alignment diagnostics.
pub(super) fn phon_rule_owned_by_validation(
    metadata: &talkbank_model::model::AlignmentSet,
) -> bool {
    !metadata.phon.is_error_free()
}

/// What the generic helpers below read from any alignment record: how many
/// rows it holds and which diagnostics it carries.
pub(super) trait AlignmentRecord {
    fn row_count(&self) -> usize;
    fn diagnostics(&self) -> &[talkbank_model::ParseError];
}

macro_rules! positional_alignment_record {
    ($($ty:ty),+ $(,)?) => {$(
        impl AlignmentRecord for $ty {
            fn row_count(&self) -> usize {
                talkbank_model::alignment::TierAlignmentResult::pairs(self).len()
            }
            fn diagnostics(&self) -> &[talkbank_model::ParseError] {
                talkbank_model::alignment::TierAlignmentResult::errors(self)
            }
        }
    )+};
}
positional_alignment_record!(
    talkbank_model::alignment::MorAlignment,
    talkbank_model::alignment::GraAlignment,
    talkbank_model::alignment::PhoAlignment,
    talkbank_model::alignment::ModAlignment,
    talkbank_model::alignment::SinAlignment,
);

/// What recovery may do to one Phon relationship, read from the outcome
/// itself: every outcome is its own case, none is folded into "no record".
///
/// Returns 1 when the tainted outcome is a skipped binding, the witness the
/// caller counts.
pub(super) fn tainted_phon_outcome<
    'a,
    B: PartialEq + std::fmt::Debug + talkbank_model::alignment::PhonBinding,
>(
    before: Option<&talkbank_model::alignment::PhonAlignmentOutcome<B>>,
    after: Option<&talkbank_model::alignment::PhonAlignmentOutcome<B>>,
    allowed: bool,
    explained: impl FnOnce() -> &'a talkbank_model::ParseError,
) -> usize {
    use talkbank_model::alignment::PhonAlignmentOutcome as Outcome;
    if allowed {
        assert_eq!(before, after, "unrelated recovery cannot change alignment");
        return 0;
    }
    match after {
        Some(Outcome::Aligned(_)) => panic!("recovery must withdraw trusted pairs: {after:?}"),
        // The companion and its sources are parsed and no longer trusted.
        Some(Outcome::Skipped {}) => {
            let warning = explained();
            assert_eq!(warning.code, ErrorCode::AlignmentNotChecked);
            assert!(warning.message.contains("had parse errors during recovery"));
            1
        }
        // Taint is a fact about trust: it neither adds nor removes a tier.
        None => {
            assert!(
                before.is_none(),
                "taint cannot erase a companion's outcome: {before:?}"
            );
            0
        }
        // A companion stopped by a presence, group-pause or grammar rule, or
        // one beside a source retained as text, was that before the taint
        // too, unless the taint skipped it. A binding that was aligned has
        // every tier parsed, so taint can only skip it.
        Some(Outcome::Refused {} | Outcome::SourceUnavailable {}) => {
            assert!(
                matches!(
                    before,
                    Some(Outcome::Refused {} | Outcome::SourceUnavailable {})
                ),
                "taint cannot turn {before:?} into {after:?}"
            );
            0
        }
    }
}

/// A Phon relationship under unknown parse provenance: skipped, and explained
/// by validation's unknown-provenance warning (`explained`), when the companion and every source
/// tier it names are parsed (`expected`); never aligned. Phon rule 4.1 comes
/// first: a parsed source with a refused word stops the companion as
/// `SourceUnavailable`, which validation must then have reported (`refusal`).
fn unknown_phon_outcome<'a, B: std::fmt::Debug + talkbank_model::alignment::PhonBinding>(
    outcome: Option<&talkbank_model::alignment::PhonAlignmentOutcome<B>>,
    expected: bool,
    refusal: SourceRefusal,
    explained: impl FnOnce() -> &'a talkbank_model::ParseError,
) -> usize {
    use talkbank_model::alignment::PhonAlignmentOutcome as Outcome;
    match outcome {
        Some(Outcome::Aligned(_)) => {
            panic!("unknown provenance cannot produce trusted bindings: {outcome:?}")
        }
        Some(Outcome::Skipped {}) => {
            assert!(
                expected,
                "a binding is skipped only when all its tiers are parsed"
            );
            let warning = explained();
            assert_eq!(warning.code, ErrorCode::AlignmentNotChecked);
            assert!(warning.message.contains("provenance is unknown"));
            assert_unknown_provenance_guidance(warning);
            1
        }
        Some(Outcome::SourceUnavailable {}) if expected => {
            assert!(
                refusal == SourceRefusal::Reported,
                "parsed tiers under unknown provenance are skipped unless rule 4.1 refused a source word"
            );
            0
        }
        None | Some(Outcome::Refused {} | Outcome::SourceUnavailable {}) => {
            assert!(
                !expected,
                "parsed tiers under unknown provenance are skipped, not {outcome:?}"
            );
            0
        }
    }
}

pub(super) fn tainted_alignment<T: AlignmentRecord + PartialEq + std::fmt::Debug>(
    before: Option<&T>,
    after: Option<&T>,
    allowed: bool,
) -> usize {
    if allowed {
        assert_eq!(before, after, "unrelated recovery cannot change alignment");
        return 0;
    }
    let Some(after) = after else {
        assert!(
            before.is_none(),
            "taint cannot erase an existing alignment record"
        );
        return 0;
    };
    // Clean input rejected by RC3's source/grammar admission has no count
    // alignment record. With untrusted provenance the same present tier may
    // instead carry an explicit blocked record; it still cannot gain pairs.
    assert!(
        after.row_count() == 0,
        "recovery must withdraw trusted pairs"
    );
    assert_eq!(
        after.diagnostics().len(),
        1,
        "one recovery warning replaces cached errors"
    );
    let warning = &after.diagnostics()[0];
    assert_eq!(warning.code, ErrorCode::AlignmentNotChecked);
    assert!(warning.message.contains("had parse errors during recovery"));
    1
}

pub(super) fn unknown_metadata(observed: &Snapshot<'_, Reported<Unknown>>) -> [usize; 8] {
    let utterance = observed.source();
    let metadata = observed.metadata();
    let refusal = observed.findings.warnings.source_refusal();
    [
        unknown_alignment(metadata.mor.as_ref(), utterance.mor_tier().is_some()),
        unknown_alignment(
            metadata.gra.as_ref(),
            utterance.mor_tier().is_some() && utterance.gra_tier().is_some(),
        ),
        unknown_alignment(metadata.pho.as_ref(), utterance.pho_tier().is_some()),
        unknown_alignment(metadata.mod_.as_ref(), utterance.mod_tier().is_some()),
        unknown_alignment(metadata.sin.as_ref(), utterance.sin_tier().is_some()),
        unknown_phon_outcome(
            metadata.phon.modsyl.as_ref(),
            utterance.modsyl_tier().is_some() && utterance.mod_tier().is_some(),
            refusal,
            || observed.warning(PhonTierKind::Modsyl),
        ),
        unknown_phon_outcome(
            metadata.phon.phosyl.as_ref(),
            utterance.phosyl_tier().is_some() && utterance.pho_tier().is_some(),
            refusal,
            || observed.warning(PhonTierKind::Phosyl),
        ),
        // One predicate for every companion: `%phoaln` is skipped when it
        // and BOTH its sources are parsed, as each syllabification tier is
        // when it and its one source are.
        unknown_phon_outcome(
            metadata.phon.phoaln.as_ref(),
            utterance.phoaln_tier().is_some()
                && utterance.mod_tier().is_some()
                && utterance.pho_tier().is_some(),
            refusal,
            || observed.warning(PhonTierKind::Phoaln),
        ),
    ]
}

pub(super) fn unknown_alignment<T: AlignmentRecord>(
    alignment: Option<&T>,
    expected: bool,
) -> usize {
    assert_eq!(
        alignment.is_some(),
        expected,
        "tier presence determines whether alignment is attempted"
    );
    let Some(alignment) = alignment else {
        return 0;
    };
    assert!(
        alignment.row_count() == 0,
        "unknown provenance cannot produce trusted index pairs"
    );
    assert_eq!(
        alignment.diagnostics().len(),
        1,
        "one explicit provenance warning per blocked alignment"
    );
    let warning = &alignment.diagnostics()[0];
    assert_eq!(warning.code, ErrorCode::AlignmentNotChecked);
    assert!(warning.message.contains("provenance is unknown"));
    assert_unknown_provenance_guidance(warning);
    1
}

pub(super) fn assert_unknown_provenance_guidance(warning: &talkbank_model::ParseError) {
    assert_eq!(
        warning.suggestion.as_deref(),
        Some("Run parser-backed validation to establish parse provenance before alignment checks"),
        "model or JSON reconstruction cannot be certified by marking provenance without parse evidence"
    );
}

/// The alignment findings full validation (alignment included) reports for
/// `file`: the tier-pair count errors and the warnings for the five
/// main-tier and `%mor`/`%gra` comparisons it withholds when parse
/// provenance is unknown. The Phon companions' own provenance warnings are
/// left out: they are findings of the Phon admission, not of these pairs.
pub(super) fn alignment_findings(
    file: talkbank_parser_tests::test_error::RoundTripFile<'_>,
) -> Vec<talkbank_model::ParseError> {
    const PAIRS: [&str; 5] = [
        "skipped main\u{2194}%mor ",
        "skipped %mor\u{2194}%gra ",
        "skipped main\u{2194}%pho ",
        "skipped main\u{2194}%mod ",
        "skipped main\u{2194}%sin ",
    ];
    let errors = ErrorCollector::new();
    file.report_copy(
        talkbank_model::validation::ReportCoverage::complete(),
        &errors,
        TranscriptName::Anonymous,
    );
    errors
        .into_vec()
        .into_iter()
        .filter(|finding| match finding.severity() {
            Severity::Error => MAIN_TIER_COUNT_CODES.contains(&finding.code),
            Severity::Warning => {
                finding.message.contains("parse provenance is unknown")
                    && PAIRS.iter().any(|pair| finding.message.contains(pair))
            }
        })
        .collect()
}

/// The count checks of the five tier pairs the removed
/// `ChatFile::validate_alignments` gate ran (main tier to `%mor`, `%mor` to
/// `%gra`, main tier to `%pho`, `%mod` and `%sin`), as full validation
/// reports them.
pub(super) const MAIN_TIER_COUNT_CODES: [talkbank_model::ErrorCode; 9] = [
    talkbank_model::ErrorCode::MorCountMismatchTooFew,
    talkbank_model::ErrorCode::MorCountMismatchTooMany,
    talkbank_model::ErrorCode::MorGraCountMismatch,
    talkbank_model::ErrorCode::PhoCountMismatchTooFew,
    talkbank_model::ErrorCode::PhoCountMismatchTooMany,
    talkbank_model::ErrorCode::ModCountMismatchTooFew,
    talkbank_model::ErrorCode::ModCountMismatchTooMany,
    talkbank_model::ErrorCode::SinCountMismatchTooFew,
    talkbank_model::ErrorCode::SinCountMismatchTooMany,
];
