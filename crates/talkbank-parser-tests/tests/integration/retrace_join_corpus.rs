//! Explicit repair-policy contracts over authored E370 turn-split specimens.

use talkbank_model::ReadChatFile as _;
use talkbank_model::model::{Line, SemanticEq, TranscriptName};
use talkbank_model::{ErrorCode, ErrorCollector};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::chat_corpus::ChatCorpus;
use talkbank_parser_tests::from_source::SingleSpeaker;
use talkbank_parser_tests::repo_paths::workspace_root;
use talkbank_parser_tests::test_error::strict_parse;
use talkbank_transform::join_retrace::{RetraceJoinScope, join_dangling_retraces};

/// Guards: authored split retraces preserve the three repair scopes, outputs and idempotence.
/// Kind: policy
/// Not a type: The edit phase prevents premature admission, while the thirteen supplied retrace specimens still require the selected scope's constructor decisions and exact post-repair counts.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn spec_split_retraces_preserve_the_repair_policy_ladder() {
    let parser = TreeSitterParser::new().expect("parser");
    /// Whether a specimen is valid as authored or holds a dangling retrace.
    #[derive(Clone, Copy)]
    enum Specimen {
        Valid,
        Dangling,
    }
    use Specimen::{Dangling, Valid};
    let load = |example: &str| {
        let source =
            talkbank_parser_tests::repo_paths::spec_example(&format!("rules/E370/{example}"));
        strict_parse(parser.parse_chat_file(&source)).expect("spec parses without recovery")
    };
    const REPETITION: &str = "unsplit-repetition-control.cha";
    const CORRECTION: &str = "unsplit-correction-control.cha";
    const CHAIN: &str = "unsplit-repetition-chain-control.cha";
    const WITH_PAUSE: &str = "unsplit-repetition-containing-a-pause.cha";
    // Joins under each scope, narrowest first, and the unsplit control a
    // join must reproduce.
    for (example, specimen, joins, control) in [
        (REPETITION, Valid, [0, 0, 0], None),
        (
            "split-repetition-with-an-exact-successor-prefix.cha",
            Dangling,
            [1, 1, 1],
            Some(REPETITION),
        ),
        (
            "split-repetition-with-a-different-successor-word.cha",
            Dangling,
            [0, 0, 1],
            None,
        ),
        (
            "split-repetition-with-an-incomplete-successor-prefix.cha",
            Dangling,
            [0, 0, 1],
            None,
        ),
        (
            "replacement-target-does-not-prove-a-plain-word-repetition.cha",
            Dangling,
            [0, 0, 1],
            None,
        ),
        (CORRECTION, Valid, [0, 0, 0], None),
        (
            "split-correction-need-not-repeat-the-abandoned-words.cha",
            Dangling,
            [0, 1, 1],
            Some(CORRECTION),
        ),
        (
            "an-intervening-header-prevents-automatic-joining.cha",
            Dangling,
            [0, 0, 0],
            None,
        ),
        (CHAIN, Valid, [0, 0, 0], None),
        (
            "both-boundaries-in-a-repetition-chain-are-split.cha",
            Dangling,
            [2, 2, 2],
            Some(CHAIN),
        ),
        (WITH_PAUSE, Valid, [0, 0, 0], None),
        (
            "split-repetition-with-non-lexical-material-needs-broad-repai.cha",
            Dangling,
            [0, 0, 1],
            Some(WITH_PAUSE),
        ),
        (
            "adjacent-ordinary-turns-are-not-dangling-retraces.cha",
            Valid,
            [0, 0, 0],
            None,
        ),
    ] {
        let original = load(example);
        for (scope, expected_joins) in [
            RetraceJoinScope::RepetitionOnly,
            RetraceJoinScope::RepetitionAndCorrections,
            RetraceJoinScope::AllSameSpeakerSuccessor,
        ]
        .into_iter()
        .zip(joins)
        {
            let mut repaired = original.edit_copy();
            let stats = join_dangling_retraces(&mut repaired, scope);
            assert_eq!(
                stats.joined_utterances, expected_joins,
                "example {example}, {scope:?}"
            );
            assert_eq!(stats.is_empty(), expected_joins == 0);
            assert_eq!(stats.needs_remorphotag, 0);
            assert_eq!(stats.dependent_tiers_dropped, 0);
            if expected_joins > 0 {
                assert_eq!(
                    repaired.utterances().count() + expected_joins,
                    original.utterances().count()
                );
                if let Some(control) = control {
                    assert!(
                        repaired.semantic_eq(&load(control)),
                        "joined model must match authored unsplit control"
                    );
                }
            } else {
                assert!(
                    repaired.semantic_eq(&original),
                    "refusal must preserve all content and headers"
                );
            }
            let errors = ErrorCollector::new();
            repaired.report(
                talkbank_model::validation::ReportCoverage::complete(),
                &errors,
                TranscriptName::Anonymous,
            );
            let remains_dangling = errors
                .into_vec()
                .iter()
                .any(|error| error.code == ErrorCode::StructuralOrderError);
            assert_eq!(
                remains_dangling,
                expected_joins == 0 && matches!(specimen, Dangling)
            );
            assert!(
                join_dangling_retraces(&mut repaired, scope).is_empty(),
                "repair is idempotent"
            );
        }
    }
}

