//! The two parser backends compared with each other, not only with a verdict.
//!
//! Compare complete peer diagnostics on the same Chatter-authored sources.
//!
//! The authored cases below pin the Phon admission order (presence, then
//! group pause, then grammar; exactly one stops a tier), the scope of parse
//! health, and the ownership of a source tier's D8 failure.

use std::collections::BTreeMap;
use std::path::Path;

use talkbank_model::alignment::PhonAlignmentOutcome;
use talkbank_model::{
    DependentTier, ErrorCode, ErrorCollector, TranscriptName, Validate, ValidationContext,
};

use super::{Backends, ObservedFile, PHON_TIER_FINDINGS, PerBackend, Rule};
use talkbank_parser_tests::test_error::TestError;

/// The bullet delimiter (D7), written as an escape so no raw control byte
/// sits in this source file.
const B: char = '\u{0015}';

/// One synthetic utterance inside the minimal valid CHAT envelope.
fn chat(utterance_lines: &str) -> String {
    format!(
        "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Target_Child\n@ID:\teng|corpus|CHI|||||Target_Child|||\n{utterance_lines}@End\n"
    )
}

/// Both backends' observations of one source.
fn observe_pair(source: &str, name: &str) -> Result<PerBackend<ObservedFile>, TestError> {
    let name = TranscriptName::for_path(Path::new(name));
    Ok(Backends::new()?.observe(source, name))
}

/// The diagnostic codes of one observation as a multiset.
fn code_counts(observed: &ObservedFile) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    for code in observed.codes() {
        *counts.entry(code.to_string()).or_default() += 1;
    }
    counts
}

/// Every diagnostic of one observation with the given code.
fn messages(observed: &ObservedFile, code: ErrorCode) -> Vec<&str> {
    observed
        .diagnostics()
        .filter(|diagnostic| diagnostic.code == code)
        .map(|diagnostic| diagnostic.message.as_str())
        .collect()
}

/// Plain `%pho` lines with no Phon companion: both backends read each line's
/// word whole, and D8 (E773) refuses a plus that does not join two phones.
fn compound_marker_cases() -> Vec<(&'static str, String)> {
    [
        ("compound/between-segments", "foo+bar"),
        ("compound/trailing-plus", "foo+"),
        ("compound/leading-plus", "+foo"),
        ("compound/doubled-plus", "foo++bar"),
        ("compound/lone-plus", "+"),
    ]
    .into_iter()
    .map(|(name, body)| (name, format!("*CHI:\tfoo .\n%pho:\t{body}\n")))
    .collect()
}

/// Authored cases: `(name, utterance lines)`.
fn authored_cases() -> Vec<(&'static str, String)> {
    vec![
        (
            "order/phoaln-grammar-and-missing-source",
            "*CHI:\tcat .\n%pho:\tk\u{00E6}t\n%phoaln:\tk\u{2194}k,\u{00E6}\u{2194}\n".to_owned(),
        ),
        (
            "order/phoint-grammar-and-missing-source",
            format!("*CHI:\tcat .\n%phoint:\tk {B}0_100{B} \u{00E6}\n"),
        ),
        (
            "order/phosyl-grammar-and-missing-source",
            "*CHI:\tcat .\n%phosyl:\tk:O  a:N\n".to_owned(),
        ),
        (
            "order/phoaln-grammar-and-group-pause",
            "*CHI:\tcat .\n%mod:\tk\u{00E6}t\n%pho:\t\u{2039}k\u{00E6} (.) t\u{203A}\n%phoaln:\tk\u{2194}k,\u{00E6}\u{2194}\n"
                .to_owned(),
        ),
        (
            "order/phosyl-grammar-alone",
            "*CHI:\tcat .\n%pho:\tka\n%phosyl:\tk:O  a:N\n".to_owned(),
        ),
        (
            "order/phoaln-grammar-alone",
            "*CHI:\tcat .\n%mod:\tka\n%pho:\tka\n%phoaln:\tk\u{2194}k,a\u{2194}\n".to_owned(),
        ),
        (
            "order/phoint-grammar-alone",
            format!("*CHI:\tcat .\n%pho:\tka\n%phoint:\tk {B}0_100{B} a\n"),
        ),
        (
            "health/refused-phosyl-leaves-other-tiers-judged",
            "*CHI:\tfoo bar .\n%mor:\tn|foo .\n%mod:\tka ta ti\n%pho:\tka\n%phosyl:\tk:O  a:N\n"
                .to_owned(),
        ),
        (
            "source/d8-refusal-reported-once",
            format!(
                "*CHI:\tcat .\n%pho:\tta..ta\n%phosyl:\tt:Oa:T..t:Oa:N\n%phoint:\tt {B}100_100{B} a {B}100_200{B} t {B}200_250{B} a {B}250_300{B}\n"
            ),
        ),
        (
            "d8/group-with-major-mark-part",
            "*CHI:\tyyy .\n%mod:\t*\n%pho:\t\u{2039}ta \u{2016} ka\u{203A}\n%phosyl:\tt:Oa:N\u{2016}k:Oa:N\n%phoaln:\t\u{2205}\u{2194}t,\u{2205}\u{2194}a,\u{2205}\u{2194}k,\u{2205}\u{2194}a,*\u{2194}\u{2205}\n"
                .to_owned(),
        ),
        (
            "d8/group-with-minor-mark-part",
            "*CHI:\tyyy .\n%pho:\t\u{2039}ta | ka\u{203A}\n%phosyl:\tt:Oa:N|k:Oa:N\n".to_owned(),
        ),
        (
            "d8/group-of-marks-alone",
            "*CHI:\tyyy .\n%mod:\t*\n%pho:\t\u{2039}\u{2016} |\u{203A}\n%phosyl:\t\u{2016}|\n%phoaln:\t*\u{2194}\u{2205}\n"
                .to_owned(),
        ),
        (
            "d8/bare-mark-word",
            "*CHI:\tyyy .\n%pho:\t\u{2016}\n%phosyl:\t\u{2016}\n".to_owned(),
        ),
    ]
}

