//! Public split admission and execution over reference CHAT.
use talkbank_model::model::dependent_tier::wor::WorItem;
use talkbank_model::model::{Bullet, DependentTier, Utterance};
use talkbank_model::{ErrorFreeChatFile, ErrorFreeUtterance, WriteChat};
use talkbank_transform::rediarize::{DiarizationTimeline, DiarizationTurn, TimeSpanMs};
use talkbank_transform::utterance_split::{
    EarlierChildEndings, MorphologySplitSource, SplitChildren, SplitOutcome, SplitRefusal,
    TierInvalidationReason, UtteranceSplitPlan, WordSpeakerPartition, WordSpeakerSource,
    WordSpeakerSplitOutcome, WordSpeakerSplitPlan, WordSpeakerSplitRefusal,
};

const WOR: &str = include_str!("../../../../corpus/reference/tiers/wor.cha");
const GROUPS: &str = include_str!("../../../../corpus/reference/annotation/groups-regular.cha");
const REPLACEMENTS: &str =
    include_str!("../../../../corpus/reference/annotation/errors-and-replacements.cha");
const RETRACES: &str = include_str!("../../../../corpus/reference/annotation/retrace.cha");
const SEPARATORS: &str = include_str!("../../../../corpus/reference/content/separators.cha");
const CA_INTONATION: &str = include_str!("../../../../corpus/reference/ca/intonation.cha");
const PHON_INTERVALS: &str = include_str!("../../../../corpus/reference/tiers/phon-intervals.cha");
const WOR_REPLACEMENTS: &str =
    include_str!("../../../../corpus/reference/tiers/wor-replacements.cha");

#[path = "speaker_partition_corpus.rs"]
mod speaker_partition_contracts;

fn fixture(source: &str) -> ErrorFreeChatFile<talkbank_model::validation::ValidChatFile> {
    talkbank_transform::parse_error_free_validated(
        &talkbank_parser::TreeSitterParser::new().expect("grammar"),
        source,
        talkbank_model::RuleSelection::new(),
        talkbank_model::model::TranscriptName::Anonymous,
        &talkbank_model::NullErrorSink,
    )
    .expect("admitted reference CHAT")
}

/// The utterance at `position` of an admitted file, as a split's input.
fn witness(
    file: &ErrorFreeChatFile<impl talkbank_model::AdmittedDocument>,
    position: usize,
) -> ErrorFreeUtterance<'_> {
    file.error_free_utterances()
        .nth(position)
        .expect("reference utterance")
}

/// The utterance at `position` in an owned edit. A split witness can only be
/// taken after completed edit admission.
fn utterance_mut(file: &mut talkbank_model::ChatFileEdit, position: usize) -> &mut Utterance {
    file.document_mut()
        .lines_mut()
        .as_mut_slice()
        .iter_mut()
        .filter_map(|line| match line {
            talkbank_model::model::Line::Record(record) => {
                panic!("a test fixture holds a file record: {record:?}")
            }
            talkbank_model::model::Line::Unreadable(line) => {
                panic!(
                    "a test fixture holds an unreadable line: {:?}",
                    line.bytes()
                )
            }
            talkbank_model::model::Line::Utterance(utterance) => Some(utterance.as_mut()),
            talkbank_model::model::Line::Header(_) => None,
        })
        .nth(position)
        .expect("reference utterance")
}

/// A copy of `file` holding `utterance` at `position`, so an utterance built
/// by a test (a split child, an edited copy) can be taken as a split's input.
fn hosting(
    file: &ErrorFreeChatFile<impl talkbank_model::AdmittedDocument>,
    position: usize,
    utterance: Utterance,
) -> ErrorFreeChatFile<talkbank_model::EditedChatFile> {
    let mut host = file.edit_copy();
    *utterance_mut(&mut host, position) = utterance;
    host.admit().expect("recovery-free constructed host")
}

/// The children of a partition the test expects to split.
fn split(outcome: SplitOutcome<'_>) -> SplitChildren<'_> {
    match outcome {
        SplitOutcome::Split(split) => split,
        SplitOutcome::Unchanged => panic!("expected a split"),
    }
}

/// The children of a word-speaker partition the test expects to split.
fn speaker_split<'a>(outcome: &'a WordSpeakerSplitOutcome<'_>) -> &'a SplitChildren<'a> {
    match outcome.partition() {
        WordSpeakerPartition::Split(split) => split,
        WordSpeakerPartition::Relabeled { .. } => panic!("expected a speaker split"),
    }
}

