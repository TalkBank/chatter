//! The admission's own contract: what its three entry points agree on, and
//! what withheld trust reports.
//!
//! These claims are about crate-private entry points
//! ([`PhonAdmission::validate`], [`PhonAdmission::record`],
//! [`PhonAdmission::record_carrying`]) and about parse provenance that only a
//! built or wire-read utterance has, so no test outside this crate can state
//! them. The tiers are made by the routes real ones take: companions through
//! [`PhonTierKind::lower`], source tiers through their JSON form. Rule
//! behaviour over parsed CHAT text is tested in `talkbank-parser-tests`.

use super::*;
use crate::alignment::SlotCountMismatch;
use crate::model::dependent_tier::{DependentTier, ObservedTierLine, PhonLineSyntax, UnparsedTier};
use crate::model::{MainTier, Terminator};
use crate::{ErrorCollector, MainTierLocations};

/// A `%mod` or `%pho` tier read from its wire form.
fn source(variant: &str, items: &[&str]) -> Result<DependentTier, Box<dyn std::error::Error>> {
    Ok(
        serde_json::from_value(serde_json::json!({"type": variant, "data": {"items": items}}))
            .map_err(|error| format!("a source tier's wire form: {error:?}"))?,
    )
}

/// A companion tier lowered from its line, as a parser lowers it.
fn companion(kind: PhonTierKind, body: &str) -> Result<DependentTier, Box<dyn std::error::Error>> {
    let text = format!("{}:\t{body}\n", kind.prefix());
    Ok(kind.lower(
        ObservedTierLine::new(Location::Unlocated, &text)?,
        PhonLineSyntax::Clean,
        &crate::ErrorCollector::new(),
    ))
}

/// An utterance holding `tiers`, with unknown parse provenance: what a built
/// or wire-read utterance has, and what withholds binding trust.
fn untrusted(tiers: Vec<DependentTier>) -> Utterance {
    let main = MainTier::new(
        MainTierLocations::UNLOCATED,
        "CHI",
        Vec::new(),
        Terminator::Period {
            location: Location::Unlocated,
        },
    );
    tiers
        .into_iter()
        .fold(Utterance::new(main), Utterance::add_dependent_tier)
}

/// The same utterance once the model's construction boundary vouches for it.
fn trusted(tiers: Vec<DependentTier>) -> Utterance {
    let mut utterance = untrusted(tiers);
    utterance.prepare_construction_validation();
    utterance
}

fn validated(utterance: &Utterance) -> Vec<ParseError> {
    let errors = ErrorCollector::new();
    PhonAdmission::validate(utterance, &errors);
    errors.into_vec()
}

fn carried(utterance: &Utterance) -> (PhonAlignmentOutcomes, Vec<ParseError>) {
    with_judgment(utterance, carried_judgment)
}

fn with_judgment<T>(
    utterance: &Utterance,
    use_judgment: impl FnOnce(&JudgedSources<'_, '_>) -> T,
) -> T {
    ObservedPhonTiers::capture(utterance, |_| {}).with_judged(use_judgment)
}

fn carried_judgment(judged: &JudgedSources<'_, '_>) -> (PhonAlignmentOutcomes, Vec<ParseError>) {
    let (outcomes, findings) = PhonAdmission::record_carrying(judged);
    let diagnostics = findings.map_or_else(Vec::new, |PhonFindings(found)| found.into_vec());
    (outcomes, diagnostics)
}

/// Completed validation observations retain their producer model until the
/// recording-policy comparison consumes them. The parent tests cannot replace
/// either field or pair diagnostics with another utterance.
mod observed {
    use super::*;

    pub(super) struct AdmissionObservation {
        utterance: Utterance,
        diagnostics: Vec<ParseError>,
    }

    impl AdmissionObservation {
        pub(super) fn new(utterance: Utterance) -> Self {
            let diagnostics = validated(&utterance);
            Self {
                utterance,
                diagnostics,
            }
        }