// Test concurrency phon-rc3-conformance-backend-agreement-isolation: immutable source populations
// and local observations; independent backend/API/cache-scope comparisons intentionally perform
// distinct computations.

// Test state phon-rc3-conformance-backend-agreement-state: local CHAT sources and completed
// parser/model observations owned by each case.

/// Guards: Chatter-authored sources report identical code multisets from both
///   backends
/// Kind: contract
/// Not a type: PerBackend retains each completed native observation; source/companion admission
///   carries typed Phon refusal and computed findings. Independent native grammars must satisfy actual
///   source diagnostic obligations rather than borrowing another backend's evidence.
/// State: [phon-rc3-conformance-backend-agreement-state]
/// Concurrency: [phon-rc3-conformance-backend-agreement-isolation]
#[test]
fn both_backends_report_the_same_codes() -> Result<(), TestError> {
    let backends = Backends::new()?;
    let mut differences = Vec::new();
    for (name, lines) in authored_cases().into_iter().chain(compound_marker_cases()) {
        let pair = backends.observe(&chat(&lines), TranscriptName::Anonymous);
        let (primary, native) = (code_counts(&pair.tree_sitter), code_counts(&pair.re2c));
        if primary != native {
            differences.push(format!("{name}: tree-sitter {primary:?}, re2c {native:?}"));
        }
    }
    assert!(
        differences.is_empty(),
        "backend differences:\n{}",
        differences.join("\n")
    );
    Ok(())
}

fn authored(name: &str) -> Result<PerBackend<ObservedFile>, TestError> {
    let (_, lines) = authored_cases()
        .into_iter()
        .find(|(case, _)| *case == name)
        .expect("authored case name");
    observe_pair(&chat(&lines), name)
}

/// A companion that both lacks its source and fails its grammar breaks
/// exactly one rule, the presence rule, and nothing else is said about it.
/// Guards: missing Phon source outranks companion grammar exactly once
/// Kind: policy
/// Not a type: PerBackend retains each completed native observation; source/companion admission
///   carries typed Phon refusal and computed findings. Semantic rule priority depends on actual
///   source/companion presence and must not cascade.
/// State: [phon-rc3-conformance-backend-agreement-state]
/// Concurrency: [phon-rc3-conformance-backend-agreement-isolation]
#[test]
fn a_missing_source_is_the_only_report_for_an_ungrammatical_companion() -> Result<(), TestError> {
    for (case, rule) in [
        (
            "order/phoaln-grammar-and-missing-source",
            Rule::AlignmentSources,
        ),
        (
            "order/phoint-grammar-and-missing-source",
            Rule::IntervalSource,
        ),
        ("order/phosyl-grammar-and-missing-source", Rule::SylSource),
    ] {
        let marker = rule.citation().to_string();
        for (backend, observed) in authored(case)?.each() {
            assert_eq!(
                observed.codes(),
                [ErrorCode::PhonSourceMissing],
                "{backend} {case}"
            );
            let presence = messages(observed, ErrorCode::PhonSourceMissing);
            assert!(
                presence[0].contains(&marker),
                "{backend} {case}: {presence:?}"
            );
        }
    }
    Ok(())
}