// Test state utterance-split-embedded: embedded canonical CHAT supplies words, tiers and spans;
// parsers, edit candidates and any synthetic timing or timeline values are local to the test.

/// Guards: corroborated word timing determines each child's measured interval.
/// Kind: boundary
/// Not a type: Corroboration binds timing to source words, while the supplied child assignments determine the precise first and last timed slots for each emitted child.
/// State: [utterance-split-embedded]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn corroborated_word_timing_measures_each_child() {
    let chat = fixture(WOR);
    let source = chat
        .error_free_utterances()
        .next()
        .expect("timed utterance");
    let outcome = split(
        UtteranceSplitPlan::for_word_timing(source, &[0, 1], EarlierChildEndings::Period)
            .expect("admitted split")
            .execute(),
    );
    assert_eq!(outcome.children().len(), 2);
    assert_eq!(outcome.invalidated_tiers().len(), 0);
    let text = outcome
        .children()
        .iter()
        .map(WriteChat::to_chat_string)
        .collect::<Vec<_>>()
        .join("\n");
    insta::assert_snapshot!("corroborated_split_word_timing", text);
    let bullets: Vec<_> = outcome
        .children()
        .iter()
        .map(|child| {
            child
                .main
                .content
                .bullet
                .as_ref()
                .and_then(talkbank_model::BulletState::as_parsed)
                .expect("measured child")
        })
        .collect();
    assert_eq!(
        bullets[0],
        &Bullet::new(talkbank_model::Location::Unlocated, 100, 300)
    );
    assert_eq!(
        bullets[1],
        &Bullet::new(talkbank_model::Location::Unlocated, 300, 600)
    );
}

/// Guards: a single-child assignment preserves the source without reconstruction.
/// Kind: boundary
/// Not a type: The caller supplies numeric affiliations at runtime, and constructor admission must recognize their single-run case before selecting the unchanged outcome.
/// State: [utterance-split-embedded]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn an_assignment_naming_one_child_leaves_the_source_unchanged() {
    let chat = fixture(RETRACES);
    let source = chat
        .error_free_utterances()
        .nth(5)
        .expect("morphology reference");
    let projected = MorphologySplitSource::new(source);
    let assignments = vec![usize::MAX; projected.slot_count()];
    let outcome = projected
        .plan(&assignments, EarlierChildEndings::Period)
        .expect("unchanged plan")
        .execute();
    assert!(matches!(outcome, SplitOutcome::Unchanged));
}

/// Guards: assignment count drift and disjoint runs refuse before reordering content.
/// Kind: boundary
/// Not a type: The private plan exists only after checking the actual label count and contiguous-run property of the externally supplied affiliation slice.
/// State: [utterance-split-embedded]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn count_drift_and_disjoint_labels_cannot_reorder_content() {
    let chat = fixture(WOR);
    let source = chat.error_free_utterances().nth(1).expect("three words");
    assert!(matches!(
        UtteranceSplitPlan::for_word_timing(source, &[0, 1], EarlierChildEndings::Period),
        Err(SplitRefusal::SlotCount {
            expected: 3,
            actual: 2
        })
    ));
    assert!(matches!(
        UtteranceSplitPlan::for_word_timing(source, &[0, 1, 0], EarlierChildEndings::Period),
        Err(SplitRefusal::DisjointGroup { group: 0 })
    ));
}

/// Guards: The annotated group refuses a cut inside its slots and passes whole through a
///   three-child partition, with the source's ending on the last child.
/// Kind: boundary
/// Not a type: Both proposals borrow one retained source population. The concrete eight labels
///   and authored group extent determine the valid cut positions and reconstructed CHAT.
/// State: [utterance-split-embedded]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn annotated_group_survives_a_valid_split_after_refusing_an_internal_cut() {
    let chat = fixture(GROUPS);
    let source = chat
        .error_free_utterances()
        .next()
        .expect("annotated group");
    let projected = MorphologySplitSource::new(source);
    assert!(matches!(
        projected.plan(&[0, 0, 0, 1, 1, 1, 1, 1], EarlierChildEndings::Period),
        Err(SplitRefusal::IndivisibleContent { content_index: 2 })
    ));
    let outcome = split(
        projected
            .plan(&[0, 0, 1, 1, 1, 1, 2, 2], EarlierChildEndings::Period)
            .expect("both boundaries surround the annotated group")
            .execute(),
    );
    let retained = outcome
        .children()
        .iter()
        .flat_map(|child| child.main.content.content.iter());
    assert!(retained.eq(source.main.content.content.iter()));
    let written: Vec<_> = outcome
        .children()
        .iter()
        .map(WriteChat::to_chat_string)
        .collect();
    assert_eq!(
        written,
        [
            "*CHI:\they [= foo] man .\n",
            "*CHI:\t<what in the world> [= bar] .\n",
            "*CHI:\tisn't [= baz] this ?\n",
        ]
    );
}