        pub(super) fn diagnostics(&self) -> &[ParseError] {
            &self.diagnostics
        }

        pub(super) fn compare_recordings(self) {
            with_judgment(&self.utterance, |judged| {
                let (outcomes, diagnostics) = carried_judgment(judged);
                assert_eq!(self.diagnostics, diagnostics);
                assert_eq!(PhonAdmission::record(judged), outcomes);
            });
        }
    }
}

/// The skipped-binding warnings of Phon companions among `diagnostics`, by
/// the companion each names. A main-tier alignment's warning is not one.
fn skipped(diagnostics: &[ParseError]) -> Vec<&str> {
    diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.code == ErrorCode::AlignmentNotChecked)
        .filter_map(|diagnostic| {
            ["%modsyl", "%phosyl", "%phoaln", "%phoint"]
                .into_iter()
                .find(|prefix| diagnostic.message.contains(&format!("{prefix}\u{2194}")))
        })
        .collect()
}

fn all_four() -> Result<Vec<DependentTier>, Box<dyn std::error::Error>> {
    Ok(vec![
        source("Mod", &["ka"])?,
        source("Pho", &["ka"])?,
        companion(PhonTierKind::Modsyl, "k:Oa:N")?,
        companion(PhonTierKind::Phosyl, "k:Oa:N")?,
        companion(PhonTierKind::Phoaln, "k\u{2194}k,a\u{2194}a")?,
        companion(PhonTierKind::Phoint, "k \u{15}0_1\u{15} a \u{15}1_2\u{15}")?,
    ])
}

// Test state utterance-phon-tier-state: in-memory source JSON, companion lines, owned utterances
// and error collectors exercise their actual admission adapters. No process, file or clock is
// needed.

// Test concurrency utterance-phon-tier-isolation: none, every case owns its model, derived
// metadata and diagnostics.

/// Validation and the alignment computation that carries its findings run
/// one admission and state the same diagnostics; the recording that builds
/// no diagnostic records the same outcomes.
/// Guards: quiet, reported and carrying admission preserve the same outcomes and findings for clean, untrusted, refused, count and reconstruction inputs.
/// Kind: contract
/// Not a type: Quiet and reported finding policies execute different content paths. Typed ownership binds their inputs, while actual source and grammar bytes determine their semantic equivalence.
/// State: [utterance-phon-tier-state]
/// Concurrency: [utterance-phon-tier-isolation]
#[test]
fn the_three_entry_points_agree() -> Result<(), Box<dyn std::error::Error>> {
    let unknown = observed::AdmissionObservation::new(untrusted(all_four()?));
    assert_eq!(
        skipped(unknown.diagnostics()),
        ["%modsyl", "%phosyl", "%phoaln", "%phoint"]
    );
    assert_eq!(
        unknown.diagnostics().len(),
        4,
        "{:?}",
        unknown.diagnostics()
    );
    let clean = observed::AdmissionObservation::new(trusted(all_four()?));
    assert_eq!(clean.diagnostics(), []);
    for observation in [
        unknown,
        clean,
        // Count and reconstruction failures on every kind.
        observed::AdmissionObservation::new(trusted(vec![
            source("Mod", &["ka", "ta"])?,
            source("Pho", &["ka"])?,
            companion(PhonTierKind::Modsyl, "k:Oa:N")?,
            companion(PhonTierKind::Phosyl, "t:Oa:N k:Oa:N")?,
            companion(PhonTierKind::Phoaln, "k\u{2194}t,a\u{2194}a")?,
            companion(PhonTierKind::Phoint, "t \u{15}0_1\u{15}")?,
        ])),
        // A refused companion and a missing source.
        observed::AdmissionObservation::new(trusted(vec![
            source("Pho", &["ka"])?,
            companion(PhonTierKind::Modsyl, "k:Oa:N")?,
            companion(PhonTierKind::Phosyl, "ka")?,
        ])),
    ] {
        observation.compare_recordings();
    }
    // Quiet recording and carried findings take different syllabification paths.
    // Keep every grammar/count row from the former standalone contract.
    for body in ["k:Oa:N", "ka", "k:Oa:N t:Oa:N", "k:Za:N"] {
        let utterance = trusted(vec![
            source("Mod", &["ka"])?,
            companion(PhonTierKind::Modsyl, body)?,
        ]);
        with_judgment(&utterance, |judged| {
            let (outcomes, _) = carried_judgment(judged);
            assert_eq!(PhonAdmission::record(judged), outcomes, "{body}");
        });
    }
    Ok(())
}

