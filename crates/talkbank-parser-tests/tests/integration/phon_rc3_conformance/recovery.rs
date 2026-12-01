//! Recovery and semantic invalidity survive the AST wire boundary.

use super::*;
use talkbank_model::WriteChat;
use talkbank_model::model::dependent_tier::AlignmentPair;

use talkbank_model::model::dependent_tier::{
    ModsylRelation, PhoalnRelation, PhointRelation, PhonRelation, PhosylRelation,
};

fn check_recovery<K: PhonRelation>(
    backends: &Backends,
    name: &str,
    source: &str,
) -> Result<(), TestError> {
    for observed in backends
        .observe(source, TranscriptName::Anonymous)
        .into_array()
    {
        let encoded = observed.file.wire();
        let failure = talkbank_parser_tests::test_error::rejected_json_import(
            encoded,
            TranscriptName::for_path(Path::new(name)),
        );
        let decoded = failure.document();
        let original = observed
            .file
            .utterances()
            .next()
            .expect("fixture utterance");
        let restored = decoded.utterances().next().expect("restored utterance");
        let original_tier = &original
            .dependent_tiers
            .last()
            .expect("malformed tier")
            .tier;
        let restored_tier = &restored.dependent_tiers.last().expect("restored tier").tier;
        let before = original_tier
            .phon_companion::<K>()
            .expect("expected relation")
            .refused()
            .expect("retained grammar refusal")
            .raw();
        let after = restored_tier
            .phon_companion::<K>()
            .expect("expected restored relation")
            .refused()
            .expect("retained restored refusal")
            .raw();
        assert_eq!(before.source(), after.source());
        let span = before
            .location()
            .span()
            .expect("source-bound recovery span");
        assert_eq!(
            source.get(span.start()..span.end()),
            Some(before.source()),
            "{name}"
        );
        assert!(after.location().span().is_none());
        assert!(
            decoded
                .unvalidated_text()
                .into_unvalidated_string()
                .contains(after.source()),
            "wire rendering lost {name}"
        );
        let diagnostics = failure.diagnostics();
        assert!(
            diagnostics
                .iter()
                // The refusal is re-derived from the retained line on
                // readback, so the rule is still named.
                .any(
                    |diagnostic| diagnostic.code == ErrorCode::InvalidDependentTier
                        && diagnostic.message.contains("Phon rule ")
                ),
            "wire-preserved malformed tier lost its invalidity: {diagnostics:?}"
        );
    }
    Ok(())
}

// Test concurrency phon-rc3-conformance-recovery-isolation: immutable shared source owner and per-
// call native models. No writes, workers or shared mutable parser state.

// Test state phon-rc3-conformance-recovery-state: immutable authored error specifications and reference CHAT. Both native parsers and decoded models are local. Schema
// validators exercise actual wire admission.

/// Guards: Four malformed companion lines retain refusal evidence through JSON
/// Kind: wire
/// Not a type: ObservedFile carries the producing model and completed findings.
///   Recovery selection uses sealed PhonRelation parameters, eliminating the independent
///   kind/variant dispatch and its impossible panic. Native tier lowering and JSON must retain each
///   exact malformed raw line, withdraw decoded source spans and reconstruct the numbered E601
///   refusal.
/// State: [phon-rc3-conformance-recovery-state]
/// Concurrency: [phon-rc3-conformance-recovery-isolation]
#[test]
fn malformed_rc3_tiers_retain_recovery_across_json() -> Result<(), TestError> {
    let backends = Backends::new()?;
    check_recovery::<PhoalnRelation>(
        &backends,
        "rules/E601/malformed-phoaln.cha",
        include_str!("../../../../../spec/rules/E601/malformed-phoaln.cha"),
    )?;
    check_recovery::<PhointRelation>(
        &backends,
        "rules/E601/malformed-phoint.cha",
        include_str!("../../../../../spec/rules/E601/malformed-phoint.cha"),
    )?;
    let model = "rules/E601/doubled-space-in-modsyl.cha";
    check_recovery::<ModsylRelation>(&backends, model, &repo_paths::spec_example(model))?;
    let actual = "rules/E601/doubled-space-in-phosyl.cha";
    check_recovery::<PhosylRelation>(&backends, actual, &repo_paths::spec_example(actual))?;
    Ok(())
}