/// Guards: morphology assignments cannot strand a separator in a child.
/// Kind: boundary
/// Not a type: Well-typed morphology labels may leave the actual separator without a legal neighboring child, which constructor admission must detect from those positions.
/// State: [utterance-split-embedded]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn a_morphology_assignment_cannot_strand_a_separator_in_a_child() {
    let chat = fixture(SEPARATORS);
    let source = chat
        .error_free_utterances()
        .next()
        .expect("well, I think so");
    assert!(matches!(
        UtteranceSplitPlan::for_morphology(source, &[0, 1, 1, 1, 1], EarlierChildEndings::Period),
        Err(SplitRefusal::LeadingSeparator { content_index: 1 })
    ));
    let kept = split(
        UtteranceSplitPlan::for_morphology(source, &[0, 0, 1, 1, 1], EarlierChildEndings::Period)
            .expect("the comma travels with its preceding word")
            .execute(),
    );
    assert_eq!(kept.children().len(), 2);
    assert!(kept.children()[0].to_chat_string().contains("well , ."));
}

/// Guards: CA splitting preserves the authored absence of a final terminator.
/// Kind: boundary
/// Not a type: CA permits an absent final terminator, and rebuilding must retain that actual source ending while applying the selected earlier-child ending policy.
/// State: [utterance-split-embedded]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn a_ca_split_preserves_the_authored_unmarked_last_ending() {
    let chat = fixture(CA_INTONATION);
    let source = chat.error_free_utterances().next().expect("rising to high");
    assert!(
        source.main.content.terminator.is_none(),
        "the CA contour is content, not a terminator"
    );
    let outcome = split(
        UtteranceSplitPlan::for_word_timing(source, &[0, 1, 1], EarlierChildEndings::Period)
            .expect("two source-bounded children")
            .execute(),
    );
    assert_eq!(outcome.children().len(), 2);
    assert_eq!(
        outcome.children()[1].main.content.terminator,
        source.main.content.terminator
    );
    assert!(
        outcome.children()[1]
            .to_chat_string()
            .ends_with("to high ⇗\n")
    );
}

/// Guards: phonological interval invalidation names its actual source tier.
/// Kind: boundary
/// Not a type: A split boundary changes the interval domain, so concrete retained phonological tiers must yield receipts naming the actual tier rather than another equal-count source.
/// State: [utterance-split-embedded]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn phonological_intervals_are_invalidated_against_their_actual_source_tier() {
    let chat = fixture(PHON_INTERVALS);
    let source = chat
        .error_free_utterances()
        .next()
        .expect("phonological intervals");
    let outcome = split(
        UtteranceSplitPlan::for_word_timing(
            source,
            &[0, 0, 1, 1, 1, 1],
            EarlierChildEndings::Period,
        )
        .expect("a boundary after the second spoken word")
        .execute(),
    );
    assert_eq!(outcome.children().len(), 2);
    let interval_loss = outcome
        .invalidated_tiers()
        .iter()
        .find(|loss| matches!(loss.tier(), DependentTier::Phoint(_)))
        .expect("the actual interval tier has a loss receipt");
    assert_eq!(
        interval_loss.reason(),
        TierInvalidationReason::BoundaryDependent
    );
    assert!(std::ptr::eq(
        interval_loss.tier(),
        &source.dependent_tiers[interval_loss.index()].tier
    ));
    assert!(outcome.children().iter().all(|child| {
        child
            .dependent_tiers
            .iter()
            .all(|entry| !matches!(entry.tier, DependentTier::Phoint(_)))
    }));
}