/// Guards: retrace joins preserve protected successor attributes, timing unions and explicit tier loss.
/// Kind: policy
/// Not a type: Typed edits can transplant protected language, linker, speaker, timing and tier values, whose concrete admission and loss-reporting policies remain observable.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn reference_successor_attributes_and_tiers_follow_split_retrace_policy() {
    let parser = TreeSitterParser::new().expect("parser");
    let source = std::fs::read_to_string(
        workspace_root()
            .join("spec/rules/E370/split-repetition-with-an-exact-successor-prefix.cha"),
    )
    .expect("canonical split retrace");
    let split = strict_parse(parser.parse_chat_file(&source)).expect("spec syntax");
    let corpus = ChatCorpus::reference().expect("reference corpus");
    let mut language = None;
    let mut linkers = None;
    let mut tiers = None;
    let mut other_speaker = None;
    let mut timing = Vec::new();
    let split_speaker = &split
        .utterances()
        .next()
        .expect("split previous")
        .main
        .speaker;
    for fixture in corpus.fixtures() {
        let file =
            strict_parse(parser.parse_chat_file(fixture.source())).expect("reference syntax");
        for utterance in file.utterances() {
            if other_speaker.is_none() && &utterance.main.speaker != split_speaker {
                other_speaker = Some(utterance.main.speaker.clone());
            }
            if timing.len() < 2
                && let Some(bullet) = utterance
                    .main
                    .content
                    .bullet
                    .as_ref()
                    .and_then(talkbank_model::BulletState::as_parsed)
            {
                timing.push(bullet.clone());
            }
            if language.is_none() {
                language = utterance.main.content.language_code.clone();
            }
            if linkers.is_none() && !utterance.main.content.linkers.is_empty() {
                linkers = Some(utterance.main.content.linkers.clone());
            }
            if tiers.is_none() && !utterance.dependent_tiers.is_empty() {
                tiers = Some(utterance.dependent_tiers.clone());
            }
        }
        if language.is_some()
            && linkers.is_some()
            && tiers.is_some()
            && other_speaker.is_some()
            && timing.len() == 2
        {
            break;
        }
    }
    let language = language.expect("reference utterance-scoped language witness");
    let linkers = linkers.expect("reference leading-linker witness");
    let tiers = tiers.expect("reference dependent-tier witness");
    let other_speaker = other_speaker.expect("reference different-speaker witness");
    let [first_bullet, second_bullet]: [_; 2] =
        timing.try_into().expect("two reference timing witnesses");

    enum ProtectedAttribute {
        Language,
        Linkers,
        Speaker,
    }
    for attribute in [
        ProtectedAttribute::Language,
        ProtectedAttribute::Linkers,
        ProtectedAttribute::Speaker,
    ] {
        let mut candidate = split.edit_copy();
        let successor = (candidate.lines_mut())
            .into_iter()
            .filter_map(|line| match line {
                Line::Utterance(utterance) => Some(utterance),
                Line::Header(_) | Line::Unreadable(_) | Line::Record(_) => None,
            })
            .nth(1)
            .expect("split successor");
        match attribute {
            ProtectedAttribute::Language => {
                successor.edit_tiers().main.content.language_code = Some(language.clone())
            }
            ProtectedAttribute::Linkers => {
                successor.edit_tiers().main.content.linkers = linkers.clone()
            }
            ProtectedAttribute::Speaker => {
                successor.edit_tiers().main.speaker = other_speaker.clone()
            }
        }
        let before = candidate.unvalidated_text().into_unvalidated_string();
        for scope in [
            RetraceJoinScope::RepetitionOnly,
            RetraceJoinScope::RepetitionAndCorrections,
            RetraceJoinScope::AllSameSpeakerSuccessor,
        ] {
            let stats = join_dangling_retraces(&mut candidate, scope);
            assert!(stats.is_empty());
            assert_eq!(stats.dependent_tiers_dropped, 0);
            assert_eq!(stats.needs_remorphotag, 0);
            assert_eq!(
                candidate.unvalidated_text().into_unvalidated_string(),
                before,
                "refusal preserves successor attributes"
            );
        }
    }

    // Optional timing is an editing-boundary contract, independent of whether
    // these transplanted reference times form a validated media timeline.
    for (previous, successor) in [
        (None, None),
        (Some(&first_bullet), None),
        (None, Some(&second_bullet)),
        (Some(&first_bullet), Some(&second_bullet)),
    ] {
        let mut candidate = split.edit_copy();
        for (utterance, bullet) in (candidate.lines_mut())
            .into_iter()
            .filter_map(|line| match line {
                Line::Utterance(utterance) => Some(utterance),
                Line::Header(_) | Line::Unreadable(_) | Line::Record(_) => None,
            })
            .zip([previous, successor])
        {
            utterance.edit_tiers().main.content.bullet = bullet.cloned().map(Into::into);
        }
        let stats = join_dangling_retraces(&mut candidate, RetraceJoinScope::RepetitionOnly);
        assert_eq!(stats.joined_utterances, 1);
        let actual = candidate.utterances().next().expect("joined turn");
        let expected = match (previous, successor) {
            (Some(left), Some(right)) => Some((left.timing.start_ms, right.timing.end_ms)),
            (Some(bullet), None) | (None, Some(bullet)) => {
                Some((bullet.timing.start_ms, bullet.timing.end_ms))
            }
            (None, None) => None,
        };
        assert_eq!(
            actual
                .main
                .content
                .bullet
                .as_ref()
                .and_then(talkbank_model::BulletState::as_parsed)
                .map(|bullet| (bullet.timing.start_ms, bullet.timing.end_ms)),
            expected
        );
        assert_eq!(stats.needs_remorphotag, 0);
        assert!(
            join_dangling_retraces(&mut candidate, RetraceJoinScope::RepetitionOnly).is_empty()
        );
    }

    // Typed editing inputs deliberately carry stale alignment. This repair's
    // contract discards both owners' tiers and requests remorphotagging; it
    // must not claim the transplanted tiers align with the split specimen.
    for owners in [vec![0], vec![1], vec![0, 1]] {
        let mut candidate = split.edit_copy();
        for (index, utterance) in (candidate.lines_mut())
            .into_iter()
            .filter_map(|line| match line {
                Line::Utterance(utterance) => Some(utterance),
                Line::Header(_) | Line::Unreadable(_) | Line::Record(_) => None,
            })
            .enumerate()
        {
            if owners.contains(&index) {
                utterance.edit_tiers().dependent_tiers = tiers.clone();
            }
        }
        let stats = join_dangling_retraces(&mut candidate, RetraceJoinScope::RepetitionOnly);
        assert_eq!(stats.joined_utterances, 1);
        assert_eq!(stats.needs_remorphotag, 1);
        assert_eq!(stats.dependent_tiers_dropped, owners.len() * tiers.len());
        assert!(
            candidate
                .utterances()
                .all(|utterance| utterance.dependent_tiers.is_empty())
        );
        let mut control = split.edit_copy();
        join_dangling_retraces(&mut control, RetraceJoinScope::RepetitionOnly);
        assert!(
            candidate.semantic_eq(&control),
            "tier invalidation preserves the joined main tier"
        );
        assert!(
            join_dangling_retraces(&mut candidate, RetraceJoinScope::RepetitionOnly).is_empty()
        );
    }
}