/// Guards: Nonbreaking interval text retains its source-comparison failure after JSON
/// Kind: wire
/// Not a type: ObservedFile carries the producing model and completed findings.
///   Recovery selection uses sealed PhonRelation parameters, eliminating the independent
///   kind/variant dispatch and its impossible panic. The actual NBSP token must survive native
///   lowering and serde before E745 source reconstruction rejects its semantic mismatch.
/// State: [phon-rc3-conformance-recovery-state]
/// Concurrency: [phon-rc3-conformance-recovery-isolation]
#[test]
fn interval_lexical_text_retains_its_semantic_failure_after_json() -> Result<(), TestError> {
    let source = talkbank_parser_tests::repo_paths::spec_example(
        "rules/E745/no-break-space-in-the-text.cha",
    );
    let backends = Backends::new()?;
    for observed in backends
        .observe(&source, TranscriptName::Anonymous)
        .into_array()
    {
        assert!(
            observed.parsed.diagnostics().is_empty(),
            "lexical text was rejected before source comparison"
        );
        let encoded = observed.file.wire();
        let failure = talkbank_parser_tests::test_error::rejected_json_import(
            encoded,
            TranscriptName::Anonymous,
        );
        let utterance = failure
            .document()
            .utterances()
            .next()
            .expect("restored utterance");
        let DependentTier::Phoint(tier) = &utterance
            .dependent_tiers
            .last()
            .expect("interval tier")
            .tier
        else {
            panic!("lexical interval content became raw recovery");
        };
        assert_eq!(tier.groups.items()[0].phones[0].phone.as_str(), "a\u{00a0}");
        assert_eq!(
            failure
                .diagnostics()
                .iter()
                .map(|diagnostic| diagnostic.code)
                .collect::<Vec<_>>(),
            [ErrorCode::PhointPhoneReconstructionMismatch]
        );
    }
    Ok(())
}

/// Guards: Explicit null alignment pairs remain grammatical and semantically invalid
/// Kind: wire
/// Not a type: ObservedFile carries the producing model and completed findings.
///   Recovery selection uses sealed PhonRelation parameters, eliminating the independent
///   kind/variant dispatch and its impossible panic. External JSON must distinguish explicit null
///   keys from missing keys, and decoding must preserve the pair before actual alignment validation
///   rejects it.
/// State: [phon-rc3-conformance-recovery-state]
/// Concurrency: [phon-rc3-conformance-recovery-isolation]
#[test]
fn parsed_null_pair_remains_explicit_and_invalid_after_json() -> Result<(), TestError> {
    let name = "malformed-pair.cha";
    let source = include_str!("../../../../../spec/rules/E739/malformed-pair.cha");
    let backends = Backends::new()?;
    let schema = serde_json::to_value(schemars::schema_for!(AlignmentPair))?;
    let validator = jsonschema::validator_for(&schema).expect("alignment pair schema");
    for observed in backends
        .observe(source, TranscriptName::for_path(Path::new(name)))
        .into_array()
    {
        let pair = &observed
            .file
            .utterances()
            .next()
            .expect("utterance")
            .phoaln_tier()
            .expect("parsed alignment")
            .words
            .items()[0]
            .pairs[0];
        assert!(pair.is_null_pair());
        let value = serde_json::to_value(pair)?;
        assert!(
            validator.is_valid(&value),
            "explicit nulls are grammatical recovery evidence"
        );
        for field in ["source", "target"] {
            let mut omitted = value.clone();
            omitted.as_object_mut().expect("pair object").remove(field);
            assert!(
                !validator.is_valid(&omitted),
                "schema accepted omitted {field}"
            );
            assert!(serde_json::from_value::<AlignmentPair>(omitted).is_err());
        }
        let encoded = observed.file.wire();
        let failure = talkbank_parser_tests::test_error::rejected_json_import(
            encoded,
            TranscriptName::for_path(Path::new(name)),
        );
        assert!(
            failure
                .document()
                .utterances()
                .next()
                .expect("restored utterance")
                .phoaln_tier()
                .expect("restored alignment")
                .words
                .items()[0]
                .pairs[0]
                .is_null_pair()
        );
        let diagnostics = failure.diagnostics();
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == ErrorCode::PhoalnPairMalformed)
        );
    }
    Ok(())
}

