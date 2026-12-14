//! Private representation and constructed-boundary controls.
use super::*;
use talkbank_model::model::ContentStructure;
use talkbank_model::{ParseValidateOptions, WriteChat};

const WOR: &str = include_str!("../../../../corpus/reference/tiers/wor.cha");
const RETRACE_RUNS: &str =
    include_str!("../../../../corpus/reference/languages/ita-conversation.cha");

fn fixture(source: &str) -> talkbank_model::ParsedChatFile {
    crate::parse_and_validate(source, ParseValidateOptions::default().with_validation())
        .expect("admitted reference CHAT")
}

/// The first utterance of an owned edit before its completed admission.
fn first_utterance(chat: &mut talkbank_model::ChatFileEdit) -> &mut Utterance {
    chat.document_mut()
        .lines_mut()
        .as_mut_slice()
        .iter_mut()
        .find_map(|line| match line {
            talkbank_model::Line::Record(record) => {
                panic!("a test fixture holds a file record: {record:?}")
            }
            talkbank_model::Line::Unreadable(line) => {
                panic!(
                    "a test fixture holds an unreadable line: {:?}",
                    line.bytes()
                )
            }
            talkbank_model::Line::Utterance(utterance) => Some(utterance.as_mut()),
            talkbank_model::Line::Header(_) => None,
        })
        .expect("timed source")
}

fn split(outcome: SplitOutcome<'_>) -> SplitChildren<'_> {
    match outcome {
        SplitOutcome::Split(split) => split,
        SplitOutcome::Unchanged => panic!("expected a split"),
    }
}

// Test state talkbank-transform-utterance-split-state: embedded canonical CHAT supplies the
// admitted utterance, with owned edits only in the timing-refusal control.

// Test concurrency talkbank-transform-utterance-split-isolation: none, each test owns its parser
// and models.

/// A run of retraces binds forward as a unit: with the boundary placed
/// just before the run, every retrace in it, and the fragment between the
/// last one and its material, travels with the material's child.
/// Guards: adjacent retraces travel forward with their material when a source-bound split executes.
/// Kind: boundary
/// Not a type: the plan carries source identity and assignments, while the exact authored retrace sequence determines the child content.
/// State: [talkbank-transform-utterance-split-state]
/// Concurrency: [talkbank-transform-utterance-split-isolation]
#[test]
fn a_run_of_retraces_travels_with_the_material_after_it() {
    let chat = fixture(RETRACE_RUNS);
    let source = chat
        .error_free_utterances()
        .nth(2)
        .expect("utterance with a run of retraces");
    let content = &source.main.content.content;
    let run_start = content
        .windows(2)
        .position(|pair| {
            pair.iter()
                .all(|item| matches!(item.structure(), ContentStructure::Retrace(_)))
        })
        .expect("two adjacent retraces");
    let assignments: Vec<usize> = build_word_to_content_map(content)
        .into_iter()
        .map(|content_index| usize::from(content_index >= run_start))
        .collect();
    let outcome = split(
        UtteranceSplitPlan::for_morphology(source, &assignments, EarlierChildEndings::Period)
            .expect("boundary before the run")
            .execute(),
    );
    let text = outcome
        .children()
        .iter()
        .map(WriteChat::to_chat_string)
        .collect::<Vec<_>>()
        .join("\n");
    insta::assert_snapshot!("retrace_run_travels_forward", text);
}

/// Guards: word-speaker admission refuses missing and empty word timing.
/// Kind: boundary
/// Not a type: after consuming validity, the edited dependent-tier values must pass word-timing admission before any speaker plan exists.
/// State: [talkbank-transform-utterance-split-state]
/// Concurrency: [talkbank-transform-utterance-split-isolation]
#[test]
fn word_timing_ineligibility_is_reported_without_acoustic_evidence() {
    let chat = fixture(WOR);
    let mut chat = chat.into_editable();
    first_utterance(&mut chat)
        .edit_tiers()
        .dependent_tiers
        .clear();
    let chat = chat.admit().expect("recovery-free edited fixture");
    assert!(matches!(
        WordSpeakerSource::admit(chat.error_free_utterances().next().expect("edited")),
        Err(WordSpeakerSplitRefusal::MissingWordTiming)
    ));
    // A boundary-construction control, not an additional CHAT corpus case.
    let mut chat = chat.into_editable();
    first_utterance(&mut chat).edit_tiers().main.content.content = Vec::new().into();
    let chat = chat.admit().expect("recovery-free empty-content control");
    assert!(matches!(
        WordSpeakerSource::admit(chat.error_free_utterances().next().expect("edited")),
        Err(WordSpeakerSplitRefusal::EmptyWordTiming)
    ));
}

/// An earlier child ends with the terminator stated for its boundary, on
/// its main tier and on the `%wor` tier partitioned for it; the last child
/// keeps the source's own ending.
/// Guards: stated terminators update the earlier main and wor children and preserve the final question.
/// Kind: boundary
/// Not a type: the supplied terminator values express a policy choice whose emitted child content must be observed.
/// State: [talkbank-transform-utterance-split-state]
/// Concurrency: [talkbank-transform-utterance-split-isolation]
#[test]
fn stated_boundary_terminators_end_the_earlier_children() {
    let chat = fixture(WOR);
    let source = chat.error_free_utterances().nth(1).expect("how are you ?");
    let children = split(
        UtteranceSplitPlan::for_word_timing(
            source,
            &[0, 1, 1],
            EarlierChildEndings::Stated(&[BoundaryTerminator::Exclamation]),
        )
        .expect("one stated terminator for one boundary")
        .execute(),
    );
    let [first, last] = children.children() else {
        panic!("two children");
    };
    assert!(matches!(
        first.main.content.ending.terminator(),
        Some(Terminator::Exclamation { .. })
    ));
    assert!(matches!(
        first.wor_tier().and_then(|wor| wor.terminator.as_ref()),
        Some(Terminator::Exclamation { .. })
    ));
    assert!(matches!(
        last.main.content.ending.terminator(),
        Some(Terminator::Question { .. })
    ));
    assert!(
        first.to_chat_string().contains("how !"),
        "{}",
        first.to_chat_string()
    );
}

/// A stated terminator list must number the boundaries exactly: too few for
/// a split, and any at all for a source left whole, are refused by count.
/// Guards: split-plan admission rejects terminator counts that disagree with the actual boundaries.
/// Kind: boundary
/// Not a type: the supplied label and terminator slices require count admission before the private plan can be constructed.
/// State: [talkbank-transform-utterance-split-state]
/// Concurrency: [talkbank-transform-utterance-split-isolation]
#[test]
fn a_stated_terminator_list_must_number_the_boundaries() {
    let chat = fixture(WOR);
    let source = chat.error_free_utterances().nth(1).expect("how are you ?");
    assert!(matches!(
        UtteranceSplitPlan::for_word_timing(source, &[0, 1, 1], EarlierChildEndings::Stated(&[])),
        Err(SplitRefusal::BoundaryTerminatorCount {
            expected: 1,
            actual: 0
        })
    ));
    assert!(matches!(
        UtteranceSplitPlan::for_word_timing(
            source,
            &[0, 0, 0],
            EarlierChildEndings::Stated(&[BoundaryTerminator::Period]),
        ),
        Err(SplitRefusal::BoundaryTerminatorCount {
            expected: 0,
            actual: 1
        })
    ));
    assert!(matches!(
        UtteranceSplitPlan::for_word_timing(source, &[0, 0, 0], EarlierChildEndings::Stated(&[]))
            .expect("no boundary, no terminator")
            .execute(),
        SplitOutcome::Unchanged
    ));
}
