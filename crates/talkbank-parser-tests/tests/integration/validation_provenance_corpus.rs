//! Parser, wire and recovery provenance through canonical alignment workflows.

use super::*;

#[path = "validation_provenance_corpus/observations.rs"]
mod observations;
use observations::{
    Snapshot, alignment_findings, assert_unknown_provenance_guidance,
    phon_rule_owned_by_validation, tainted_alignment, tainted_phon_outcome, unknown_alignment,
    unknown_metadata,
};

/// Canonical typed payloads, not a serialization/reparse workaround, exercise
/// construction admission, invalidity, recovery refusal and wire authority loss.
/// Guards: canonical reconstruction runs the selected model rules while JSON and mutable release withdraw source authority
/// Kind: contract
/// Not a type: Private construction admission prevents forged proofs, but canonical CHAT bytes must still demonstrate policy-dependent validity and retained labels after serialization removes parser evidence.
/// State: The test reads immutable reference and validation-error corpora and creates a local parser, sinks and constructed models to observe the real validation and JSON adapters.
/// Concurrency: Corpus files are read only, and all parser, validation and wire observations are test-local.
#[test]
fn canonical_checked_construction_is_distinct_from_parser_provenance() {
    use talkbank_model::model::ParseHealthState;
    use talkbank_model::{NullErrorSink, RuleSelection};
    use talkbank_transform::splice::admit::{SkipReason, admit_edits};
    use talkbank_transform::splice::engine::{
        EditProvenance, EditTarget, Replacement, SpliceEdit, TransformName,
    };

    let parser = TreeSitterParser::new().expect("parser");
    // Accepted, invalid, incomplete provenance. One proof policy: every proof aligns.
    let mut outcomes = [0; 3];
    let mut held_location_warnings = 0;
    for corpus in [ChatCorpus::reference(), ChatCorpus::specification()] {
        let corpus = corpus.expect("canonical corpus");
        for fixture in corpus.fixtures() {
            let file = parser.parse_chat_file_streaming(fixture.source(), &ErrorCollector::new());
            if file.utterances().next().is_none() {
                continue;
            }
            {
                let policy = RuleSelection::new();
                // A parse recording recovery (a recovered tier or header, an
                // unreadable line) has no editable model, so construction admission
                // never receives it.
                let file = match file.into_editable() {
                    Ok(file) => file,
                    Err(_) => {
                        outcomes[2] += 1;
                        continue;
                    }
                };
                let expected = file.clone().validate_construction(
                    policy,
                    &NullErrorSink,
                    TranscriptName::Anonymous,
                );
                let mut assembled = file.clone();
                for line in assembled.lines_mut() {
                    if let talkbank_model::model::Line::Utterance(utterance) = line {
                        // Exercise the actual construction API, not just a trust
                        // flag reset. Retain authored tier separators and headers.
                        let mut rebuilt = talkbank_model::Utterance::new(utterance.main.clone());
                        rebuilt.edit_tiers().dependent_tiers = utterance.dependent_tiers.clone();
                        rebuilt.edit_tiers().preceding_headers =
                            utterance.preceding_headers.clone();
                        **utterance = rebuilt;
                    }
                }
                match assembled.validate_construction(
                    policy,
                    &NullErrorSink,
                    TranscriptName::Anonymous,
                ) {
                    Ok(proof) => {
                        let parsed_proof = expected
                            .expect("construction must run the same rules as parsed admission");
                        for utterance in proof.document().utterances() {
                            assert_eq!(utterance.parse_health(), ParseHealthState::Constructed);
                            assert!(!utterance.parse_health().is_clean());
                            assert!(utterance.parse_health().can_align_main_to_mor());
                            let edit = SpliceEdit::new(
                                EditTarget::InsertAt(
                                    utterance.main.location.span().expect("located").start(),
                                ),
                                Replacement::new("x"),
                                EditProvenance::Transform(TransformName::new(
                                    "construction-boundary",
                                )),
                            );
                            let admission = admit_edits(proof.document(), vec![edit]);
                            assert!(
                                admission.admitted().is_empty(),
                                "construction cannot certify inherited source spans"
                            );
                            assert_eq!(admission.skipped()[0].reason, SkipReason::UnknownHealth);
                            let region = utterance
                                .main
                                .location
                                .span()
                                .expect("parsed main is located");
                            let mut changed = utterance.clone();
                            changed.record_unheld(
                                talkbank_model::model::UnheldRecovery::Utterance(region),
                                talkbank_parser_tests::test_error::simulated_recovery(),
                            );
                            // A recovery on unknown provenance is recorded and
                            // vouches for nothing, never discarded.
                            let vouching_nothing = talkbank_model::model::ParseHealthState::Tainted(
                                talkbank_model::model::RecoveryRecord::vouching_nothing(),
                            );
                            assert!(changed.records_parser_recovery());
                            assert_eq!(changed.parse_health(), vouching_nothing);
                            let mut changed = utterance.clone();
                            changed.record_unheld(
                                talkbank_model::model::UnheldRecovery::Dependents(region),
                                talkbank_parser_tests::test_error::simulated_recovery(),
                            );
                            assert!(changed.records_parser_recovery());
                            assert_eq!(changed.parse_health(), vouching_nothing);
                            assert!(!changed.parse_health().can_align_main_to_mor());
                            if let Some(dependent) = utterance.dependent_tiers.first() {
                                let appended =
                                    utterance.clone().add_dependent_tier(dependent.tier.clone());
                                assert!(appended.parse_health().is_unknown());
                                assert!(appended.alignments().is_none());
                            }
                        }
                        let wire = serde_json::to_string(&proof).expect("wire");
                        assert_eq!(
                            wire,
                            serde_json::to_string(&parsed_proof).expect("wire"),
                            "same validation must produce identical JSON metadata"
                        );
                        let imported =
                            talkbank_parser_tests::test_error::json_import_unless_recovered(&wire)
                                .expect("wire import");
                        assert!(imported.iter().all(|imported| {
                            imported.utterances().all(|u| u.parse_health().is_unknown())
                        }));
                        let editable = proof.into_unchecked();
                        assert!(editable.utterances().all(|u| u.parse_health().is_unknown()));
                        assert!(editable.semantic_eq(&file));
                        for utterance in editable.utterances() {
                            let Some(mor) = utterance.mor_tier() else {
                                continue;
                            };
                            if utterance.main.location.span().is_none()
                                || mor.location.span().is_none()
                            {
                                continue;
                            }
                            let expected_labels = vec![
                                talkbank_model::ErrorLabel::new(
                                    utterance.main.location.span().expect("located"),
                                    "main tier",
                                ),
                                talkbank_model::ErrorLabel::new(
                                    mor.location.span().expect("located"),
                                    "%mor tier",
                                ),
                            ];
                            let mut computed = utterance.clone();
                            computed.compute_alignments();
                            assert!(computed.parse_health().is_unknown());
                            let metadata = computed.alignments().expect("metadata");
                            assert_eq!(unknown_alignment(metadata.mor.as_ref(), true), 1);
                            let warning = &metadata.mor.as_ref().expect("MOR warning").errors()[0];
                            assert_eq!(warning.labels, expected_labels);
                            assert!(computed.semantic_eq(utterance));
                            held_location_warnings += 1;
                        }
                        outcomes[0] += 1;
                    }
                    Err(failure) if failure.has_incomplete_parse() => {
                        // A line that did not parse (a recovered header) is
                        // refused by construction admission, before validation.
                        assert!(expected.is_err(), "{}", fixture.path().display());
                        outcomes[2] += 1;
                    }
                    Err(failure) => {
                        assert!(
                            expected.is_err(),
                            "valid canonical structure was refused: {}",
                            fixture.path().display()
                        );
                        assert!(
                            !failure.has_incomplete_parse(),
                            "construction must actually check invalid structure"
                        );
                        assert!(
                            failure
                                .document()
                                .utterances()
                                .all(|u| u.parse_health() == ParseHealthState::Constructed)
                        );
                        let editable = failure.into_unchecked();
                        assert!(editable.utterances().all(|u| u.parse_health().is_unknown()));
                        outcomes[1] += 1;
                    }
                }
            }
        }
    }
    assert!(
        held_location_warnings > 0,
        "withdrawing each validation proof retains held labels, never alignment authority"
    );
    assert!(
        outcomes.into_iter().all(|count| count > 0),
        "construction must exercise success, invalidity and recovery"
    );
    eprintln!("checked construction outcomes (accepted, invalid, incomplete): {outcomes:?}");
}