/// One predicate decides "skipped" for every kind: the companion and every
/// source it names are parsed. A missing source is the presence rule's, for
/// `%phoaln` as for the syllabification tiers.
/// Guards: missing-source rule 1.5/2.6 takes precedence and unknown-provenance malformed syllables retain grammar findings beside the withheld warning.
/// Kind: policy
/// Not a type: Wire-read source presence and lowerer refusal are runtime inputs. The admission graph orders their transitions, while the rule codes, citations and emitted diagnostics remain semantic choices.
/// State: [utterance-phon-tier-state]
/// Concurrency: [utterance-phon-tier-isolation]
#[test]
fn skipped_requires_every_named_source_for_every_kind() -> Result<(), Box<dyn std::error::Error>> {
    // `%phoaln` beside `%mod` alone, untrusted: rule 2.6, and no warning.
    let utterance = untrusted(vec![
        source("Mod", &["ka"])?,
        companion(PhonTierKind::Phoaln, "k\u{2194}k,a\u{2194}a")?,
    ]);
    let (outcomes, diagnostics) = carried(&utterance);
    assert_eq!(outcomes.phoaln, Some(PhonAlignmentOutcome::Refused {}));
    assert_eq!(skipped(&diagnostics), [] as [&str; 0]);
    assert_eq!(
        diagnostics
            .iter()
            .map(|diagnostic| diagnostic.code)
            .collect::<Vec<_>>(),
        [ErrorCode::PhonSourceMissing]
    );
    assert!(diagnostics[0].message.contains("Phon rule 2.6"));

    // `%modsyl` with no `%mod`, untrusted: the same shape, rule 1.5.
    let utterance = untrusted(vec![companion(PhonTierKind::Modsyl, "k:Oa:N")?]);
    let (outcomes, diagnostics) = carried(&utterance);
    assert_eq!(outcomes.modsyl, Some(PhonAlignmentOutcome::Refused {}));
    assert_eq!(skipped(&diagnostics), [] as [&str; 0]);
    assert!(diagnostics[0].message.contains("Phon rule 1.5"));

    // A companion that breaks its grammar beside parsed sources is skipped
    // AND its rule is reported: withheld trust is decided first.
    let utterance = untrusted(vec![
        source("Mod", &["ka"])?,
        companion(PhonTierKind::Modsyl, "ka")?,
    ]);
    let (outcomes, diagnostics) = carried(&utterance);
    assert_eq!(outcomes.modsyl, Some(PhonAlignmentOutcome::Skipped {}));
    assert_eq!(skipped(&diagnostics), ["%modsyl"]);
    assert!(
        diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == ErrorCode::SylUnitMalformed)
    );
    Ok(())
}