/// Guards: rejected bullet inputs refuse retrace joining without losing source content.
/// Kind: policy
/// Not a type: The raw bullet state deliberately retains rejected numeric evidence, so join admission must refuse those actual states without altering the source payload.
/// State: [embedded-authored-chat]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn rejected_bullets_refuse_retrace_join_without_source_loss() {
    let parser = TreeSitterParser::new().expect("grammar");
    let split = include_str!(
        "../../../../spec/rules/E370/split-repetition-with-an-exact-successor-prefix.cha"
    );
    let original = strict_parse(parser.parse_chat_file(split)).expect("authored joinable retrace");
    let rejected =
        include_str!("../../../../spec/rules/E360/timestamps-too-large-to-be-timestamps.cha");
    let errors = ErrorCollector::new();
    let rejected = parser.parse_chat_file_streaming(rejected, &errors);
    let bullet = rejected
        .utterances()
        .next()
        .expect("rejected utterance")
        .main
        .content
        .bullet
        .clone()
        .expect("occupied slot");
    for position in [0, 1] {
        let mut candidate = original.edit_copy();
        let target = candidate
            .lines_mut()
            .as_mut_slice()
            .iter_mut()
            .filter_map(|line| match line {
                Line::Record(record) => panic!("a test fixture holds a file record: {record:?}"),
                Line::Unreadable(line) => {
                    panic!(
                        "a test fixture holds an unreadable line: {:?}",
                        line.bytes()
                    )
                }
                Line::Utterance(utterance) => Some(utterance),
                Line::Header(_) => None,
            })
            .nth(position)
            .expect("join endpoint");
        target.edit_tiers().main.content.bullet = Some(bullet.clone());
        let before = candidate.unvalidated_text().into_unvalidated_string();
        let stats =
            join_dangling_retraces(&mut candidate, RetraceJoinScope::AllSameSpeakerSuccessor);
        assert_eq!(stats.joined_utterances, 0);
        assert_eq!(
            candidate.unvalidated_text().into_unvalidated_string(),
            before
        );
    }
}