/// A pause inside a source group outranks the companion's grammar failure.
/// Guards: source-group pause outranks companion grammar refusal
/// Kind: policy
/// Not a type: PerBackend retains each completed native observation; source/companion admission
///   carries typed Phon refusal and computed findings. Actual source group content chooses a distinct
///   admission-priority refusal.
/// State: [phon-rc3-conformance-backend-agreement-state]
/// Concurrency: [phon-rc3-conformance-backend-agreement-isolation]
#[test]
fn a_group_pause_is_the_only_report_for_an_ungrammatical_companion() -> Result<(), TestError> {
    let case = "order/phoaln-grammar-and-group-pause";
    for (backend, observed) in authored(case)?.each() {
        assert_eq!(
            observed.codes(),
            [ErrorCode::PhonGroupPause],
            "{backend} {case}"
        );
        let pause = messages(observed, ErrorCode::PhonGroupPause);
        assert!(
            pause[0].contains(&Rule::AlignmentGroupPause.citation().to_string()),
            "{backend}: {pause:?}"
        );
    }
    Ok(())
}

/// With its sources present and free of group pauses, a companion the grammar
/// refuses reports that grammar rule once, by number, during validation.
/// Guards: companion grammar refusal is one validation finding naming its rule
/// Kind: contract
/// Not a type: PerBackend retains each completed native observation; source/companion admission
///   carries typed Phon refusal and computed findings. Native grammar evidence must be carried into semantic
///   rule reporting without parser duplication.
/// State: [phon-rc3-conformance-backend-agreement-state]
/// Concurrency: [phon-rc3-conformance-backend-agreement-isolation]
#[test]
fn a_grammar_refusal_names_its_rule_and_is_the_only_report() -> Result<(), TestError> {
    for (case, rule) in [
        ("order/phosyl-grammar-alone", Rule::SylGrammar),
        ("order/phoaln-grammar-alone", Rule::AlignmentGrammar),
        ("order/phoint-grammar-alone", Rule::IntervalGrammar),
    ] {
        let marker = rule.citation().to_string();
        for (backend, observed) in authored(case)?.each() {
            assert_eq!(
                observed.codes(),
                [ErrorCode::InvalidDependentTier],
                "{backend} {case}"
            );
            assert!(
                observed.parsed.diagnostics().is_empty(),
                "{backend} {case}: the parser must not report a Phon grammar rule"
            );
            let grammar = messages(observed, ErrorCode::InvalidDependentTier);
            assert!(
                grammar[0].contains(&marker),
                "{backend} {case}: {grammar:?}"
            );
        }
    }
    Ok(())
}

/// One refused `%phosyl` body withdraws trust in `%phosyl` alone. The other
/// tiers' real alignment errors are still reported, and nothing claims that
/// `%mor`, `%pho` or `%mod` "had parse errors".
/// Guards: refused phosyl alone is tainted while unrelated alignment errors still fire
/// Kind: contract
/// Not a type: PerBackend retains each completed native observation; source/companion admission
///   carries typed Phon refusal and computed findings. Actual tier-local recovery and computed outcomes must
///   not overtaint neighboring source domains.
/// State: [phon-rc3-conformance-backend-agreement-state]
/// Concurrency: [phon-rc3-conformance-backend-agreement-isolation]
#[test]
fn a_refused_companion_does_not_taint_other_tiers() -> Result<(), TestError> {
    let case = "health/refused-phosyl-leaves-other-tiers-judged";
    for (backend, observed) in authored(case)?.each() {
        let codes = observed.codes();
        assert!(
            !codes.contains(&ErrorCode::TierValidationError),
            "{backend}: a skipped-alignment warning for an untouched tier: {codes:?}"
        );
        for expected in [
            ErrorCode::InvalidDependentTier,
            ErrorCode::MorCountMismatchTooFew,
            ErrorCode::PhoCountMismatchTooFew,
            ErrorCode::ModCountMismatchTooMany,
        ] {
            assert!(
                codes.contains(&expected),
                "{backend}: missing {expected:?} in {codes:?}"
            );
        }
        let utterance = observed.file.utterances().next().expect("one utterance");
        let health = utterance.parse_health();
        use talkbank_model::model::ParseHealthTier as Tier;
        for clean in [Tier::Main, Tier::Mor, Tier::Gra, Tier::Pho, Tier::Mod] {
            assert!(health.is_tier_clean(clean), "{backend}: {clean:?} tainted");
        }
        assert!(health.is_tier_tainted(Tier::Phosyl), "{backend}");
        let alignments = utterance.alignments().expect("computed alignments");
        assert_eq!(
            alignments.phon.phosyl,
            Some(PhonAlignmentOutcome::Refused {}),
            "{backend}"
        );
        assert!(
            !alignments.is_error_free(),
            "{backend}: a refused tier is not error-free"
        );
    }
    Ok(())
}