/// Guards: word timing partitions spoken originals across replacement targets.
/// Kind: boundary
/// Not a type: Both replacement domains are represented in the model, and the supplied timing and assignment values must be matched to the spoken originals during admission.
/// State: [utterance-split-embedded]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn replacement_word_timing_partitions_spoken_originals_not_replacement_targets() {
    let chat = fixture(WOR_REPLACEMENTS);
    assert_eq!(
        chat.error_free_utterances().count(),
        2,
        "single- and multiple-target controls"
    );
    for (source, start) in chat.error_free_utterances().zip([100, 500]) {
        let outcome = split(
            UtteranceSplitPlan::for_word_timing(source, &[0, 0, 1, 1], EarlierChildEndings::Period)
                .expect("four spoken slots, regardless of target length")
                .execute(),
        );
        assert_eq!(outcome.children().len(), 2);
        assert!(outcome.invalidated_tiers().is_empty());
        assert_eq!(
            outcome.children()[0].main.content.bullet,
            Some(Bullet::new(talkbank_model::Location::Unlocated, start, start + 200).into())
        );
        assert_eq!(
            outcome.children()[1].main.content.bullet,
            Some(
                Bullet::new(
                    talkbank_model::Location::Unlocated,
                    start + 200,
                    start + 400
                )
                .into()
            )
        );
        let last = &outcome.children()[1];
        assert_eq!(
            last.wor_tier()
                .expect("corroborated originals")
                .words()
                .map(|word| word.cleaned_text())
                .collect::<Vec<_>>(),
            vec!["child", "speaking"]
        );
        assert!(last.to_chat_string().contains("child [:"));
    }
}

/// Guards: replacement targets remain atomic across distinct assignment domains.
/// Kind: boundary
/// Not a type: The runtime assignment slice can use a mismatched domain or cross an actual replacement target, which the domain-specific plan constructor must refuse.
/// State: [utterance-split-embedded]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn replacement_targets_stay_atomic_and_domains_are_not_interchangeable() {
    let chat = fixture(REPLACEMENTS);
    let source = chat
        .error_free_utterances()
        .nth(5)
        .expect("two-target replacement");
    assert!(matches!(
        UtteranceSplitPlan::for_morphology(source, &[0, 0, 0, 1, 1], EarlierChildEndings::Period),
        Err(SplitRefusal::IndivisibleContent { content_index: 2 })
    ));
    assert!(matches!(
        UtteranceSplitPlan::for_morphology(source, &[0, 0, 1, 1], EarlierChildEndings::Period),
        Err(SplitRefusal::SlotCount {
            expected: 5,
            actual: 4
        })
    ));
    let spoken = split(
        UtteranceSplitPlan::for_word_timing(source, &[0, 0, 1, 1], EarlierChildEndings::Period)
            .expect("four spoken original slots")
            .execute(),
    );
    assert_eq!(spoken.children().len(), 2);
    assert!(
        spoken.children()[1]
            .to_chat_string()
            .contains("child [: a+er b] speaking")
    );
}

/// Guards: boundary-dependent analysis loss retains explicit source-tier receipts.
/// Kind: boundary
/// Not a type: The typed split owns its source, while the concrete boundary-dependent tier population determines every required invalidation receipt and retained payload.
/// State: [utterance-split-embedded]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn boundary_dependent_analysis_has_explicit_source_bound_loss_receipts() {
    let chat = fixture(RETRACES);
    let source = chat
        .error_free_utterances()
        .nth(5)
        .expect("mor and gra reference");
    let outcome = split(
        UtteranceSplitPlan::for_morphology(source, &[0, 1, 1], EarlierChildEndings::Period)
            .expect("after retrace and kept word")
            .execute(),
    );
    assert_eq!(outcome.invalidated_tiers().len(), 2);
    for (index, loss) in outcome.invalidated_tiers().iter().enumerate() {
        assert_eq!(loss.index(), index);
        assert_eq!(loss.reason(), TierInvalidationReason::BoundaryDependent);
        assert!(std::ptr::eq(
            loss.tier(),
            &source.dependent_tiers[index].tier
        ));
    }
    assert!(
        outcome
            .children()
            .iter()
            .all(|child| child.dependent_tiers.is_empty())
    );
    assert!(
        outcome.children()[0]
            .to_chat_string()
            .contains("[//] kitty")
    );
}

fn timeline(turns: &[(&str, u64, u64)]) -> DiarizationTimeline {
    DiarizationTimeline::new(
        turns
            .iter()
            .map(|(track, start, end)| {
                DiarizationTurn::new(
                    talkbank_model::SpeakerCode::new(*track),
                    TimeSpanMs::new(*start, *end).expect("control interval"),
                )
                .expect("control track")
            })
            .collect(),
    )
}