/// Guards: a join keeps the previous tier's postcodes, before the
///   successor's, and is refused when the successor has no terminator for
///   them; the ending type made the earlier whole-ending replacement drop
///   them silently.
/// Kind: policy
/// Not a type: which postcodes survive a join, and in what order, is the
///   repair's choice; the ending type already makes the refused outcome
///   (postcodes with no terminator) unrepresentable, so only the choice and
///   the refusal are tested.
/// State: [embedded-authored-chat]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn joins_keep_the_previous_postcodes_or_refuse() {
    let parser = TreeSitterParser::new().expect("grammar");
    let terminated =
        SingleSpeaker::english("*CHI:\t<the dog> [/] . [+ bch]\n*CHI:\tthe dog runs . [+ trn]")
            .source();
    let mut file = strict_parse(parser.parse_chat_file(&terminated))
        .expect("authored join")
        .edit_copy();
    let stats = join_dangling_retraces(&mut file, RetraceJoinScope::AllSameSpeakerSuccessor);
    assert_eq!(stats.joined_utterances, 1);
    let joined = file.unvalidated_text().into_unvalidated_string();
    assert!(
        joined.contains("*CHI:\t<the dog> [/] the dog runs . [+ bch] [+ trn]\n"),
        "{joined}"
    );

    let unterminated = SingleSpeaker {
        options: Some("CA"),
        ..SingleSpeaker::english("*CHI:\t<the dog> [/] . [+ bch]\n*CHI:\tthe dog runs")
    }
    .source();
    let mut file = strict_parse(parser.parse_chat_file(&unterminated))
        .expect("authored CA join")
        .edit_copy();
    let before = file.unvalidated_text().into_unvalidated_string();
    let stats = join_dangling_retraces(&mut file, RetraceJoinScope::AllSameSpeakerSuccessor);
    assert_eq!(stats.joined_utterances, 0);
    assert_eq!(file.unvalidated_text().into_unvalidated_string(), before);
}