/// Phon rule 4.1 (phon-chat-tiers issue 16): a source word D8 refuses is the
/// source tier's failure, reported once, by the source, and it stops every
/// companion built from that source, so none of their rules runs.
/// Guards: one D8 source refusal is the only finding for a source with two companions, and
///   neither companion's own rule (the illegal code `T`, the empty interval) is reported.
/// Kind: policy
/// Not a type: The admission chain's first step consumes the source's rule 4.1 verdict, so a
///   companion cannot reach its own rules past a refused source. Which raw words D8 refuses, on
///   each backend's actual parse, is observed here.
/// State: [phon-rc3-conformance-backend-agreement-state]
/// Concurrency: [phon-rc3-conformance-backend-agreement-isolation]
#[test]
fn a_refused_source_word_is_reported_once_and_stops_its_companions() -> Result<(), TestError> {
    let case = "source/d8-refusal-reported-once";
    for (backend, observed) in authored(case)?.each() {
        assert_eq!(
            observed.codes(),
            vec![ErrorCode::PhonSourceMalformed],
            "{backend}"
        );
        let utterance = observed.file.utterances().next().expect("one utterance");
        let alignments = utterance.alignments().expect("computed alignments");
        assert_eq!(
            alignments.phon.phosyl,
            Some(PhonAlignmentOutcome::SourceUnavailable {}),
            "{backend}"
        );
    }
    Ok(())
}

/// D8 as Phon answered issues 14 and 15: every part of a phonetic group
/// needs its own base glyph, and `|` or `‖` stands only between two phones
/// of one part, so a mark standing as a part or a word of its own is refused.
/// Guards: a mark-only group part, a group of marks and a bare mark word are each one refused
///   `%pho` word, and no companion finding follows from them.
/// Kind: policy
/// Not a type: SourcePart admission requires a phone and the scanner's step 9 state requires a
///   phone on each side of a joining mark. Whether each backend's actual parse hands those raw
///   parts to D8 is observed here.
/// State: [phon-rc3-conformance-backend-agreement-state]
/// Concurrency: [phon-rc3-conformance-backend-agreement-isolation]
#[test]
fn every_group_part_needs_a_base_glyph_and_marks_stand_between_phones() -> Result<(), TestError> {
    for case in [
        "d8/group-with-major-mark-part",
        "d8/group-with-minor-mark-part",
        "d8/group-of-marks-alone",
        "d8/bare-mark-word",
    ] {
        for (backend, observed) in authored(case)?.each() {
            let phon: Vec<_> = observed
                .codes()
                .into_iter()
                .filter(|code| PHON_TIER_FINDINGS.contains(code))
                .collect();
            assert_eq!(
                phon,
                vec![ErrorCode::PhonSourceMalformed],
                "{backend} {case}"
            );
            let refused = messages(observed, ErrorCode::PhonSourceMalformed);
            assert_eq!(refused.len(), 1, "{backend} {case}: {refused:?}");
            assert!(
                refused[0].contains("%pho word 1"),
                "{backend} {case}: {refused:?}"
            );
        }
    }
    Ok(())
}

/// Whether a diagnostic states a Phon rule or a source's D8 failure.
fn is_phon_finding(diagnostic: &talkbank_model::ParseError) -> bool {
    diagnostic.message.contains("Phon rule") || diagnostic.message.contains("(D8)")
}

