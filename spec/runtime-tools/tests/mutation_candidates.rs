//! Policy and byte-preservation checks using canonical CHAT fixtures.
use spec_runtime_tools::mutation::{AdmittedSeed, SeedRejection};
use talkbank_model::RuleSelection;
use talkbank_model::model::{FileStem, TranscriptName};
use talkbank_parser::TreeSitterParser;

// Test concurrency runtime-tools-mutation-candidates-isolation: local seeds/candidates/parsers;
// child outputs are awaited and no canonical sources are written.

// Test state runtime-tools-mutation-candidates-state: compiled-in canonical source/control bytes
// for pure candidate contracts; the CLI journey alone reads canonical paths and runs actual child
// processes.

/// Guards: all canonical terminators produce exact reversible source deletions
/// Kind: contract
/// Not a type: AdmittedSeed binds validated source, transcript name, rules and computed model;
///   deletion candidates borrow exact source ranges and remain explicitly unreviewed proposals.
///   Native terminal locations and byte slicing must retain independent authored spellings.
/// State: [runtime-tools-mutation-candidates-state]
/// Concurrency: [runtime-tools-mutation-candidates-isolation]
#[test]
fn canonical_terminators_delete_only_their_source_bytes() -> anyhow::Result<()> {
    let parser = TreeSitterParser::new()?;
    let standard = include_str!("../../../corpus/reference/content/terminators-standard.cha");
    assert_eq!(
        standard,
        include_str!("../../rules/E305/admitted-standard-terminator-reference.cha")
    );
    let promoted = [
        include_str!("../../rules/E305/delete-only-turn-1-s-terminator.cha"),
        include_str!("../../rules/E305/delete-only-turn-2-s-terminator.cha"),
        include_str!("../../rules/E305/delete-only-turn-3-s-terminator.cha"),
        include_str!("../../rules/E305/delete-only-turn-4-s-terminator.cha"),
    ];
    for (source, expected, promoted) in [
        (standard, &[".", "?", "!", "."][..], Some(promoted)),
        (
            include_str!("../../../corpus/reference/content/terminators-continuation.cha"),
            &["+...", "+/.", ".", "+//.", "+."][..],
            None,
        ),
        (
            include_str!("../../../corpus/reference/content/terminators-quote-and-special.cha"),
            &["+\"/.", ".", "+\"."][..],
            None,
        ),
    ] {
        let seed = AdmittedSeed::admit(
            &parser,
            source,
            TranscriptName::Anonymous,
            RuleSelection::new(),
        )?;
        let candidates = seed.terminator_deletions().collect::<Result<Vec<_>, _>>()?;
        assert_eq!(candidates.len(), expected.len());
        for (index, (candidate, removed)) in candidates.iter().zip(expected).enumerate() {
            assert_eq!(candidate.removed(), *removed);
            let mut rendered = candidate.render();
            if let Some(promoted) = promoted {
                assert_eq!(promoted.get(index), Some(&rendered.as_str()));
            }
            rendered.insert_str(candidate.range().start, removed);
            assert_eq!(rendered, source);
        }
    }
    Ok(())
}

/// Guards: parse failure and filename-policy invalidity refuse seed capability distinctly
/// Kind: boundary
/// Not a type: AdmittedSeed binds validated source, transcript name, rules and computed model;
///   deletion candidates borrow exact source ranges and remain explicitly unreviewed proposals. Raw
///   source/name inputs can fail different admission phases.
/// State: [runtime-tools-mutation-candidates-state]
/// Concurrency: [runtime-tools-mutation-candidates-isolation]
#[test]
fn malformed_and_semantically_invalid_seeds_are_refused() -> anyhow::Result<()> {
    let parser = TreeSitterParser::new()?;
    let malformed =
        include_str!("../../rules/E316/delete-only-the-colon-while-retaining-the-required-tab.cha");
    assert!(matches!(
        AdmittedSeed::admit(&parser, malformed, TranscriptName::Anonymous, RuleSelection::new()),
        Err(SeedRejection::Parse(diagnostics)) if !diagnostics.is_empty()
    ));
    let media = include_str!("../../rules/E531/other_sample.cha");
    AdmittedSeed::admit(
        &parser,
        media,
        TranscriptName::Named(FileStem::from_stem("media_sample")?),
        RuleSelection::new(),
    )?;
    assert!(matches!(
        AdmittedSeed::admit(&parser, media, TranscriptName::Named(FileStem::from_stem("other_sample")?), RuleSelection::new()),
        Err(SeedRejection::Validation(diagnostics)) if diagnostics.iter().any(|error| error.code.to_string() == "E531")
    ));
    Ok(())
}