/// Guards: returning to an earlier speaker creates a new run without reordering words.
/// Kind: measurement
/// Not a type: Valid track names can recur in the supplied word ownership sequence, and run construction must preserve their original order instead of grouping by identity.
/// State: [utterance-split-embedded]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn speaker_runs_can_return_to_an_earlier_track_without_reordering_words() {
    let chat = fixture(WOR);
    let source = chat
        .error_free_utterances()
        .nth(1)
        .expect("three measured words");
    let turns = timeline(&[("CHI", 700, 800), ("MOT", 800, 1000), ("CHI", 1000, 1200)]);
    let plan = WordSpeakerSplitPlan::admit(source, &turns).expect("measured speaker changes");
    assert_eq!(plan.ownership().len(), 3);
    let outcome = plan.execute();
    assert_eq!(outcome.ownership().len(), 3);
    let children = speaker_split(&outcome);
    let records: Vec<_> = children
        .children()
        .iter()
        .map(|child| {
            let bullet = child
                .main
                .content
                .bullet
                .as_ref()
                .and_then(talkbank_model::BulletState::as_parsed)
                .expect("measured child hull");
            (
                child.main.speaker.as_str(),
                bullet.timing.start_ms,
                bullet.timing.end_ms,
            )
        })
        .collect();
    assert_eq!(
        records,
        vec![("CHI", 700, 800), ("MOT", 800, 1000), ("CHI", 1000, 1200)]
    );
    assert!(children.children()[0].to_chat_string().contains("how ."));
    assert!(children.children()[1].to_chat_string().contains("are ."));
    assert!(children.children()[2].to_chat_string().contains("you ?"));
    assert!(children.invalidated_tiers().is_empty());
    assert_eq!(source.main.speaker.as_str(), "MOT");
    let parts = outcome.into_parts();
    let WordSpeakerPartition::Split(split) = parts.partition else {
        panic!("consumed speaker split")
    };
    assert_eq!(parts.ownership.len(), 3);
    assert_eq!(split.children()[1].main.speaker.as_str(), "MOT");
}

/// Guards: duplicate diarization turns contribute unioned ownership duration.
/// Kind: measurement
/// Not a type: The timeline can contain overlapping duplicate turns, whose actual interval union must determine ownership duration without counting held time twice.
/// State: [utterance-split-embedded]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn speaker_word_ownership_unions_duplicate_turns_instead_of_double_counting() {
    let chat = fixture(WOR);
    let source = chat.error_free_utterances().next().expect("two words");
    let turns = timeline(&[("CHI", 100, 600), ("MOT", 100, 250), ("MOT", 100, 250)]);
    let plan = WordSpeakerSplitPlan::admit(source, &turns).expect("unique union-duration winners");
    assert_eq!(
        plan.ownership().first().shares(),
        &[
            (talkbank_model::SpeakerCode::new("CHI"), 200),
            (talkbank_model::SpeakerCode::new("MOT"), 150),
        ]
    );
    let outcome = plan.execute();
    assert!(matches!(outcome.partition(),
        WordSpeakerPartition::Relabeled { speaker } if speaker.as_str() == "CHI"));
    assert_eq!(outcome.ownership().len(), 2);
    let parts = outcome.into_parts();
    assert!(matches!(parts.partition,
        WordSpeakerPartition::Relabeled { speaker } if speaker.as_str() == "CHI"));
    assert_eq!(parts.ownership.first().winner().as_str(), "CHI");
    assert_eq!(parts.ownership.last().winner().as_str(), "CHI");
    assert_eq!(parts.ownership.following().len(), 1);
    let encoded = serde_json::to_value(&parts.ownership).expect("ownership array wire");
    let expected = serde_json::to_value((&parts.ownership).into_iter().collect::<Vec<_>>())
        .expect("independent array view");
    assert_eq!(encoded, expected);
    assert!(
        encoded.is_array(),
        "implementation fields are not the public wire"
    );
    assert_eq!(
        parts.ownership.is_empty(),
        encoded.as_array().expect("ownership array").is_empty()
    );
    assert_eq!(parts.ownership.into_iter().count(), 2);
}