/// The one D5 walk reports the count rule before the per-word rules it
/// found on the way, and builds the rows in the same pass.
/// Guards: a phoaln count mismatch is reported before its actual-word reconstruction failure and retains its computed counts.
/// Kind: policy
/// Not a type: The concrete alignment body has one slot against two source words. Its counts, reconstructed phones and emitted finding order require observing the executed admission.
/// State: [utterance-phon-tier-state]
/// Concurrency: [utterance-phon-tier-isolation]
#[test]
fn one_alignment_walk_keeps_the_established_finding_order() -> Result<(), Box<dyn std::error::Error>>
{
    let utterance = trusted(vec![
        source("Mod", &["ka", "ta"])?,
        source("Pho", &["ka", "ta"])?,
        companion(PhonTierKind::Phoaln, "k\u{2194}t,a\u{2194}a")?,
    ]);
    let (outcomes, diagnostics) = carried(&utterance);
    assert_eq!(
        diagnostics
            .iter()
            .map(|diagnostic| diagnostic.code)
            .collect::<Vec<_>>(),
        [
            ErrorCode::PhoalnSlotCountMismatch,
            ErrorCode::PhoalnPhoReconstructionMismatch,
        ]
    );
    let bindings = outcomes
        .phoaln
        .as_ref()
        .and_then(PhonAlignmentOutcome::aligned)
        .ok_or("aligned")?;
    assert_eq!(bindings.words(), 1);
    // The binding holds the two counts; the diagnostic is the admission's.
    assert_eq!(bindings.count_mismatch(), SlotCountMismatch::of(1, 2));
    Ok(())
}

/// A second companion of a kind (itself E401) reports its rules and leaves
/// the first one's outcome alone.
/// Guards: the first modsyl companion supplies binding rows while a malformed fifth companion still reports its grammar failure.
/// Kind: policy
/// Not a type: Duplicate companion order and grammar bodies arrive dynamically. Source-bound ownership preserves that population, while first-occurrence policy and diagnostics require observing it.
/// State: [utterance-phon-tier-state]
/// Concurrency: [utterance-phon-tier-isolation]
#[test]
fn the_first_companion_of_a_kind_decides_the_outcome() -> Result<(), Box<dyn std::error::Error>> {
    let mut tiers = all_four()?;
    tiers.push(companion(PhonTierKind::Modsyl, "ka")?);
    let utterance = trusted(tiers);
    let (outcomes, diagnostics) = carried(&utterance);
    assert_eq!(
        outcomes
            .modsyl
            .as_ref()
            .and_then(PhonAlignmentOutcome::aligned)
            .map(crate::SylBindings::bound_words),
        Some(1)
    );
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0].code, ErrorCode::SylUnitMalformed);
    Ok(())
}

/// "The `%mod` tier" has one definition: the first tier of the kind, parsed
/// or retained as text. The accessor and the admission both read it, so an
/// unparsed first `%mod` followed by a parsed duplicate is, to both, a
/// source that is present and has no items. (Before they shared the
/// definition, `mod_tier()` returned the duplicate while the admission
/// read the first.)
/// Guards: parsed/unparsed mod source order is shared by source, item and admission readers. A parsed first source with unknown provenance yields a skipped companion.
/// Kind: wire
/// Not a type: The retained malformed line and parsed JSON duplicate can arrive in either order. The order controls source availability before provenance decides whether a binding can be trusted.
/// State: [utterance-phon-tier-state]
/// Concurrency: [utterance-phon-tier-isolation]
#[test]
fn the_first_source_tier_is_the_source_whether_or_not_it_parsed()
-> Result<(), Box<dyn std::error::Error>> {
    use crate::alignment::{ModItemIndex, ModSource};

    let unparsed = || -> Result<_, Box<dyn std::error::Error>> {
        let line = UnparsedTier::new(Location::Unlocated, "%mod:\t\u{2039}\n")
            .map_err(|error| format!("one labelled tier line: {error:?}"))?;
        Ok(DependentTier::UnparsedMod(
            line.try_into()
                .map_err(|error| format!("a %mod line: {error:?}"))?,
        ))
    };
    let utterance = untrusted(vec![
        unparsed()?,
        source("Mod", &["ka"])?,
        companion(PhonTierKind::Modsyl, "k:Oa:N")?,
    ]);
    let first = utterance
        .phonology_source::<ModSource>()
        .ok_or("an unparsed %mod is present")?;
    assert!(first.parsed().is_none());
    assert!(utterance.mod_tier().is_none());
    assert!(utterance.mod_item(ModItemIndex::from(0)).is_none());
    assert_eq!(
        with_judgment(&utterance, PhonAdmission::record).modsyl,
        Some(PhonAlignmentOutcome::SourceUnavailable {})
    );

    // The parsed first tier yields an item. Unknown provenance still
    // withholds comparison, so the companion is skipped.
    let utterance = untrusted(vec![
        source("Mod", &["ka"])?,
        unparsed()?,
        companion(PhonTierKind::Modsyl, "k:Oa:N")?,
    ]);
    assert!(utterance.mod_tier().is_some());
    assert!(utterance.mod_item(ModItemIndex::from(0)).is_some());
    assert_eq!(
        with_judgment(&utterance, PhonAdmission::record).modsyl,
        Some(PhonAlignmentOutcome::Skipped {})
    );
    // The `%pho` side of the same utterance has no tier of either form.
    assert!(
        utterance
            .phonology_source::<crate::alignment::PhoSource>()
            .is_none()
    );
    Ok(())
}

