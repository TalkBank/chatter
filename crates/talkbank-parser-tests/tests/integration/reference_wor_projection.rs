//! Source-backed generation and timing corroboration for the authored reference corpus.
#![allow(clippy::expect_used, clippy::panic)]

use talkbank_model::alignment::{
    WorSlotTiming, WorTimingBinding, WorTimingCorrespondence, WorTimingSequence,
    assess_wor_timing_sequence, bind_wor_timing, corroborate_wor_timing,
};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::chat_corpus::ChatCorpus;

/// Guards: Generated WOR tiers keep terminators, structural roots, separators and inline timing.
///   A timed utterance need not supply word intervals.
/// Kind: transcript
/// Not a type: Selection and timing corroboration consume the same projection.
///   The authored groups, lexical spellings and bullets still determine which
///   slots the projection produces and which generated words retain a time.
///   An equal copy of the source must compare as a different producing object.
/// State: Committed reference files are immutable. The same exact parsed fixtures
///   serve the CHAT and JSON journeys. Each generated model is invocation-local.
/// Concurrency: [reference-corpus-oncelock]
#[test]
fn generated_wor_retains_its_projection_and_inline_timing() {
    use talkbank_model::model::dependent_tier::wor::WorItem;

    let parser = TreeSitterParser::new().expect("parser");
    let corpus = ChatCorpus::reference().expect("reference corpus");
    let mut word_slots = 0;
    let mut empty_projections = 0;
    let mut timed_turns_without_word_timing = 0;
    let mut separators = 0;
    let mut shared_roots = 0;
    let mut identity_example = None;
    for fixture in corpus.fixtures() {
        let file = fixture
            .parsed_tree_sitter(&parser)
            .expect("reference parses");
        for utterance in file.utterances() {
            let projection = utterance.main.wor_projection();
            let count = projection.slot_count();
            let roots: Vec<_> = projection.source_content().collect();
            for pair in roots.windows(2) {
                assert!(pair[0].index() <= pair[1].index());
                shared_roots += usize::from(pair[0] == pair[1]);
            }
            if let Some(root) = roots.first() {
                identity_example.get_or_insert(*root);
            }
            let generated = projection.generate_tier();
            assert_eq!(
                generated.terminator,
                utterance.main.content.ending.terminator().cloned()
            );
            assert!(
                generated.location.span().is_none(),
                "generation does not invent a source location"
            );
            for item in &generated.items {
                if let WorItem::Separator { .. } = item {
                    separators += 1;
                }
            }
            let Ok(matched) = projection.bind_present_timing(&generated) else {
                panic!("generation drifted from its owning projection");
            };
            let WorTimingCorrespondence::Corroborated(corroborated) =
                corroborate_wor_timing(matched)
            else {
                panic!("generated display words must corroborate their main-tier owner");
            };
            assert_eq!(corroborated.slots().len(), roots.len());
            let mut all_unaligned = true;
            for (slot, root) in corroborated.slots().iter().zip(&roots) {
                assert_eq!(slot.source_content(), *root);
                assert_eq!(slot.wor_word().cleaned_text(), slot.main_text());
                assert_eq!(
                    slot.wor_word().inline_bullet,
                    slot.main_word().inline_bullet
                );
                match slot.timing() {
                    WorSlotTiming::Unaligned => assert!(slot.main_word().inline_bullet.is_none()),
                    WorSlotTiming::Timed(_) => {
                        assert!(slot.main_word().inline_bullet.is_some());
                        all_unaligned = false;
                    }
                }
            }
            word_slots += count.get();
            empty_projections += usize::from(count.get() == 0);
            if utterance.main.content.bullet.is_some() && count.get() > 0 && all_unaligned {
                timed_turns_without_word_timing += 1;
            }
        }
    }
    assert!(word_slots > 0 && empty_projections > 0);
    assert!(
        shared_roots > 0,
        "nested words must share real root content"
    );
    let root = identity_example.expect("at least one real source slot");
    let copied = root.source().clone();
    let projection = copied.wor_projection();
    let copied_root = projection
        .source_content()
        .next()
        .expect("the copy has the same source content");
    assert_ne!(
        copied_root, root,
        "equal CHAT has distinct producing owners"
    );
    assert!(
        timed_turns_without_word_timing > 0,
        "utterance timing is not word timing"
    );
    assert!(
        separators > 0,
        "reference tag separators remain in generated display tiers"
    );
}