/// Guards: legal absent CA terminator yields no invented deletion
/// Kind: policy
/// Not a type: AdmittedSeed binds validated source, transcript name, rules and computed model;
///   deletion candidates borrow exact source ranges and remain explicitly unreviewed proposals.
///   Real source absence must not fabricate candidate extent under either current policy.
/// State: [runtime-tools-mutation-candidates-state]
/// Concurrency: [runtime-tools-mutation-candidates-isolation]
#[test]
fn ca_absent_terminator_admits_no_deletion_under_either_policy() -> anyhow::Result<()> {
    let parser = TreeSitterParser::new()?;
    let source = include_str!(
        "../../rules/E305/conversation-analysis-mode-waives-the-terminator-requirement.cha"
    );
    for rules in [
        RuleSelection::new(),
        RuleSelection::new().with_strict_linkers(),
    ] {
        let seed = AdmittedSeed::admit(
            &parser,
            source,
            TranscriptName::Named(FileStem::from_stem(
                "conversation-analysis-mode-waives-the-terminator-requirement",
            )?),
            rules,
        )?;
        assert_eq!(seed.rules(), rules);
        assert_eq!(seed.terminator_deletions().count(), 0);
    }
    Ok(())
}

/// Guards: CA completion admits default candidate but strict rule rejects its seed
/// Kind: policy
/// Not a type: AdmittedSeed binds validated source, transcript name, rules and computed model;
///   deletion candidates borrow exact source ranges and remain explicitly unreviewed proposals.
///   Different rule selections establish different real source-validity scopes.
/// State: [runtime-tools-mutation-candidates-state]
/// Concurrency: [runtime-tools-mutation-candidates-isolation]
#[test]
fn ca_other_completion_requires_selected_strict_linker_rule() -> anyhow::Result<()> {
    let parser = TreeSitterParser::new()?;
    let source = include_str!(
        "../../rules/E354/ca-terminator-exemption-does-not-invent-trailing-off-evidenc.cha"
    );
    let name = TranscriptName::Named(FileStem::from_stem(
        "ca-terminator-exemption-does-not-invent-trailing-off-evidenc",
    )?);
    let seed = AdmittedSeed::admit(&parser, source, name, RuleSelection::new())?;
    let candidates = seed.terminator_deletions().collect::<Result<Vec<_>, _>>()?;
    assert_eq!(candidates.len(), 1);
    assert_eq!(candidates[0].removed(), ".");
    let mut restored = candidates[0].render();
    restored.insert_str(candidates[0].range().start, candidates[0].removed());
    assert_eq!(restored, source);
    assert!(matches!(
        AdmittedSeed::admit(&parser, source, name, RuleSelection::new().with_strict_linkers()),
        Err(SeedRejection::Validation(diagnostics))
            if diagnostics.iter().any(|error| error.code.to_string() == "E354")
    ));
    Ok(())
}

/// Guards: valid strict completion yields both exact reversible terminator deletions
/// Kind: contract
/// Not a type: AdmittedSeed binds validated source, transcript name, rules and computed model;
///   deletion candidates borrow exact source ranges and remain explicitly unreviewed proposals.
///   Actual source terminator boundaries determine the two candidate edits.
/// State: [runtime-tools-mutation-candidates-state]
/// Concurrency: [runtime-tools-mutation-candidates-isolation]
#[test]
fn strict_valid_other_completion_has_two_complete_deletions() -> anyhow::Result<()> {
    let parser = TreeSitterParser::new()?;
    let source = include_str!(
        "../../rules/E354/other-completion-follows-an-explicitly-trailing-off-turn.cha"
    );
    let seed = AdmittedSeed::admit(
        &parser,
        source,
        TranscriptName::Named(FileStem::from_stem(
            "other-completion-follows-an-explicitly-trailing-off-turn",
        )?),
        RuleSelection::new().with_strict_linkers(),
    )?;
    let candidates = seed.terminator_deletions().collect::<Result<Vec<_>, _>>()?;
    assert_eq!(candidates.len(), 2);
    assert_eq!(
        candidates
            .iter()
            .map(|candidate| candidate.removed())
            .collect::<Vec<_>>(),
        vec!["+...", "."]
    );
    for candidate in candidates {
        let mut restored = candidate.render();
        restored.insert_str(candidate.range().start, candidate.removed());
        assert_eq!(restored, source);
    }
    Ok(())
}