/// An utterance a parser finished, whose lowering kept each of `tiers`
/// (damaged in the domains `damaged` names) and dropped a damaged tier of
/// each kind in `dropped`. Each is attached as a parser attaches it
/// (`UtteranceTiers::attach_lowered`), so the production placement decides
/// where each recovery is recorded, not this fixture.
fn recovered(
    tiers: Vec<DependentTier>,
    damaged: &[crate::model::ParseHealthTier],
    dropped: &[crate::generated::dependent_tier_labels::StandardDependentTierKind],
) -> Utterance {
    use crate::model::{DependentLowering, LoweredTiers};
    let damage = || crate::TierParse::Damaged(crate::RecoveryFinding::for_unit_test());
    let released = untrusted(tiers).into_tiers();
    let mut tiers = LoweredTiers::new(released.main);
    for entry in released.dependent_tiers {
        let parse = match entry
            .health_tier()
            .is_some_and(|tier| damaged.contains(&tier))
        {
            true => damage(),
            false => crate::TierParse::Clean,
        };
        tiers.attach_lowered(DependentLowering::Kept { entry, parse });
    }
    for kind in dropped {
        // The fixture has no source. The region is read only by a parse's
        // sweep, which no test here runs.
        let region = crate::Span::new(0, 0);
        tiers.attach_lowered(DependentLowering::Dropped {
            kind: Some(*kind),
            region,
            reported: crate::RecoveryFinding::for_unit_test(),
        });
    }
    crate::ParseFunnel::for_unit_test().finish_utterance(tiers)
}

/// The withheld warning names and marks the recovered tier itself. A
/// recovered `%pho` is not reported as `%mod`, and a clean neighbour is not
/// named at all.
/// Guards: the warning names exactly recovered binding sources, excludes unrelated MOR taint and preserves unknown-provenance wording.
/// Kind: policy
/// Not a type: Parser-produced taint combinations and warning text are dynamic observations. The binding types identify source domains, while this contract checks actual attribution and wording.
/// State: [utterance-phon-tier-state]
/// Concurrency: [utterance-phon-tier-isolation]
#[test]
fn the_withheld_warning_names_each_recovered_source_itself()
-> Result<(), Box<dyn std::error::Error>> {
    use crate::model::ParseHealthTier;
    let tiers = || -> Result<_, Box<dyn std::error::Error>> {
        Ok(vec![
            source("Mod", &["ka"])?,
            source("Pho", &["ka"])?,
            companion(PhonTierKind::Phoaln, "k\u{2194}k,a\u{2194}a")?,
        ])
    };
    let warning = |tainted: &[ParseHealthTier]| -> Result<_, Box<dyn std::error::Error>> {
        let utterance = recovered(tiers()?, tainted, &[]);
        let (outcomes, diagnostics) = carried(&utterance);
        assert_eq!(outcomes.phoaln, Some(PhonAlignmentOutcome::Skipped {}));
        assert_eq!(skipped(&diagnostics), ["%phoaln"]);
        Ok(diagnostics
            .into_iter()
            .find(|diagnostic| diagnostic.code == ErrorCode::AlignmentNotChecked)
            .ok_or("the withheld warning")?
            .message)
    };

    let message = warning(&[ParseHealthTier::Pho])?;
    assert!(
        message.contains("because %pho tier had parse errors"),
        "{message}"
    );
    assert!(!message.contains("%mod tier"), "{message}");

    let message = warning(&[ParseHealthTier::Mod])?;
    assert!(
        message.contains("because %mod tier had parse errors"),
        "{message}"
    );

    let message = warning(&[ParseHealthTier::Mod, ParseHealthTier::Pho])?;
    assert!(
        message.contains("because %mod tier and %pho tier had parse errors"),
        "{message}"
    );

    // A tier outside the binding does not withhold it: a damaged `%mor`
    // dropped at lowering.
    let utterance = recovered(
        tiers()?,
        &[],
        &[crate::generated::dependent_tier_labels::StandardDependentTierKind::Mor],
    );
    let (outcomes, diagnostics) = carried(&utterance);
    assert!(
        outcomes
            .phoaln
            .as_ref()
            .and_then(PhonAlignmentOutcome::aligned)
            .is_some()
    );
    assert_eq!(skipped(&diagnostics), [] as [&str; 0]);

    // Unknown provenance keeps its own wording.
    let (_, diagnostics) = carried(&untrusted(tiers()?));
    assert!(
        diagnostics
            .iter()
            .any(|diagnostic| diagnostic.message.contains("parse provenance is unknown")),
        "{diagnostics:?}"
    );
    Ok(())
}