/// Recovery scope is explicit: dependent recovery must leave main-tier trust
/// alone, while whole-utterance recovery withdraws both alignment sides.
/// Each scope is recorded through the route a parser records it by.
#[derive(Clone, Copy, Debug)]
enum RecoveryScope {
    /// A damaged main tier, which records its own recovery.
    Main,
    /// A damaged dependent tier of this kind dropped at lowering: its own
    /// domain.
    Dropped(talkbank_model::generated::dependent_tier_labels::StandardDependentTierKind),
    Dependents,
    WholeUtterance,
}

impl RecoveryScope {
    fn apply(self, utterance: &mut talkbank_model::Utterance) {
        use talkbank_model::model::UnheldRecovery;
        let finding = talkbank_parser_tests::test_error::simulated_recovery;
        let region = utterance
            .main
            .location
            .span()
            .expect("parsed main is located");
        match self {
            Self::Main => utterance.record_main_recovery(finding()),
            Self::Dropped(kind) => utterance.record_unheld(
                UnheldRecovery::DroppedTier {
                    kind: Some(kind),
                    region,
                },
                finding(),
            ),
            Self::Dependents => {
                utterance.record_unheld(UnheldRecovery::Dependents(region), finding());
            }
            Self::WholeUtterance => {
                utterance.record_unheld(UnheldRecovery::Utterance(region), finding());
            }
        }
    }
}