/// Guards: single-run speaker measurement preserves the source and ownership array representation.
/// Kind: measurement
/// Not a type: Admitted timing can yield one speaker run, whose selected unchanged payload and serialized ownership array must retain the supplied source and measured values.
/// State: [utterance-split-embedded]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn singleton_speaker_measurement_preserves_the_source_and_array_wire() {
    let chat = fixture(WOR);
    let source = chat
        .error_free_utterances()
        .nth(2)
        .expect("one timed Cantonese word");
    let turns = timeline(&[("MOT", 2000, 2400), ("CHI", 2000, 2100)]);
    let plan = WordSpeakerSplitPlan::admit(source, &turns).expect("unique held-time winner");
    let outcome = plan.execute();
    assert!(matches!(outcome.partition(),
        WordSpeakerPartition::Relabeled { speaker } if speaker.as_str() == "MOT"));
    assert_eq!(source.main.speaker.as_str(), "CHI");
    let parts = outcome.into_parts();
    assert_eq!(
        parts.ownership.first().shares(),
        &[
            (talkbank_model::SpeakerCode::new("MOT"), 400),
            (talkbank_model::SpeakerCode::new("CHI"), 100),
        ]
    );
    assert_eq!(parts.ownership.last().winner().as_str(), "MOT");
    let encoded = serde_json::to_value(&parts.ownership).expect("singleton array wire");
    let array = encoded
        .as_array()
        .expect("array rather than implementation fields");
    assert_eq!(array.len(), 1);
    assert_eq!(parts.ownership.len(), array.len());
    assert_eq!(parts.ownership.is_empty(), array.is_empty());
    assert_eq!(
        parts
            .ownership
            .into_iter()
            .map(|held| held.total_ms())
            .collect::<Vec<_>>(),
        [500]
    );
}

/// Guards: an uncovered word refuses instead of inheriting another word's speaker.
/// Kind: measurement
/// Not a type: The supplied timeline can leave a word's interval uncovered, which ownership admission must distinguish from an actual measured winner.
/// State: [utterance-split-embedded]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn an_uncovered_word_cannot_inherit_the_nearest_or_previous_speaker() {
    let chat = fixture(WOR);
    let source = chat.error_free_utterances().next().expect("two words");
    for (turns, expected_slot) in [
        (timeline(&[("MOT", 700, 1200)]), 0),
        (timeline(&[("CHI", 100, 300), ("MOT", 700, 1200)]), 1),
    ] {
        assert!(matches!(
            WordSpeakerSplitPlan::admit(source, &turns),
            Err(WordSpeakerSplitRefusal::UncoveredWord { slot }) if slot == expected_slot
        ));
    }
}

/// Guards: tied word ownership refuses independently of track names and turn order.
/// Kind: measurement
/// Not a type: Two concrete tracks can hold equal measured duration for one word, and no type of track name supplies authority to choose between them.
/// State: [utterance-split-embedded]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn tied_word_ownership_is_not_resolved_by_track_name_or_turn_order() {
    let chat = fixture(WOR);
    let source = chat.error_free_utterances().next().expect("two words");
    for (turns, expected_slot) in [
        (timeline(&[("CHI", 100, 600), ("MOT", 100, 600)]), 0),
        (timeline(&[("MOT", 100, 600), ("CHI", 100, 600)]), 0),
        (timeline(&[("CHI", 100, 600), ("MOT", 300, 600)]), 1),
    ] {
        assert!(matches!(
            WordSpeakerSplitPlan::admit(source, &turns),
            Err(WordSpeakerSplitRefusal::TiedWord { slot, .. }) if slot == expected_slot
        ));
    }
}

/// Guards: a parent interval cannot substitute for missing or incomplete word timing.
/// Kind: boundary
/// Not a type: A parent interval and word intervals are distinct evidence, so source admission must inspect missing or incomplete word timing without promoting the parent value.
/// State: [utterance-split-embedded]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn a_parent_bullet_cannot_replace_missing_or_incomplete_word_evidence() {
    let chat = fixture(WOR);
    let turns = timeline(&[("CHI", 100, 600)]);
    let mut missing = chat.edit_copy();
    utterance_mut(&mut missing, 0)
        .edit_tiers()
        .dependent_tiers
        .clear();
    let missing = missing.admit().expect("recovery-free edited observation");
    assert!(matches!(
        WordSpeakerSplitPlan::admit(witness(&missing, 0), &turns),
        Err(WordSpeakerSplitRefusal::MissingWordTiming)
    ));
    let mut incomplete = chat.edit_copy();
    let DependentTier::Wor(wor) = &mut utterance_mut(&mut incomplete, 0)
        .edit_tiers()
        .dependent_tiers[0]
        .tier
    else {
        panic!("reference word tier")
    };
    assert!(matches!(wor.items[0], WorItem::Word(_)), "reference word");
    let mut first = true;
    wor.rewrite_words(|mut word| {
        if std::mem::take(&mut first) {
            word.inline_bullet = None;
        }
        word
    });
    let incomplete = incomplete
        .admit()
        .expect("recovery-free edited observation");
    assert!(matches!(
        WordSpeakerSplitPlan::admit(witness(&incomplete, 0), &turns),
        Err(WordSpeakerSplitRefusal::IncompleteWordTiming { .. })
    ));
}