/// File validation with alignment admits each utterance's Phon tiers once:
/// the alignment computation decides the cached outcomes and hands what the
/// same admission found to the validation that follows. A validation with
/// nothing handed to it admits the tiers itself. The two report exactly the
/// same Phon diagnostics in the same order for the authored cases.
/// Guards: carried file Phon findings equal independent direct utterance admission in order
///   and a finding on the second turn stays after the first turn's alignment finding.
/// Kind: contract
/// Not a type: PerBackend retains each completed native observation; source/companion admission
///   carries typed Phon refusal and computed findings. Two genuinely distinct admission routes must agree;
///   the second computation is the explicit comparison oracle. The authored multi-turn
///   case supplies the actual relative order between a later Phon finding and nearby
///   alignment findings.
/// State: [phon-rc3-conformance-backend-agreement-state]
/// Concurrency: [phon-rc3-conformance-backend-agreement-isolation]
#[test]
fn carried_phon_findings_equal_a_fresh_admission() -> Result<(), TestError> {
    let primary = talkbank_parser::TreeSitterParser::new()?;
    let mut cases_with_findings = 0;
    for (case, lines) in authored_cases() {
        let name = TranscriptName::for_path(Path::new(case));
        // `observe` validates with alignment: the carried route.
        let observed = ObservedFile::observe(&primary, &chat(&lines), name);
        let carried: Vec<_> = observed
            .validation_diagnostics()
            .iter()
            .filter(|diagnostic| is_phon_finding(diagnostic))
            .cloned()
            .collect();
        // Each utterance validated on its own: the admitting route.
        let fresh = ErrorCollector::new();
        for utterance in observed.file.utterances() {
            utterance.validate(&ValidationContext::default(), &fresh);
        }
        let fresh: Vec<_> = fresh
            .into_vec()
            .into_iter()
            .filter(is_phon_finding)
            .collect();
        assert_eq!(carried, fresh, "{case}");
        cases_with_findings += usize::from(!carried.is_empty());
    }
    assert!(
        cases_with_findings > 0,
        "the comparison must reach utterances that break a Phon rule"
    );

    let path = "rules/E740/model-phone-without-a-model-word.cha";
    let source = talkbank_parser_tests::repo_paths::spec_example(path);
    let mod_count = ErrorCode::ModCountMismatchTooFew;
    let reconstruction = ErrorCode::PhoalnModReconstructionMismatch;
    for (backend, observed) in observe_pair(&source, path)?.each() {
        let ordered: Vec<_> = observed
            .validation_diagnostics()
            .iter()
            .map(|diagnostic| diagnostic.code)
            .filter(|code| *code == mod_count || *code == reconstruction)
            .collect();
        assert_eq!(ordered, [mod_count, reconstruction, mod_count], "{backend}");
    }
    Ok(())
}

/// The count rules 1.4 and 2.5 are reported by validation itself, whether or
/// not the alignment cache was computed first, and never twice.
/// Guards: count rules fire exactly once with and without earlier alignment computations
/// Kind: contract
/// Not a type: PerBackend retains each completed native observation; source/companion admission
///   carries typed Phon refusal and computed findings. Cache-independent semantic reporting must survive
///   consuming metadata withdrawal rather than raw field patching.
/// State: [phon-rc3-conformance-backend-agreement-state]
/// Concurrency: [phon-rc3-conformance-backend-agreement-isolation]
#[test]
fn count_rules_are_reported_by_validation_alone_and_once() -> Result<(), TestError> {
    let primary = talkbank_parser::TreeSitterParser::new()?;
    for (fixture, code, rule) in [
        (
            include_str!("../../../../../spec/rules/E726/phosyl-missing-a-word.cha"),
            ErrorCode::PhosylPhoCountMismatch,
            Rule::SylCount,
        ),
        (
            include_str!("../../../../../spec/rules/E727/insertion-pair-as-an-extra-word.cha"),
            ErrorCode::PhoalnSlotCountMismatch,
            Rule::AlignmentCount,
        ),
    ] {
        let marker = rule.citation().to_string();
        let observed = ObservedFile::observe(&primary, fixture, TranscriptName::Anonymous);
        let with_cache = messages(&observed, code);
        assert_eq!(with_cache.len(), 1, "{fixture}: {with_cache:?}");
        assert!(with_cache[0].contains(&marker), "{fixture}: {with_cache:?}");

        // Validation without prior computations consumes the observation and
        // withdraws all model-owned metadata through its single invalidation edge.
        let file = observed.into_uncomputed();
        let utterance = file.utterances().next().expect("one utterance");
        let errors = ErrorCollector::new();
        utterance.validate(&ValidationContext::default(), &errors);
        let alone: Vec<_> = errors
            .into_vec()
            .into_iter()
            .filter(|diagnostic| diagnostic.code == code)
            .collect();
        assert_eq!(alone.len(), 1, "{fixture}: validation alone");
        assert!(alone[0].message.contains(&marker), "{fixture}");
    }
    Ok(())
}