/// Guards: canonical parsing, JSON import and recovery preserve header diagnostics while
/// withdrawing exactly the alignment trust and source-bound warnings each tier depends on.
/// Kind: contract
/// Not a type: Snapshot retains computed metadata, source and one completed Phon observation.
/// Actual CHAT/JSON bytes, recovery adapters, dependency policy and diagnostic wording still
/// require execution. The quiet metadata producer and fresh validation are distinct API contracts.
/// State: immutable reference/error corpora and one local parser supply actual parsed/recovered
/// models. Case-local models, snapshots and collectors observe JSON and metadata adapters.
/// Concurrency: corpus reads are shared immutable input; every mutable observation is case-local.
#[test]
fn canonical_validation_preserves_header_scope_and_wire_provenance() {
    use ParseHealthTier::{Gra, Main, Mod, Modsyl, Mor, Pho, Phoaln, Phoint, Phosyl, Sin, Wor};
    use talkbank_model::model::{ParseHealthState, ParseHealthTier};
    // Independently stated dependency policy: alignment requires explicit
    // clean provenance for every participating tier, not merely absence of a
    // taint flag. JSON-imported Unknown therefore refuses every gate.
    type HealthGate = (Box<dyn Fn(ParseHealthState) -> bool>, Vec<ParseHealthTier>);
    fn gate(
        ask: fn(ParseHealthState) -> bool,
        tiers: &[ParseHealthTier],
    ) -> (Box<dyn Fn(ParseHealthState) -> bool>, Vec<ParseHealthTier>) {
        (Box::new(ask), tiers.to_vec())
    }
    let mut gates: Vec<HealthGate> = vec![
        gate(ParseHealthState::can_align_main_to_mor, &[Main, Mor]),
        gate(ParseHealthState::can_align_mor_to_gra, &[Mor, Gra]),
        gate(ParseHealthState::can_align_main_to_pho, &[Main, Pho]),
        gate(
            ParseHealthState::can_resolve_wor_timing_sidecar,
            &[Main, Wor],
        ),
        gate(ParseHealthState::can_align_main_to_mod, &[Main, Mod]),
        gate(ParseHealthState::can_align_main_to_sin, &[Main, Sin]),
    ];
    // The Phon companion gates, indices 6 to 9. The tiers each depends on
    // are the model's one relation table, not a second list written here;
    // what this test states independently is the policy applied to them.
    use talkbank_model::generated::phon_tier_labels::PhonTierKind;
    for kind in [
        PhonTierKind::Modsyl,
        PhonTierKind::Phosyl,
        PhonTierKind::Phoaln,
        PhonTierKind::Phoint,
    ] {
        gates.push((
            Box::new(move |state: ParseHealthState| state.can_bind_phon_companion(kind)),
            kind.binding_health_tiers().collect(),
        ));
    }
    // The table still says what the specification says: each companion
    // depends on itself and on the tiers it reads.
    assert_eq!(gates[6].1, [Modsyl, Mod]);
    assert_eq!(gates[7].1, [Phosyl, Pho]);
    assert_eq!(gates[8].1, [Phoaln, Mod, Pho]);
    assert_eq!(gates[9].1, [Phoint, Pho]);
    let gates = gates;
    let mut health_states = [false; 3];
    let mut check_health = |state: ParseHealthState| {
        let index = match state {
            ParseHealthState::Unknown => 0,
            ParseHealthState::Clean => 1,
            ParseHealthState::Tainted(_) => 2,
            ParseHealthState::Constructed => {
                panic!("parser/JSON workflow cannot construct admission")
            }
        };
        health_states[index] = true;
        // Recovery can withdraw trust, never manufacture it for other tiers.
        // In particular, JSON import supplies Unknown provenance; marking a
        // damaged tier cannot certify the rest of that imported utterance.
        for tier in [
            Main, Mor, Gra, Pho, Mod, Wor, Sin, Modsyl, Phosyl, Phoaln, Phoint,
        ] {
            let mut tainted = state;
            tainted.taint(
                tier,
                talkbank_parser_tests::test_error::simulated_recovery(),
            );
            if state.is_unknown() {
                assert_eq!(
                    tainted,
                    talkbank_model::model::ParseHealthState::Tainted(
                        talkbank_model::model::RecoveryRecord::vouching_nothing()
                    ),
                    "a recovery on unknown provenance is recorded and vouches for nothing"
                );
            }
            assert!(!tainted.is_tier_clean(tier));
            for (gate, _) in &gates {
                assert!(
                    !gate(tainted) || gate(state),
                    "taint enabled alignment: {state:?}"
                );
            }
        }
        let mut dependent_taint = state;
        dependent_taint.taint_all_alignment_dependents(talkbank_parser_tests::test_error::simulated_recovery());
        if state.is_unknown() {
            assert_eq!(
                dependent_taint,
                talkbank_model::model::ParseHealthState::Tainted(
                    talkbank_model::model::RecoveryRecord::vouching_nothing()
                )
            );
        }
        for (gate, _) in &gates {
            assert!(
                !gate(dependent_taint),
                "dependent recovery must block alignment"
            );
        }
        for (gate, required) in &gates {
            let expected =
                !state.is_unknown() && required.iter().all(|tier| !state.is_tier_tainted(*tier));
            assert_eq!(gate(state), expected, "{state:?}: {required:?}");
            for tier in required {
                assert_eq!(
                    state.is_tier_clean(*tier),
                    !state.is_unknown() && !state.is_tier_tainted(*tier)
                );
            }
        }
    };
    let parser = TreeSitterParser::new().expect("parser");
    let mut alignment_errors = 0;
    let mut provenance_warnings = 0;
    let mut header_diagnostics = 0;
    let mut metadata_warnings = [0; 8];
    let mut tainted_metadata = [0; 8];
    let mut broad_recovery_metadata = [[0; 8]; 2];
    for corpus in [ChatCorpus::reference(), ChatCorpus::specification()] {
        let corpus = corpus.expect("canonical corpus");
        for fixture in corpus.fixtures() {
            // Retain the real recovery model too; taint must suppress checks
            // whose input is incomplete, not turn partial output into proof.
            let parse_errors = ErrorCollector::new();
            let mut file = parser.parse_chat_file_streaming(fixture.source(), &parse_errors);
            let headers = ErrorCollector::new();
            let context = file.validate_headers_only(&headers, TranscriptName::Anonymous);
            let full = ErrorCollector::new();
            file.report(
                talkbank_model::validation::ReportCoverage::new(
                    talkbank_model::RuleSelection::new(),
                    talkbank_model::validation::AlignmentValidation::Structure,
                ),
                &full,
                TranscriptName::Anonymous,
            );
            let header_errors = headers.to_vec();
            assert!(
                full.to_vec().starts_with(&header_errors),
                "header-only checks must be full validation's initial phase: {}",
                fixture.path().display()
            );
            header_diagnostics += header_errors.len();

            assert!(
                file.utterances()
                    .all(|utterance| !utterance.parse_health().is_unknown()),
                "parser must establish provenance: {}",
                fixture.path().display()
            );
            // The alignment findings of full validation: its tier-pair count errors and
            // its unknown-provenance warnings.
            let parsed_alignment = alignment_findings(
                talkbank_parser_tests::test_error::RoundTripFile::Parse(&file),
            );
            for utterance in file.utterances() {
                check_health(utterance.parse_health());
            }
            assert!(
                parsed_alignment.iter().all(|error| error.is_error()),
                "parsed alignment must not report unknown provenance: {}",
                fixture.path().display()
            );
            alignment_errors += parsed_alignment.len();

            let json = serde_json::to_string(&file).expect("serialize parsed corpus model");
            // A fixture holding a line that did not parse has no import.
            if let Some(decoded) =
                talkbank_parser_tests::test_error::json_import_unless_recovered(&json)
                    .expect("decode corpus wire model")
            {
                assert!(
                    file.lines().semantic_eq(decoded.lines()),
                    "wire semantics: {}",
                    fixture.path().display()
                );
                let mut expected_warnings = 0;
                for utterance in decoded.utterances() {
                    check_health(utterance.parse_health());
                    assert!(
                        utterance.parse_health().is_unknown(),
                        "wire data cannot certify parser provenance"
                    );
                    expected_warnings += usize::from(utterance.mor_tier().is_some());
                    expected_warnings += usize::from(
                        utterance.mor_tier().is_some() && utterance.gra_tier().is_some(),
                    );
                    expected_warnings += usize::from(utterance.pho_tier().is_some());
                    expected_warnings += usize::from(utterance.mod_tier().is_some());
                    expected_warnings += usize::from(utterance.sin_tier().is_some());
                }
                let warnings: Vec<_> = alignment_findings(
                    talkbank_parser_tests::test_error::RoundTripFile::Imported(&decoded),
                )
                .into_iter()
                .filter(|finding| finding.severity() == Severity::Warning)
                .collect();
                assert_eq!(
                    warnings.len(),
                    expected_warnings,
                    "wire alignment: {}",
                    fixture.path().display()
                );
                assert!(
                    warnings
                        .iter()
                        .all(|warning| warning.code == ErrorCode::AlignmentNotChecked),
                    "unknown wire provenance must not become alignment error/proof: {}",
                    fixture.path().display()
                );
                provenance_warnings += warnings.len();
                for warning in &warnings {
                    assert_unknown_provenance_guidance(warning);
                }
                // Exercise the derived-metadata producer, not only the separate
                // validation facade. Recomputed wire alignments must not reuse
                // parser-origin evidence which JSON deliberately cannot preserve.
                let wire_context = decoded
                    .validate_headers_only(&ErrorCollector::new(), TranscriptName::Anonymous);
                for utterance in decoded.utterances() {
                    let mut computed = utterance.clone();
                    let observed = Snapshot::compute(&mut computed, &wire_context)
                        .report()
                        .require_unknown();
                    assert!(
                        observed.source().semantic_eq(utterance),
                        "metadata computation cannot edit content"
                    );
                    let metadata = observed.metadata();
                    for (total, count) in metadata_warnings
                        .iter_mut()
                        .zip(unknown_metadata(&observed))
                    {
                        *total += count;
                    }
                    assert!(
                        metadata.wor_timings.is_none(),
                        "unknown provenance cannot produce a timing-sidecar binding"
                    );
                    // A Phon relationship that was refused, blocked by its source
                    // or miscounted is not error-free, yet its diagnostic belongs
                    // to validation's Phon admission and not to this cache.
                    assert_eq!(
                        metadata.is_error_free(),
                        observed.source().alignment_errors().next().is_none()
                            && !phon_rule_owned_by_validation(metadata)
                    );
                }
            }
            for utterance in file.utterances() {
                let mut computed = utterance.clone();
                computed.compute_alignments();
                assert_eq!(
                    computed.parse_health(),
                    utterance.parse_health(),
                    "metadata cannot promote parser recovery"
                );
                assert!(computed.semantic_eq(utterance));
                let metadata = computed.alignments().expect("parsed metadata produced");
                // A Phon relationship that was refused, blocked by its source
                // or miscounted is not error-free, yet its diagnostic belongs
                // to validation's Phon admission and not to this cache.
                assert_eq!(
                    metadata.is_error_free(),
                    computed.alignment_errors().next().is_none()
                        && !phon_rule_owned_by_validation(metadata)
                );
                if computed.parse_health() == ParseHealthState::Clean {
                    use talkbank_model::generated::dependent_tier_labels::StandardDependentTierKind as Kind;
                    use talkbank_model::generated::phon_tier_labels::PhonTierKind as Phon;
                    for scope in std::iter::once(RecoveryScope::Main)
                        .chain(
                            [
                                Kind::Mor,
                                Kind::Gra,
                                Kind::Pho,
                                Kind::Mod,
                                Kind::Wor,
                                Kind::Sin,
                                Kind::Phon(Phon::Modsyl),
                                Kind::Phon(Phon::Phosyl),
                                Kind::Phon(Phon::Phoaln),
                                Kind::Phon(Phon::Phoint),
                            ]
                            .map(RecoveryScope::Dropped),
                        )
                        .chain([RecoveryScope::Dependents, RecoveryScope::WholeUtterance])
                    {
                        let mut tainted = computed.clone();
                        scope.apply(&mut tainted);
                        let health = tainted.parse_health();
                        if matches!(scope, RecoveryScope::Dependents) {
                            assert!(health.is_tier_clean(Main));
                        }
                        if matches!(scope, RecoveryScope::WholeUtterance) {
                            assert!(!health.is_tier_clean(Main));
                        }
                        let observed = Snapshot::compute(&mut tainted, &context).report();
                        assert!(
                            observed.source().semantic_eq(&computed),
                            "taint cannot edit content"
                        );
                        let after = observed.metadata();
                        // Reuse the independent dependency table above: the
                        // metadata producer must obey the same trust boundary.
                        let counts = [
                            tainted_alignment(
                                metadata.mor.as_ref(),
                                after.mor.as_ref(),
                                gates[0].0(health),
                            ),
                            tainted_alignment(
                                metadata.gra.as_ref(),
                                after.gra.as_ref(),
                                gates[1].0(health),
                            ),
                            tainted_alignment(
                                metadata.pho.as_ref(),
                                after.pho.as_ref(),
                                gates[2].0(health),
                            ),
                            tainted_alignment(
                                metadata.mod_.as_ref(),
                                after.mod_.as_ref(),
                                gates[4].0(health),
                            ),
                            tainted_alignment(
                                metadata.sin.as_ref(),
                                after.sin.as_ref(),
                                gates[5].0(health),
                            ),
                            tainted_phon_outcome(
                                metadata.phon.modsyl.as_ref(),
                                after.phon.modsyl.as_ref(),
                                gates[6].0(health),
                                || observed.warning(PhonTierKind::Modsyl),
                            ),
                            tainted_phon_outcome(
                                metadata.phon.phosyl.as_ref(),
                                after.phon.phosyl.as_ref(),
                                gates[7].0(health),
                                || observed.warning(PhonTierKind::Phosyl),
                            ),
                            tainted_phon_outcome(
                                metadata.phon.phoaln.as_ref(),
                                after.phon.phoaln.as_ref(),
                                gates[8].0(health),
                                || observed.warning(PhonTierKind::Phoaln),
                            ),
                        ];
                        for (total, count) in tainted_metadata.iter_mut().zip(counts) {
                            *total += count;
                        }
                        let broad = match scope {
                            RecoveryScope::Main | RecoveryScope::Dropped(_) => None,
                            RecoveryScope::Dependents => Some(0),
                            RecoveryScope::WholeUtterance => Some(1),
                        };
                        if let Some(index) = broad {
                            for (total, count) in
                                broad_recovery_metadata[index].iter_mut().zip(counts)
                            {
                                *total += count;
                            }
                            assert!(gates.iter().all(|(gate, _)| !gate(health)));
                        }
                        if matches!(scope, RecoveryScope::WholeUtterance) {
                            // The stored diagnostics of the main-tier and
                            // `%mor`/`%gra` alignments, and the warning
                            // validation states for each skipped Phon
                            // binding (an outcome stores none).
                            assert!(
                                observed
                                    .source()
                                    .alignment_errors()
                                    .chain(observed.phon_warnings())
                                    .all(|warning| {
                                        warning.message.contains(" and ")
                                            && !warning
                                                .message
                                                .contains("internal parse-health gate")
                                    }),
                                "whole-utterance recovery must identify both damaged sides"
                            );
                        }
                        if gates[3].0(health) {
                            assert_eq!(after.wor_timings, metadata.wor_timings);
                        } else {
                            assert!(after.wor_timings.is_none());
                        }
                    }
                }
                // A wire model may contain serialized alignment pairs. They are
                // never read back, so they cannot restore the parser's
                // provenance proof: decoding keeps no alignment at all.
                let mut cached: talkbank_model::Utterance = serde_json::from_str(
                    &serde_json::to_string(&computed).expect("serialize computed metadata"),
                )
                .expect("decode cached metadata");
                // A recorded recovery travels with the utterance and
                // reads back as recovered; anything else reads back unknown.
                assert_eq!(
                    cached.records_parser_recovery(),
                    computed.records_parser_recovery()
                );
                if computed.records_parser_recovery() {
                    assert!(cached.semantic_eq(&computed));
                    continue;
                }
                assert!(cached.parse_health().is_unknown());
                assert!(cached.alignment_errors().next().is_none());
                assert!(cached.semantic_eq(&computed));
                assert!(
                    cached.alignments().is_none(),
                    "serialized alignments are presentation, never imported"
                );
                let observed = Snapshot::compute(&mut cached, &context)
                    .report()
                    .require_unknown();
                unknown_metadata(&observed);
                assert!(observed.metadata().wor_timings.is_none());
                assert!(
                    observed.source().semantic_eq(&computed),
                    "discarding cached trust cannot edit content"
                );
            }
        }
    }
    assert_eq!(
        health_states, [true; 3],
        "canonical parser and wire paths must witness Unknown, Clean and Tainted"
    );
    assert!(
        alignment_errors > 0,
        "specs must witness diagnosed alignment faults"
    );
    assert!(
        provenance_warnings > 0,
        "wire models must witness provenance warnings"
    );
    assert!(
        header_diagnostics > 0,
        "specs must witness header diagnostics"
    );
    assert!(
        metadata_warnings.iter().all(|count| *count > 0),
        "every structural metadata family needs blocked-provenance witnesses: {metadata_warnings:?}"
    );
    eprintln!("recovery-withdrawal witnesses by metadata family: {tainted_metadata:?}");
    assert!(
        tainted_metadata.iter().all(|count| *count > 0),
        "all structural metadata families need recovery-withdrawal witnesses: {tainted_metadata:?}"
    );
    assert!(
        broad_recovery_metadata
            .iter()
            .flatten()
            .all(|count| *count > 0),
        "both broad recovery scopes need all eight metadata families: {broad_recovery_metadata:?}"
    );
    eprintln!("broad recovery witnesses: {broad_recovery_metadata:?}");
}
