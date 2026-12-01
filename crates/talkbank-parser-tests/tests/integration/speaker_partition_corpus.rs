//! Structural speaker-partition policy over admitted reference models.
//!
//! Groups without authored timing receive an explicitly generated external
//! timing input. The canonical main-tier projection generates its words and
//! separators; these controls neither invent CHAT nor claim authored timing.
use talkbank_model::model::{Bullet, DependentTier, UtteranceContent};
use talkbank_model::{ErrorFreeChatFile, WriteChat};
use talkbank_transform::rediarize::{DiarizationTimeline, DiarizationTurn, TimeSpanMs};
use talkbank_transform::utterance_split::{
    EarlierChildEndings, SplitOutcome, SplitRefusal, UtteranceSplitPlan, WordSpeakerPartition,
    WordSpeakerSource, WordSpeakerSplitRefusal,
};

use super::{
    GROUPS, SEPARATORS, WOR_REPLACEMENTS, fixture, hosting, speaker_split, utterance_mut, witness,
};

/// A copy of `file` whose utterance at `position` carries a generated word
/// tier with explicit test timing. The copy completes edit admission before
/// lending an utterance to word-timing admission.
fn with_generated_test_timing(
    file: &ErrorFreeChatFile<impl talkbank_model::AdmittedDocument>,
    position: usize,
) -> ErrorFreeChatFile<talkbank_model::EditedChatFile> {
    let source = witness(file, position).utterance();
    let mut wor = source.main.generate_wor_tier();
    let mut slot = 0_u64;
    wor.rewrite_words(|word| {
        slot += 1;
        let start = 100 * slot;
        word.with_inline_bullet(Bullet::new(
            talkbank_model::Location::Unlocated,
            start,
            start + 100,
        ))
    });
    hosting(
        file,
        position,
        source.clone().add_dependent_tier(DependentTier::Wor(wor)),
    )
}

/// The number of timed word slots in `child`, a split's output, admitted as
/// a fresh split input in place of the utterance at `position` of `file`.
fn child_slot_count(
    file: &ErrorFreeChatFile<impl talkbank_model::AdmittedDocument>,
    position: usize,
    child: &talkbank_model::Utterance,
) -> usize {
    let host = hosting(file, position, child.clone());
    WordSpeakerSource::admit(witness(&host, position))
        .expect("child word tier corroborates its actual main tier")
        .timing()
        .slots()
        .len()
}

fn word_turns(
    source: &WordSpeakerSource<'_>,
    track: impl Fn(usize) -> &'static str,
) -> DiarizationTimeline {
    DiarizationTimeline::new(
        source
            .timing()
            .slots()
            .iter()
            .enumerate()
            .map(|(slot, word)| {
                DiarizationTurn::new(
                    talkbank_model::SpeakerCode::new(track(slot)),
                    TimeSpanMs::new(word.timing().start().get(), word.timing().end().get())
                        .expect("admitted positive word interval"),
                )
                .expect("control track")
            })
            .collect(),
    )
}

// Test state talkbank-parser-tests-speaker-partition-corpus-state: embedded canonical CHAT
// supplies words, tiers and spans. Parser owners, edit candidates and any synthetic timing or
// timeline values are local.

/// A real alternative policy: the boundary is before, not inside, the group.
/// Guards: a speaker boundary before an annotated group keeps that group whole.
/// Kind: boundary
/// Not a type: The source-bound plan constructor must compare the actual word affiliations with this group's extent before granting a legal boundary before the group.
/// State: [talkbank-parser-tests-speaker-partition-corpus-state]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn speaker_boundary_before_annotated_group_preserves_the_whole_group() {
    let chat = with_generated_test_timing(&fixture(GROUPS), 0);
    let source = witness(&chat, 0);
    let admitted = WordSpeakerSource::admit(source).expect("complete corroborated timing");
    assert_eq!(admitted.timing().slots().len(), 8);
    let turns = word_turns(&admitted, |slot| if slot < 2 { "CHI" } else { "MOT" });
    let outcome = admitted
        .bind_timeline(&turns)
        .expect("speaker change precedes the whole group")
        .execute();
    let split = speaker_split(&outcome);
    let children = split.children();
    assert_eq!(children.len(), 2);
    assert_eq!(children[0].main.speaker.as_str(), "CHI");
    assert_eq!(children[1].main.speaker.as_str(), "MOT");
    assert!(
        children[1]
            .to_chat_string()
            .contains("<what in the world> [= bar]")
    );
    let retained: Vec<_> = children
        .iter()
        .flat_map(|child| child.main.content.content.iter())
        .collect();
    assert_eq!(
        retained,
        source.main.content.content.iter().collect::<Vec<_>>()
    );
    let child_slot_counts: Vec<_> = children
        .iter()
        .map(|child| child_slot_count(&chat, 0, child))
        .collect();
    assert_eq!(child_slot_counts, [2, 6]);
}