/// The record interval (D6) is the bullet that ends the main line. An
/// internal bullet is not one, so rule 3.5 has nothing to measure against.
/// Guards: internal timing cannot supply record bounds while terminal timing does
/// Kind: policy
/// Not a type: PerBackend retains each completed native observation; source/companion admission
///   carries typed Phon refusal and computed findings. Actual source timing role determines D6 interval
///   semantics despite a generic media fallback accessor.
/// State: [phon-rc3-conformance-backend-agreement-state]
/// Concurrency: [phon-rc3-conformance-backend-agreement-isolation]
#[test]
fn an_internal_bullet_is_not_the_record_interval() -> Result<(), TestError> {
    let lines = format!(
        "*CHI:\ta {B}0_100{B} cat .\n%pho:\t\u{0259} k\u{00E6}t\n%phoint:\t\u{0259} {B}0_90{B} / k {B}200_300{B} \u{00E6} {B}300_400{B} t {B}400_500{B}\n"
    );
    let pair = observe_pair(&chat(&lines), "record/internal-bullet-only")?;
    for (backend, observed) in pair.each() {
        let codes = observed.codes();
        assert!(
            !codes.contains(&ErrorCode::PhointMediaBoundsViolation),
            "{backend}: rule 3.5 measured against an internal bullet: {codes:?}"
        );
        // The premise of the case: the main line has no terminal bullet and
        // the general media accessor does fall back to the internal one.
        let utterance = observed.file.utterances().next().expect("one utterance");
        assert!(utterance.main.content.bullet.is_none(), "{backend}");
        assert!(utterance.media_bullet().is_some(), "{backend}");
    }
    // With the same intervals and a terminal bullet 0-100, rule 3.5 fires.
    let terminal = format!(
        "*CHI:\ta cat . {B}0_100{B}\n%pho:\t\u{0259} k\u{00E6}t\n%phoint:\t\u{0259} {B}0_90{B} / k {B}200_300{B} \u{00E6} {B}300_400{B} t {B}400_500{B}\n"
    );
    let pair = observe_pair(&chat(&terminal), "record/terminal-bullet")?;
    for (backend, observed) in pair.each() {
        assert!(
            observed
                .codes()
                .contains(&ErrorCode::PhointMediaBoundsViolation),
            "{backend}: the terminal bullet is the record interval"
        );
    }
    Ok(())
}

/// The same source gives the same Phon tier values from both backends,
/// including the typed refusal a recovery variant carries.
/// Guards: both backends agree on tier JSON and typed refusal reason
/// Kind: contract
/// Not a type: PerBackend retains each completed native observation; source/companion admission
///   carries typed Phon refusal and computed findings. Wire JSON omits refusal payload, so actual in-memory
///   refusal meaning needs its independent comparison.
/// State: [phon-rc3-conformance-backend-agreement-state]
/// Concurrency: [phon-rc3-conformance-backend-agreement-isolation]
#[test]
fn both_backends_build_the_same_phon_tier_values() -> Result<(), TestError> {
    for (name, lines) in authored_cases() {
        let pair = observe_pair(&chat(&lines), name)?;
        let json = |observed: &ObservedFile| {
            observed
                .file
                .utterances()
                .flat_map(|utterance| utterance.dependent_tiers.iter())
                .map(|entry| serde_json::to_value(&entry.tier).expect("serializable tier"))
                .collect::<Vec<_>>()
        };
        assert_eq!(json(&pair.tree_sitter), json(&pair.re2c), "{name}");
        // The refusal is not on the wire; compare the variants that hold one
        // by their typed reason as well.
        let refusals = |observed: &ObservedFile| {
            observed
                .file
                .utterances()
                .flat_map(|utterance| utterance.dependent_tiers.iter())
                .filter_map(|entry| {
                    if let DependentTier::UnparsedModsyl(refused) = &entry.tier {
                        Some(format!("{:?}", refused.refusal()))
                    } else if let DependentTier::UnparsedPhosyl(refused) = &entry.tier {
                        Some(format!("{:?}", refused.refusal()))
                    } else if let DependentTier::UnparsedPhoaln(refused) = &entry.tier {
                        Some(format!("{:?}", refused.refusal()))
                    } else if let DependentTier::UnparsedPhoint(refused) = &entry.tier {
                        Some(format!("{:?}", refused.refusal()))
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(refusals(&pair.tree_sitter), refusals(&pair.re2c), "{name}");
    }
    Ok(())
}