/// The authored timing controls use already admitted reference models.
pub(super) fn check_recorded(
    path: &std::path::Path,
    models: [&talkbank_model::validation::ValidChatFile; 2],
) {
    let check: fn(&talkbank_model::model::ChatFile) = if path.ends_with("tiers/wor-drift.cha") {
        check_drift
    } else if path.ends_with("tiers/wor-timing-geometry.cha") {
        check_geometry
    } else if path.ends_with("tiers/wor-timing-partial.cha") {
        check_partial
    } else if path.ends_with("tiers/wor.cha") {
        check_precode_serialization
    } else {
        return;
    };
    for model in models {
        check(model.document());
    }
}

/// Compare generation and serialization on the bilingual timing control.
fn check_precode_serialization(file: &talkbank_model::model::ChatFile) {
    use talkbank_model::model::WriteChat;

    let utterance = file.utterances().last().expect("authored bilingual turn");
    let recorded = utterance.wor_tier().expect("authored timed word tier");
    assert_eq!(
        recorded.to_chat_string(),
        "%wor:\t[- zho] 球 \u{15}2000_2400\u{15} ."
    );
    assert_eq!(
        utterance.main.generate_wor_tier().to_chat_string(),
        "%wor:\t球 ."
    );
}

fn check_drift(file: &talkbank_model::model::ChatFile) {
    let mut utterances = file.utterances();
    for (main_words, recorded_words) in [(3, 2), (1, 2)] {
        let utterance = utterances.next().expect("authored count-drift utterance");
        let WorTimingBinding::Drifted(drift) =
            bind_wor_timing(&utterance.main, utterance.wor_tier())
        else {
            panic!("stale word counts must refuse timing binding");
        };
        assert_eq!(drift.main_count().get(), main_words);
        assert!(
            matches!(drift.misfit(), talkbank_model::alignment::WorTimingMisfit::WordCount(n) if n.get() == recorded_words)
        );
    }

    let edited = utterances.next().expect("authored lexical edit");
    let WorTimingBinding::CountMatched(pairs) = bind_wor_timing(&edited.main, edited.wor_tier())
    else {
        panic!("the same-count lexical edit must reach corroboration");
    };
    let WorTimingCorrespondence::Uncorroborated(refused) = corroborate_wor_timing(pairs) else {
        panic!("a stale word may not supply a timing capability");
    };
    let mismatches: Vec<_> = refused
        .mismatches()
        .iter()
        .map(|word| (word.slot().get(), word.main_text(), word.wor_text()))
        .collect();
    assert_eq!(mismatches, [(1, "changed", "world")]);
}

fn assess_recorded(file: &talkbank_model::model::ChatFile) -> WorTimingSequence<'_> {
    let utterance = file.utterances().next().expect("authored timed utterance");
    let WorTimingBinding::CountMatched(pairs) =
        bind_wor_timing(&utterance.main, utterance.wor_tier())
    else {
        panic!("every recorded timing word has one projected word");
    };
    let WorTimingCorrespondence::Corroborated(corroborated) = corroborate_wor_timing(pairs) else {
        panic!("all recorded timing words match");
    };
    assess_wor_timing_sequence(corroborated)
}

fn check_geometry(file: &talkbank_model::model::ChatFile) {
    use talkbank_model::alignment::WorAdjacentTimingRelation;

    let WorTimingSequence::Complete(complete) = assess_recorded(file) else {
        panic!("all authored intervals have positive duration");
    };
    let hull = complete.hull();
    assert_eq!(
        (hull.start().get(), hull.end().get(), hull.duration().get()),
        (50, 1000, 950)
    );

    let intervals: Vec<_> = complete
        .slots()
        .iter()
        .map(|slot| {
            (
                slot.main_text(),
                slot.timing().start().get(),
                slot.timing().end().get(),
                slot.duration().get(),
            )
        })
        .collect();
    assert_eq!(
        intervals,
        [
            ("hello", 100, 300, 200),
            ("world", 300, 600, 300),
            ("again", 650, 850, 200),
            ("today", 800, 1000, 200),
            ("now", 50, 900, 850),
        ]
    );

    let [
        WorAdjacentTimingRelation::Touching {
            previous_slot: p0,
            current_slot: c0,
        },
        WorAdjacentTimingRelation::Gap {
            previous_slot: p1,
            current_slot: c1,
            duration: gap,
        },
        WorAdjacentTimingRelation::Overlap {
            previous_slot: p2,
            current_slot: c2,
            duration: overlap,
        },
        WorAdjacentTimingRelation::BackwardStart {
            previous_slot: p3,
            current_slot: c3,
            regression,
        },
    ] = complete.adjacencies()
    else {
        panic!("expected touching, gap, overlap and backward-start evidence in order");
    };
    assert_eq!(
        [
            (p0.get(), c0.get()),
            (p1.get(), c1.get()),
            (p2.get(), c2.get()),
            (p3.get(), c3.get())
        ],
        [(0, 1), (1, 2), (2, 3), (3, 4)],
    );
    assert_eq!((gap.get(), overlap.get(), regression.get()), (50, 50, 750));
}