/// Timing and unique winners cannot override structural indivisibility.
/// Guards: a speaker change inside an atomic group refuses despite complete timing.
/// Kind: boundary
/// Not a type: Complete timing admission establishes intervals but cannot supply structural divisibility inside the concrete annotated group crossed by the speaker change.
/// State: [talkbank-parser-tests-speaker-partition-corpus-state]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn speaker_boundary_inside_annotated_group_refuses_after_timing_admission() {
    let chat = with_generated_test_timing(&fixture(GROUPS), 0);
    let admitted =
        WordSpeakerSource::admit(witness(&chat, 0)).expect("complete corroborated timing");
    let turns = word_turns(&admitted, |slot| if slot < 3 { "CHI" } else { "MOT" });
    assert!(matches!(
        admitted.bind_timeline(&turns),
        Err(WordSpeakerSplitRefusal::Partition(
            SplitRefusal::IndivisibleContent { content_index: 2 }
        ))
    ));
}

/// Nested annotations have the same whole-unit versus internal-boundary policy.
/// Guards: nested annotated groups remain indivisible speaker units.
/// Kind: boundary
/// Not a type: An admitted outer group can contain nested atomic groups, and the supplied affiliations must be checked against their actual nested extents.
/// State: [talkbank-parser-tests-speaker-partition-corpus-state]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn nested_annotated_groups_remain_single_speaker_units() {
    let chat = fixture(GROUPS);
    for (position, expected_words) in [(2, 2), (3, 3)] {
        assert!(
            chat.utterances().nth(position).is_some(),
            "both nested annotation controls must exist"
        );
        let timed = with_generated_test_timing(&chat, position);
        let source = witness(&timed, position);
        let admitted = WordSpeakerSource::admit(source).expect("nested group timing");
        assert_eq!(admitted.timing().slots().len(), expected_words);
        let turns = word_turns(&admitted, |_| "MOT");
        let outcome = admitted
            .bind_timeline(&turns)
            .expect("whole nested group has one winner")
            .execute();
        assert!(matches!(outcome.partition(),
            WordSpeakerPartition::Relabeled { speaker } if speaker.as_str() == "MOT"));
        assert_eq!(outcome.ownership().len(), expected_words);

        let admitted = WordSpeakerSource::admit(source).expect("same nested group timing");
        let turns = word_turns(&admitted, |slot| if slot == 0 { "CHI" } else { "MOT" });
        assert!(matches!(
            admitted.bind_timeline(&turns),
            Err(WordSpeakerSplitRefusal::Partition(
                SplitRefusal::IndivisibleContent { content_index: 0 }
            ))
        ));
    }
}

/// Speaker runs follow recorded spoken-original timing, not replacement targets.
/// Guards: speaker runs measure spoken replacement originals.
/// Kind: boundary
/// Not a type: The replacement type carries both spoken originals and targets, while ownership admission must select the original timing domain for the supplied replacement values.
/// State: [talkbank-parser-tests-speaker-partition-corpus-state]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn speaker_runs_measure_replacement_originals_not_target_words() {
    let chat = fixture(WOR_REPLACEMENTS);
    let mut cases = 0;
    for (position, source) in chat.error_free_utterances().enumerate() {
        cases += 1;
        let admitted = WordSpeakerSource::admit(source).expect("authored replacement timing");
        assert_eq!(admitted.timing().slots().len(), 4);
        let turns = word_turns(&admitted, |slot| if slot % 2 == 0 { "CHI" } else { "MOT" });
        let outcome = admitted
            .bind_timeline(&turns)
            .expect("each spoken original has one unique winner")
            .execute();
        let children = speaker_split(&outcome).children();
        assert_eq!(children.len(), 4);
        assert_eq!(
            children[2].main.content.content[0],
            source.main.content.content[2]
        );
        for (slot, child) in children.iter().enumerate() {
            assert_eq!(
                child.main.speaker.as_str(),
                if slot % 2 == 0 { "CHI" } else { "MOT" }
            );
            assert_eq!(child_slot_count(&chat, position, child), 1);
        }
    }
    assert_eq!(cases, 2, "single- and multiple-target authored controls");
}