/// Guards: timed deletion candidates preserve every neighboring byte and match promoted specs
/// Kind: wire
/// Not a type: AdmittedSeed binds validated source, transcript name, rules and computed model;
///   deletion candidates borrow exact source ranges and remain explicitly unreviewed proposals.
///   Byte-level removal must not absorb media or dependent source payloads.
/// State: [runtime-tools-mutation-candidates-state]
/// Concurrency: [runtime-tools-mutation-candidates-isolation]
#[test]
fn timed_seed_keeps_bullets_pictures_and_dependent_tiers_intact() -> anyhow::Result<()> {
    let parser = TreeSitterParser::new()?;
    let source = include_str!("../../../corpus/reference/content/media-bullets.cha");
    let seed = AdmittedSeed::admit(
        &parser,
        source,
        TranscriptName::Named(FileStem::from_stem("media-bullets")?),
        RuleSelection::new(),
    )?;
    let candidates = seed.terminator_deletions().collect::<Result<Vec<_>, _>>()?;
    assert_eq!(candidates.len(), 2);
    let promoted = [
        include_str!("../../rules/E305/delete-only-the-first-period.cha"),
        include_str!("../../rules/E305/delete-only-the-second-question-mark.cha"),
    ];
    // Each promoted example's `@Media` names its own file (E531), so the
    // comparisons set that one line aside; every other byte must agree.
    fn without_media(text: &str) -> String {
        text.split_inclusive('\n')
            .filter(|line| !line.starts_with("@Media:\t"))
            .collect()
    }
    assert_eq!(
        without_media(source),
        without_media(include_str!("../../rules/E305/timed-reference-control.cha"))
    );
    for ((candidate, removed), promoted) in candidates.iter().zip([".", "?"]).zip(promoted) {
        assert_eq!(candidate.removed(), removed);
        assert_eq!(without_media(&candidate.render()), without_media(promoted));
        let mut restored = candidate.render();
        restored.insert_str(candidate.range().start, removed);
        assert_eq!(restored, source);
    }
    Ok(())
}

/// Guards: candidate CLI retains seed/name/rules while invalid seeds publish no stdout
/// Kind: journey
/// Not a type: AdmittedSeed binds validated source, transcript name, rules and computed model;
///   deletion candidates borrow exact source ranges and remain explicitly unreviewed proposals.
///   Actual child protocol and runtime admission must never promote proposals into diagnostic
///   claims.
/// State: [runtime-tools-mutation-candidates-state]
/// Concurrency: [runtime-tools-mutation-candidates-isolation]
#[test]
fn cli_retains_seed_provenance_and_refuses_invalid_input_without_output() -> anyhow::Result<()> {
    let root = generators::repo_paths::RepoRoot::resolve(None)?;
    let input = root.join("corpus/reference/content/terminators-standard.cha");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_mutation_candidates"))
        .arg(&input)
        .output()?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let batch: serde_json::Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(batch["seed"], std::fs::read_to_string(&input)?);
    assert_eq!(batch["transcript_stem"], "terminators-standard");
    assert_eq!(batch["strict_linkers"], false);
    let candidates = batch["candidates"]
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("missing candidate array"))?;
    assert_eq!(candidates.len(), 4);
    for candidate in candidates {
        assert_eq!(candidate["assessment"], "unreviewed");
        assert_eq!(candidate["mutation"], "delete_main_terminator");
        assert!(candidate.get("expected_error").is_none());
    }
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_mutation_candidates"))
        .arg(
            root.join("spec/rules/E316/delete-only-the-colon-while-retaining-the-required-tab.cha"),
        )
        .output()?;
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("seed parsing was not diagnostic-free")
    );
    let ca_other_completion = root
        .join("spec/rules/E354/ca-terminator-exemption-does-not-invent-trailing-off-evidenc.cha");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_mutation_candidates"))
        .arg(&ca_other_completion)
        .output()?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let default_batch: serde_json::Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(default_batch["strict_linkers"], false);
    assert_eq!(
        default_batch["candidates"].as_array().map(Vec::len),
        Some(1)
    );
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_mutation_candidates"))
        .arg(&ca_other_completion)
        .arg("--strict-linkers")
        .output()?;
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("E354"));
    Ok(())
}