fn check_partial(file: &talkbank_model::model::ChatFile) {
    use talkbank_model::alignment::WorTimingSequenceIssue;

    let WorTimingSequence::Rejected(rejected) = assess_recorded(file) else {
        panic!("the incomplete source cannot supply a complete interval hull");
    };
    let [
        WorTimingSequenceIssue::Unaligned { slot: first },
        WorTimingSequenceIssue::Unaligned { slot: third },
        WorTimingSequenceIssue::Unaligned { slot: fourth },
    ] = rejected.issues()
    else {
        panic!("all untimed words must be retained, including after the timed word");
    };
    assert_eq!([first.get(), third.get(), fourth.get()], [0, 2, 3]);
}

/// Use the admitted bindings to identify the roots that own the authored
/// intervals. A marker skipped before or after a lexical anchor must not
/// displace a supplied marker onto either omitted position.
pub(super) fn check_optional_runs(
    file: &talkbank_model::model::ChatFile,
) -> Result<(), talkbank_parser_tests::test_error::TestError> {
    use talkbank_parser_tests::test_error::TestError;
    type RecordedSlot = (usize, &'static str, u64, u64);
    let expected: [&[RecordedSlot]; 2] = [
        &[
            (1, "one", 100, 200),
            (2, "xxx", 200, 300),
            (3, "two", 300, 400),
        ],
        &[
            (0, "xxx", 500, 600),
            (1, "one", 600, 700),
            (2, "xxx", 700, 800),
            (3, "xxx", 800, 900),
            (4, "two", 900, 1000),
            (5, "xxx", 1000, 1100),
        ],
    ];

    let mut utterances = file.utterances();
    for expected_slots in expected {
        let turn = utterances
            .next()
            .ok_or_else(|| TestError::Failure("missing authored timing turn".to_owned()))?;
        let WorTimingBinding::CountMatched(placed) = bind_wor_timing(&turn.main, turn.wor_tier())
        else {
            return Err(TestError::Failure(
                "authored runs must have unique positions".to_owned(),
            ));
        };
        let WorTimingCorrespondence::Corroborated(corroborated) = corroborate_wor_timing(placed)
        else {
            return Err(TestError::Failure(
                "authored timing words must correspond".to_owned(),
            ));
        };
        let WorTimingSequence::Complete(complete) = assess_wor_timing_sequence(corroborated) else {
            return Err(TestError::Failure(
                "every supplied slot has a positive interval".to_owned(),
            ));
        };
        // Words and stretches are separate populations; their producing
        // roots put them back in the authored order.
        let mut observed: Vec<(usize, &str, u64, u64)> = complete
            .slots()
            .iter()
            .map(|slot| {
                (
                    slot.source_content().index(),
                    slot.main_text(),
                    slot.timing().start().get(),
                    slot.timing().end().get(),
                )
            })
            .collect();
        for stretch in complete.untranscribed_stretches() {
            let interval = stretch.interval().ok_or_else(|| {
                TestError::Failure("every authored stretch slot is timed".to_owned())
            })?;
            observed.push((
                stretch.source_content().index(),
                "xxx",
                interval.start().get(),
                interval.end().get(),
            ));
        }
        observed.sort_unstable_by_key(|slot| slot.0);
        assert_eq!(observed, expected_slots);
    }
    assert!(utterances.next().is_none());
    Ok(())
}