/// A controlled invalid-layout input still cannot mint a leading-separator child.
/// Guards: leading timed tag markers cannot become separate speaker children.
/// Kind: boundary
/// Not a type: A complete timing sidecar may contain leading tag markers, whose concrete source positions must be excluded from child speaker runs during admission.
/// State: [talkbank-parser-tests-speaker-partition-corpus-state]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn timed_leading_tag_markers_cannot_become_speaker_split_children() {
    let chat = fixture(SEPARATORS);
    let mut cases = 0;
    for position in 1..3 {
        cases += 1;
        let mut edited = chat.edit_copy();
        let source = utterance_mut(&mut edited, position);
        let marker = source
            .main
            .content
            .content
            .iter()
            .position(|item| matches!(item, UtteranceContent::Separator(_)))
            .expect("authored tag-question or vocative separator");
        source.edit_tiers().main.content.content =
            source.main.content.content[marker..].to_vec().into();
        let edited = edited.admit().expect("recovery-free edited group");
        let timed = with_generated_test_timing(&edited, position);
        let admitted = WordSpeakerSource::admit(witness(&timed, position))
            .expect("complete timing does not admit layout");
        assert_eq!(admitted.timing().slots().len(), 2);
        let turns = word_turns(&admitted, |slot| if slot == 0 { "CHI" } else { "MOT" });
        assert!(matches!(
            admitted.bind_timeline(&turns),
            Err(WordSpeakerSplitRefusal::Partition(
                SplitRefusal::LeadingSeparator { content_index: 0 }
            ))
        ));
    }
    assert_eq!(cases, 2, "both authored tag-marker alternatives");
}

/// Sidecar separator placement is a distinct wire policy, not lexical identity.
/// The extra endpoint markers are typed API boundary inputs, not authored CHAT.
/// Guards: timing partitions retain leading, interior and trailing word-tier separators.
/// Kind: boundary
/// Not a type: The partition owner fixes child membership, while rebuilding must emit the supplied separators at their correct leading, interior and trailing positions.
/// State: [talkbank-parser-tests-speaker-partition-corpus-state]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn timing_partition_retains_leading_interior_and_trailing_sidecar_separators() {
    let chat = fixture(SEPARATORS);
    let mut cases = 0;
    for position in 1..3 {
        cases += 1;
        let mut timed = with_generated_test_timing(&chat, position).into_editable();
        let source = utterance_mut(&mut timed, position);
        let mut wor = source.wor_tier().expect("generated sidecar").clone();
        let marker = wor
            .items
            .iter()
            .find(|item| matches!(item, super::WorItem::Separator { .. }))
            .expect("authored tag-marker alternative reaches generated sidecar")
            .clone();
        wor.items.insert(0, marker.clone());
        wor.items.push(marker.clone());
        source
            .edit_tiers()
            .dependent_tiers
            .retain(|tier| !matches!(tier.tier, DependentTier::Wor(_)));
        let edited = source.clone().add_dependent_tier(DependentTier::Wor(wor));
        let timed = timed.admit().expect("recovery-free timed candidate");
        let timed = hosting(&timed, position, edited);
        let source = witness(&timed, position);
        let admitted = WordSpeakerSource::admit(source)
            .expect("separators do not alter complete lexical slot admission");
        let last_root = admitted
            .timing()
            .slots()
            .iter()
            .last()
            .expect("nonempty admitted timing")
            .source_content()
            .index();
        let assignments: Vec<_> = admitted
            .timing()
            .slots()
            .iter()
            .map(|word| usize::from(word.source_content().index() == last_root))
            .collect();
        assert!(assignments.contains(&0) && assignments.contains(&1));
        let before = source.to_chat_string();
        let outcome =
            UtteranceSplitPlan::for_word_timing(source, &assignments, EarlierChildEndings::Period)
                .expect("boundary before the final whole root")
                .execute();
        let SplitOutcome::Split(split) = outcome else {
            panic!("two distinct source-root affiliations must split");
        };
        assert_eq!(split.children().len(), 2);
        let first = split.children()[0].wor_tier().expect("first child sidecar");
        let last = split.children()[1].wor_tier().expect("last child sidecar");
        assert_eq!(first.items.first(), Some(&marker));
        assert_eq!(last.items.last(), Some(&marker));
        let retained: Vec<_> = split
            .children()
            .iter()
            .flat_map(|child| {
                let host = hosting(&timed, position, child.clone());
                let admitted = WordSpeakerSource::admit(witness(&host, position))
                    .expect("each child retains its actual root words and complete timing");
                let hull = admitted.timing().hull();
                let bullet = child
                    .main
                    .content
                    .bullet
                    .as_ref()
                    .and_then(talkbank_model::BulletState::as_parsed)
                    .expect("child timing comes from the attached sidecar");
                assert_eq!(bullet.timing.start_ms, hull.start().get());
                assert_eq!(bullet.timing.end_ms, hull.end().get());
                child.wor_tier().expect("child sidecar").items.iter()
            })
            .collect();
        assert_eq!(
            retained,
            source
                .wor_tier()
                .expect("parent sidecar")
                .items
                .iter()
                .collect::<Vec<_>>()
        );
        assert_eq!(source.to_chat_string(), before);
    }
    assert_eq!(cases, 2, "both authored tag-marker alternatives");
}