/// Invalid API inputs must refuse before acoustic inference, not mint a plan.
/// Guards: word-speaker admission refuses empty, count-drifted and lexically stale timing.
/// Kind: boundary
/// Not a type: The completed edit payload may contain empty or stale timing values, which word-source admission must compare with the actual main words before issuing its private timing proof.
/// State: [utterance-split-embedded]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn word_speaker_source_refuses_empty_drifted_and_lexically_stale_timing() {
    let chat = fixture(WOR);
    let mut drifted = chat.edit_copy();
    let DependentTier::Wor(wor) =
        &mut utterance_mut(&mut drifted, 0).edit_tiers().dependent_tiers[0].tier
    else {
        panic!("reference word tier")
    };
    wor.items.pop();
    let drifted = drifted.admit().expect("recovery-free edited observation");
    assert!(matches!(
        WordSpeakerSource::admit(witness(&drifted, 0)),
        Err(WordSpeakerSplitRefusal::WordCount { main: 2, wor: 1 })
    ));

    let mut stale = chat.edit_copy();
    let DependentTier::Wor(wor) =
        &mut utterance_mut(&mut stale, 0).edit_tiers().dependent_tiers[0].tier
    else {
        panic!("reference word tier")
    };
    wor.items[0] = wor.items[1].clone();
    let stale = stale.admit().expect("recovery-free edited observation");
    assert!(matches!(
        WordSpeakerSource::admit(witness(&stale, 0)),
        Err(WordSpeakerSplitRefusal::LexicalMismatch { slots }) if slots == vec![0]
    ));

    let mut empty = chat.edit_copy();
    let utterance = utterance_mut(&mut empty, 0);
    utterance.edit_tiers().main.content.content = Vec::new().into();
    let DependentTier::Wor(wor) = &mut utterance.edit_tiers().dependent_tiers[0].tier else {
        panic!("reference word tier")
    };
    wor.items.clear();
    let empty = empty.admit().expect("recovery-free empty control");
    assert!(matches!(
        WordSpeakerSource::admit(witness(&empty, 0)),
        Err(WordSpeakerSplitRefusal::EmptyWordTiming)
    ));
    let mut empty = empty.into_editable();
    utterance_mut(&mut empty, 0)
        .edit_tiers()
        .dependent_tiers
        .clear();
    let empty = empty.admit().expect("recovery-free empty-tier control");
    assert!(matches!(
        WordSpeakerSource::admit(witness(&empty, 0)),
        Err(WordSpeakerSplitRefusal::EmptyWordTiming)
    ));
}

/// Guards: complete source timing is admitted independently before binding a timeline.
/// Kind: boundary
/// Not a type: The source timing proof is separate from timeline binding, and its constructor must accept the concrete complete word evidence without requiring an acoustic timeline.
/// State: [utterance-split-embedded]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn complete_word_timing_is_admitted_before_a_timeline_is_available() {
    let chat = fixture(WOR);
    let source = chat.error_free_utterances().next().expect("timed source");
    let admitted = WordSpeakerSource::admit(source).expect("eligible source before inference");
    assert_eq!(admitted.timing().slots().len(), 2);
    assert_eq!(admitted.timing().hull().start().get(), 100);
    assert_eq!(admitted.timing().hull().end().get(), 600);
    let turns = timeline(&[("CHI", 100, 300), ("MOT", 300, 600)]);
    let outcome = admitted
        .bind_timeline(&turns)
        .expect("same admitted source")
        .execute();
    assert_eq!(speaker_split(&outcome).children().len(), 2);
    assert_eq!(outcome.ownership().len(), 2);
}