/// Guards: The complete D8 unlisted-character source survives either lexical outcome
/// Kind: boundary
/// Not a type: ObservedFile carries the producing model and completed findings.
///   Recovery selection uses sealed PhonRelation parameters, eliminating the independent
///   kind/variant dispatch and its impossible panic. Exact UTF-8 kæt~ must be preserved by both
///   native parsers or rejected with completed error findings, since the opaque lexical model
///   intentionally accepts arbitrary text.
/// State: [phon-rc3-conformance-recovery-state]
/// Concurrency: [phon-rc3-conformance-recovery-isolation]
#[test]
fn d8_unlisted_character_cannot_become_a_successful_prefix() -> Result<(), TestError> {
    // Exact rejected source-word example from RC3 D8. This checks lexical
    // preservation only; a built opaque PhoWord is not D8 admission evidence.
    const SOURCE: &str = "kæt~";
    fn check(parser: &impl ChatParser) {
        let errors = ErrorCollector::new();
        let outcome = parser.parse_pho_tier(SOURCE, 0, &errors);
        let completed =
            CompletedDiagnostics::admit(errors.into_vec()).expect("lexical attempt completed");
        match outcome {
            ParseOutcome::Rejected => assert!(
                completed
                    .diagnostics()
                    .iter()
                    .any(|diagnostic| diagnostic.is_error()),
                "rejection must retain its diagnostic"
            ),
            ParseOutcome::Parsed(tier) => match tier.items.as_slice() {
                [talkbank_model::PhoItem::Word(word)] => assert_eq!(word.as_str(), SOURCE),
                other => panic!("the complete D8 specimen was not preserved: {other:?}"),
            },
        }
    }
    check(&talkbank_parser::TreeSitterParser::new()?);
    check(&talkbank_parser_re2c::Re2cParser::new());
    Ok(())
}

/// Guards: retired x-prefixed Phon names stay uninterpreted with four commented-tier warnings
/// Kind: wire
/// Not a type: ObservedFile now owns an immutable ModelReview through ReviewedFile, lends its
///   completed diagnostics directly, and only consuming into_uncomputed withdraws computations
///   before raw mutation. Actual raw labels/payloads and JSON must not acquire structured
///   interpretation or silently evade suspicious-tier warnings.
/// State: Compiled-in authored E771 source; each backend owns its immutable review and
///   independently decoded JSON model.
/// Concurrency: Local parser/model/wire observations; no filesystem effects or mutable sharing.
#[test]
fn former_phon_names_remain_uninterpreted_through_parse_wire_and_validation()
-> Result<(), TestError> {
    const SOURCE: &str = include_str!(
        "../../../../../spec/rules/E771/former-x-prefixed-forms-remain-uninterpreted-custom-tiers.cha"
    );
    let backends = Backends::new()?;
    for observed in backends
        .observe(SOURCE, TranscriptName::Anonymous)
        .into_array()
    {
        assert!(observed.parsed.diagnostics().is_empty());
        assert_eq!(observed.codes(), vec![ErrorCode::CommentedStandardTier; 4]);
        assert!(
            observed
                .validation_diagnostics()
                .iter()
                .all(|warning| warning.severity() == talkbank_model::Severity::Warning)
        );
        let utterance = observed
            .file
            .utterances()
            .next()
            .expect("custom-tier utterance");
        assert_eq!(utterance.dependent_tiers.len(), 4);
        for (entry, (label, payload)) in utterance.dependent_tiers.iter().zip([
            ("xmodsyl", "this has no constituent codes"),
            ("xphosyl", "a:Q"),
            ("xphoaln", "∅↔∅"),
            ("xphoint", "no timing bullet here"),
        ]) {
            let DependentTier::UserDefined(custom) = &entry.tier else {
                panic!(
                    "{label} acquired structured interpretation: {:?}",
                    entry.tier
                );
            };
            assert_eq!(custom.label.as_str(), label);
            assert_eq!(custom.content.as_deref(), Some(payload));
            assert_eq!(entry.kind(), label);
            assert!(
                talkbank_model::generated::phon_tier_labels::PhonTierKind::from_label(label)
                    .is_none()
            );
        }
        assert!(utterance.modsyl_tier().is_none());
        assert!(utterance.phosyl_tier().is_none());
        assert!(utterance.phoaln_tier().is_none());
        assert!(utterance.phoint_tier().is_none());
        let alignments = utterance
            .alignments()
            .expect("completed alignment computation");
        assert!(alignments.phon.modsyl.is_none());
        assert!(alignments.phon.phosyl.is_none());
        assert!(alignments.phon.phoaln.is_none());
        for (warning, entry) in observed
            .validation_diagnostics()
            .iter()
            .zip(&utterance.dependent_tiers)
        {
            assert_eq!(warning.location.span(), entry.tier.location().span());
        }
        assert_eq!(
            observed.file.unvalidated_text().into_unvalidated_string(),
            SOURCE
        );
        let wire = observed.file.wire();
        let restored =
            talkbank_model::validation::ValidChatFile::from_json(wire, TranscriptName::Anonymous)
                .map_err(|refusal| {
                TestError::Failure(format!(
                    "custom text was reinterpreted after import: {refusal}"
                ))
            })?;
        assert_eq!(restored.to_chat_string(), SOURCE);
        assert!(
            restored
                .document()
                .utterances()
                .flat_map(|u| &u.dependent_tiers)
                .all(|entry| matches!(entry.tier, DependentTier::UserDefined(_)))
        );
        let warnings = restored.diagnostics();
        assert_eq!(warnings.len(), 4);
        assert!(
            warnings
                .iter()
                .all(|warning| warning.code == ErrorCode::CommentedStandardTier)
        );
    }
    Ok(())
}

