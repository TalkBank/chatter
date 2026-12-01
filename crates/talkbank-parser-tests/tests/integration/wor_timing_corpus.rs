//! Timing presence follows edits to an authored transcript.
#![allow(clippy::expect_used, clippy::panic)]

use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::chat_corpus::ChatCorpus;

/// Presence is a borrowed structural observation, not whole-file admission.
/// The main and word intervals share one canonical source and remain distinct through edits.
/// Guards: A later main-tier bullet outranks an earlier word bullet. Removing the main bullets exposes the first word interval, and removing that tier leaves no timing.
/// Kind: transcript
/// Not a type: Consumed edits prevent reuse of stale timing witnesses. The authored order of the two tiers and actual interval endpoints determine priority and fallback.
/// State: Immutable reference bytes and their admitted parse are shared. Both edits consume successive states of one owned clone.
/// Concurrency: [reference-corpus-oncelock]
#[test]
fn transcript_timing_presence_follows_each_admitted_edit() {
    use talkbank_model::model::{DependentTier, Line, TranscriptTimingEvidence};
    let parser = TreeSitterParser::new().expect("parser");
    let corpus = ChatCorpus::reference().expect("reference corpus");
    let path = talkbank_parser_tests::repo_paths::workspace_root()
        .join("corpus/reference/audio/main-timing-precedes-word-evidence.cha");
    let fixture = corpus
        .fixture(&path)
        .expect("authored word-timing transcript");
    let file = fixture
        .parsed_tree_sitter(&parser)
        .expect("canonical source parses");
    let TranscriptTimingEvidence::Recorded(recorded) = file.timing_evidence() else {
        panic!("canonical main-tier timing must be observed");
    };
    assert_eq!(recorded.bullet().timing.end_ms, 900);
    let mut file = talkbank_model::ErrorFreeChatFile::clone(file).into_editable();
    for line in file.lines_mut().as_mut_slice() {
        if let Line::Utterance(utterance) = line {
            utterance.edit_tiers().main.content.bullet = None;
        }
    }
    let file = file.admit().expect("completed main-bullet removal");
    let TranscriptTimingEvidence::Recorded(recorded) = file.timing_evidence() else {
        panic!("actual word-only timing is still evidence");
    };
    assert_eq!(recorded.bullet().timing.end_ms, 250);
    let mut file = file.into_editable();
    for line in file.lines_mut().as_mut_slice() {
        if let Line::Utterance(utterance) = line {
            utterance
                .edit_tiers()
                .dependent_tiers
                .retain(|entry| !matches!(&entry.tier, DependentTier::Wor(_)));
        }
    }
    let file = file.admit().expect("completed word-tier removal");
    assert!(matches!(
        file.timing_evidence(),
        TranscriptTimingEvidence::Absent
    ));
}