/// "The `%modsyl` tier" has one definition: the first tier of the kind,
/// parsed or refused. The accessor, the units and the recorded outcome all
/// read it, so a refused first `%modsyl` followed by a parsed duplicate is,
/// to all three, a companion that is present and was refused.
/// Guards: a malformed first companion and a retained refused first line determine accessors, unit rows and the recorded outcome despite a parsed duplicate.
/// Kind: wire
/// Not a type: Runtime companion lines distinguish parsed-word refusal from whole-line refusal. Their actual lowerer classification and first-occurrence unit/outcome semantics require execution.
/// State: [utterance-phon-tier-state]
/// Concurrency: [utterance-phon-tier-isolation]
#[test]
fn the_companion_accessors_and_the_outcome_name_the_same_tier()
-> Result<(), Box<dyn std::error::Error>> {
    use crate::model::dependent_tier::ModsylRelation;
    let mut utterance = trusted(vec![
        source("Mod", &["ka"])?,
        companion(PhonTierKind::Modsyl, "ka")?,
        companion(PhonTierKind::Modsyl, "k:Oa:N")?,
    ]);
    let first = utterance
        .phon_companion::<ModsylRelation>()
        .ok_or("a %modsyl tier")?;
    // The first tier is a parsed tier whose word breaks rule 1.1.
    assert!(first.parsed().is_some());
    utterance.compute_alignments();
    let alignments = utterance.alignments().ok_or("computed")?;
    assert_eq!(
        alignments.phon.modsyl,
        Some(PhonAlignmentOutcome::Refused {})
    );
    assert_eq!(alignments.units.modsyl.len(), 1);

    // A refused LINE first, then a parsed duplicate: no parsed tier is
    // offered, no units are counted, and the outcome is the refusal's.
    let mut utterance = trusted(vec![
        source("Mod", &["ka"])?,
        companion(PhonTierKind::Modsyl, "k:O  a:N")?,
        companion(PhonTierKind::Modsyl, "k:Oa:N")?,
    ]);
    let first = utterance
        .phon_companion::<ModsylRelation>()
        .ok_or("a %modsyl tier")?;
    assert!(first.refused().is_some());
    assert!(utterance.modsyl_tier().is_none());
    utterance.compute_alignments();
    let alignments = utterance.alignments().ok_or("computed")?;
    assert_eq!(
        alignments.phon.modsyl,
        Some(PhonAlignmentOutcome::Refused {})
    );
    assert!(alignments.units.modsyl.is_empty());
    Ok(())
}