/// Guards: The canonical valid interval tag passes the schema, the recovery-only tag is omitted
///   from it, and retired wire tags are refused by both schema and serde
/// Kind: wire
/// Not a type: ObservedFile carries the producing model and completed findings.
///   Recovery selection uses sealed PhonRelation parameters, eliminating the independent
///   kind/variant dispatch and its impossible panic. Actual serde and the generated JSON Schema
///   must agree on the exact Phoint tag, the schema must omit UnparsedPhoint, and both must refuse
///   the obsolete x-prefixed bytes.
/// State: [phon-rc3-conformance-recovery-state]
/// Concurrency: [phon-rc3-conformance-recovery-isolation]
#[test]
fn canonical_interval_wire_has_no_retired_tag() -> Result<(), TestError> {
    let backends = Backends::new()?;
    let schema = serde_json::to_value(schemars::schema_for!(DependentTier))?;
    let validator = jsonschema::validator_for(&schema).expect("dependent-tier schema");
    // The public schema describes valid transcripts, so it omits the
    // recovery-only `UnparsedPhoint`; serde still reads its canonical tag.
    enum Schema {
        Published,
        RecoveryOnly,
    }
    for (source, canonical, retired, published) in [
        (
            include_str!("../../../../../corpus/reference/tiers/phon-intervals.cha"),
            "Phoint",
            "Xphoint",
            Schema::Published,
        ),
        (
            include_str!("../../../../../spec/rules/E601/malformed-phoint.cha"),
            "UnparsedPhoint",
            "UnparsedXphoint",
            Schema::RecoveryOnly,
        ),
    ] {
        for observed in backends
            .observe(source, TranscriptName::Anonymous)
            .into_array()
        {
            let entry = observed
                .file
                .utterances()
                .next()
                .expect("utterance")
                .dependent_tiers
                .last()
                .expect("interval tier");
            let mut wire = serde_json::to_value(&entry.tier)?;
            assert_eq!(wire["type"], canonical);
            assert_eq!(
                validator.is_valid(&wire),
                matches!(published, Schema::Published),
                "{canonical}"
            );
            wire["type"] = retired.into();
            assert!(
                !validator.is_valid(&wire),
                "retired tag {retired} admitted by schema"
            );
            assert!(serde_json::from_value::<DependentTier>(wire).is_err());
        }
    }
    Ok(())
}
