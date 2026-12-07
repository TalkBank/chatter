//! Ordering untimed and timed speech and section boundaries.

use super::*;

/// Guards: unique source-order brackets preserve untimed speech and its origin receipts.
/// Kind: policy
/// Not a type: the relative timestamp values determine whether an untimed frontier has a unique placement.
/// State: [talkbank-transform-transcript-merge-tests-state-2]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn source_order_merge_preserves_untimed_rows_and_origins_when_bracket_is_unique() {
    let mut reference = valid_fixture(FIX_REF_RICH_CHI).into_editable();
    let mut donor = valid_fixture(FIX_ASR_LABELED_RICH).into_editable();
    first_source_order_utterance(&mut reference)
        .edit_tiers()
        .main
        .content
        .bullet = None;
    let timing = &mut first_source_order_utterance(&mut donor)
        .edit_tiers()
        .main
        .content
        .bullet
        .as_mut()
        .and_then(talkbank_model::BulletState::as_parsed_mut)
        .unwrap()
        .timing;
    timing.start_ms = 7000;
    timing.end_ms = 8000;
    let reference = valid_edit(reference);
    let donor = valid_edit(donor);
    let merged =
        merge_chat_files_by_source_order(&reference, &donor, &[SpeakerCode::new("CHI")], &[])
            .unwrap();
    assert_eq!(
        merged.origins().collect::<Vec<_>>(),
        &[
            MergeOrigin::Retained(ReferenceIdx::new(UtteranceIdx::new(0))),
            MergeOrigin::Retained(ReferenceIdx::new(UtteranceIdx::new(1))),
            MergeOrigin::Inserted(DonorIdx::new(UtteranceIdx::new(0))),
        ]
    );
    let first = merged.utterances_with_origin().next().unwrap().0;
    assert!(first.main.content.bullet.is_none());
    assert!(first.semantic_eq(reference.utterances().next().unwrap()));
    assert_eq!(
        merged
            .report(|_, _| {})
            .file()
            .headers()
            .filter(|h| matches!(h, Header::End))
            .count(),
        1
    );
}

/// Guards: incomparable untimed frontiers are refused.
/// Kind: boundary
/// Not a type: source identity does not determine chronological order when concrete frontiers supply insufficient timing evidence.
/// State: [talkbank-transform-transcript-merge-tests-state-2]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn source_order_merge_refuses_incomparable_untimed_frontiers() {
    let mut reference = valid_fixture(FIX_REF_RICH_CHI).into_editable();
    let donor = valid_fixture(FIX_ASR_LABELED_RICH);
    first_source_order_utterance(&mut reference)
        .edit_tiers()
        .main
        .content
        .bullet = None;
    let reference = valid_edit(reference);
    assert!(matches!(
        merge_chat_files_by_source_order(&reference, &donor, &[SpeakerCode::new("CHI")], &[]),
        Err(MergeError::AmbiguousUtteranceOrder { .. })
    ));
}

/// Guards: overlapping source intervals survive without synthesized timestamp edits.
/// Kind: policy
/// Not a type: the merge policy permits overlaps and must preserve the exact numeric intervals during assembly.
/// State: [talkbank-transform-transcript-merge-tests-state-2]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn source_order_merge_preserves_overlapping_intervals_without_stamping() {
    let reference = valid_fixture(FIX_REF_RICH_CHI);
    let mut donor = valid_fixture(FIX_ASR_LABELED_RICH).into_editable();
    let timing = &mut first_source_order_utterance(&mut donor)
        .edit_tiers()
        .main
        .content
        .bullet
        .as_mut()
        .and_then(talkbank_model::BulletState::as_parsed_mut)
        .unwrap()
        .timing;
    timing.start_ms = 1000;
    timing.end_ms = 6000;
    let donor = valid_edit(donor);
    let merged =
        merge_chat_files_by_source_order(&reference, &donor, &[SpeakerCode::new("CHI")], &[])
            .unwrap();
    let inserted = merged.utterances_with_origin().nth(1).unwrap().0;
    assert!(inserted.semantic_eq(donor.utterances().next().unwrap()));
}

/// Guards: a reversed reference anchor is refused.
/// Kind: boundary
/// Not a type: the changed timestamp values need admission before they can establish ordered-source evidence.
/// State: [talkbank-transform-transcript-merge-tests-state-2]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn source_order_merge_refuses_source_anchor_reversal() {
    let mut reference = valid_fixture(FIX_REF_RICH_CHI).into_editable();
    let donor = valid_fixture(FIX_ASR_LABELED_RICH);
    first_source_order_utterance(&mut reference)
        .edit_tiers()
        .main
        .content
        .bullet
        .as_mut()
        .and_then(talkbank_model::BulletState::as_parsed_mut)
        .unwrap()
        .timing
        .start_ms = 6000;
    // A start after its end is invalid CHAT, so the reversed anchor never
    // reaches the source-order merge.
    let _ = &donor;
    let diagnostics = refused_by_validation(reference);
    assert!(
        diagnostics
            .iter()
            .any(|d| d.code == talkbank_model::ErrorCode::TimestampBackwards)
    );
}

fn first_source_order_utterance(file: &mut ChatFile) -> &mut talkbank_model::Utterance {
    file.lines_mut()
        .as_mut_slice()
        .iter_mut()
        .find_map(|line| match line {
            Line::Record(_) => None,
            Line::Unreadable(line) => {
                panic!(
                    "a test fixture holds an unreadable line: {:?}",
                    line.bytes()
                )
            }
            Line::Utterance(utterance) => Some(utterance.as_mut()),
            Line::Header(_) => None,
        })
        .unwrap()
}

/// Guards: section boundaries retain their headers and refuse indeterminate placement.
/// Kind: policy
/// Not a type: source-bound models still require comparing actual section and utterance positions during merge admission.
/// State: [talkbank-transform-transcript-merge-tests-state-2]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn source_order_boundary_sections_preserve_headers_or_refuse_ambiguous_placement() {
    let sections = valid_fixture(include_str!(
        "../../../../../corpus/reference/edge-cases/postcodes-and-gems.cha"
    ));
    let begin = sections.lines().iter().find(|line| {
        matches!(line, Line::Header(header) if matches!(header.as_ref(), Header::BeginGem { .. }))
    }).unwrap().clone();
    let end = sections.lines().iter().find(|line| {
        matches!(line, Line::Header(header) if matches!(header.as_ref(), Header::EndGem { .. }))
    }).unwrap().clone();
    let mut reference = valid_fixture(FIX_REF_RICH_CHI).into_editable();
    let donor = valid_fixture(FIX_ASR_LABELED_RICH).into_editable();
    let positions: Vec<_> = reference
        .lines()
        .iter()
        .enumerate()
        .filter_map(|(index, line)| matches!(line, Line::Utterance(_)).then_some(index))
        .collect();
    reference.lines_mut().insert(positions[1], end.clone());
    reference.lines_mut().insert(positions[0], begin.clone());
    let reference = valid_edit(reference);
    let donor = valid_edit(donor);
    assert!(matches!(
        merge_chat_files_by_source_order(&reference, &donor, &[SpeakerCode::new("CHI")], &[]),
        Err(MergeError::AmbiguousSectionPlacement { .. })
    ));
    let mut donor = donor.into_editable();
    let timing = &mut first_source_order_utterance(&mut donor)
        .edit_tiers()
        .main
        .content
        .bullet
        .as_mut()
        .and_then(talkbank_model::BulletState::as_parsed_mut)
        .unwrap()
        .timing;
    timing.start_ms = 7000;
    timing.end_ms = 8000;
    let donor = valid_edit(donor);
    let merged =
        merge_chat_files_by_source_order(&reference, &donor, &[SpeakerCode::new("CHI")], &[])
            .unwrap();
    assert_eq!(
        merged.origins().collect::<Vec<_>>(),
        &[
            MergeOrigin::Retained(ReferenceIdx::new(UtteranceIdx::new(0))),
            MergeOrigin::Retained(ReferenceIdx::new(UtteranceIdx::new(1))),
            MergeOrigin::Inserted(DonorIdx::new(UtteranceIdx::new(0))),
        ]
    );
    let output = merged.report(|_, _| {}).into_file();
    let actual: Vec<_> = output.lines().iter().filter(|line| {
        matches!(line, Line::Header(header) if matches!(header.as_ref(), Header::BeginGem { .. } | Header::EndGem { .. }))
    }).collect();
    assert_eq!(actual.len(), 2);
    assert!(actual[0].semantic_eq(&begin));
    assert!(actual[1].semantic_eq(&end));
}

/// Guards: a single selected untimed source retains its complete ordered lines and origin fates.
/// Kind: policy
/// Not a type: the preserve-one-source policy and its emitted line sequence remain observable after input admission.
/// State: [talkbank-transform-transcript-merge-tests-state-2]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn source_order_boundary_entirely_untimed_single_selected_source_is_preserved() {
    let mut reference = valid_fixture(FIX_REF_RICH_CHI).into_editable();
    for line in reference.lines_mut().as_mut_slice() {
        match line {
            Line::Record(record) => panic!("a test fixture holds a file record: {record:?}"),
            Line::Unreadable(line) => {
                panic!(
                    "a test fixture holds an unreadable line: {:?}",
                    line.bytes()
                )
            }
            Line::Utterance(utterance) => utterance.edit_tiers().main.content.bullet = None,
            Line::Header(header) => {
                if let Header::Media(media) = header.header_mut() {
                    media.status = Some(talkbank_model::MediaStatus::Known(
                        KnownMediaStatus::Unlinked,
                    ));
                }
            }
        }
    }
    let donor = reference.clone();
    let reference = valid_edit(reference);
    let donor = valid_edit(donor);
    let merged =
        merge_chat_files_by_source_order(&reference, &donor, &[SpeakerCode::new("CHI")], &[])
            .unwrap();
    assert_eq!(
        merged.origins().collect::<Vec<_>>(),
        &[
            MergeOrigin::Retained(ReferenceIdx::new(UtteranceIdx::new(0))),
            MergeOrigin::Retained(ReferenceIdx::new(UtteranceIdx::new(1))),
        ]
    );
    assert_eq!(
        merged.donor_fates(),
        &[DonorFate::ExcludedByRetain, DonorFate::ExcludedByRetain]
    );
    assert!(
        merged
            .utterances_with_origin()
            .all(|(u, _)| u.main.content.bullet.is_none())
    );
    let reported = merged.report(|_, _| {});
    assert_eq!(reported.file().lines().len(), reference.lines().len());
    assert!(
        reported
            .file()
            .lines()
            .iter()
            .zip(reference.lines().iter())
            .all(|(output, source)| output.semantic_eq(source))
    );
}

/// Guards: individually valid sections cannot acquire an arbitrary cross-source order.
/// Kind: policy
/// Not a type: each validation proof concerns one document and supplies no chronology between the two selected sections.
/// State: [talkbank-transform-transcript-merge-tests-state-2]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn independently_valid_sections_require_determined_cross_source_order() {
    let sections = valid_fixture(include_str!(
        "../../../../../corpus/reference/edge-cases/postcodes-and-gems.cha"
    ));
    let begin = sections.lines().iter().find(|line| {
        matches!(line, Line::Header(header) if matches!(header.as_ref(), Header::BeginGem { .. }))
    }).unwrap().clone();
    let end = sections.lines().iter().find(|line| {
        matches!(line, Line::Header(header) if matches!(header.as_ref(), Header::EndGem { .. }))
    }).unwrap().clone();
    let sectioned = |source| {
        let mut file = valid_fixture(source).into_editable();
        let first = file
            .lines()
            .iter()
            .position(|line| matches!(line, Line::Utterance(_)))
            .unwrap();
        file.lines_mut().insert(first, begin.clone());
        let before_end = file.lines().len() - 1;
        file.lines_mut().insert(before_end, end.clone());
        file.document()
            .clone()
            .validate_construction(
                talkbank_model::RuleSelection::new(),
                &talkbank_model::NullErrorSink,
                talkbank_model::model::TranscriptName::Anonymous,
            )
            .expect("each source section is independently valid");
        file
    };
    let reference = sectioned(FIX_REF_RICH_CHI);
    let donor = sectioned(FIX_ASR_LABELED_RICH);
    let reference = valid_edit(reference);
    let donor = valid_edit(donor);
    let error = merge_chat_files(&reference, &donor, &[SpeakerCode::new("CHI")], &[]).unwrap_err();
    // Refuse before choosing an arbitrary ordering that would subsequently
    // create invalid nesting. Independently valid inputs do not resolve this.
    assert!(matches!(error, MergeError::AmbiguousSectionOrder { .. }));
}

/// Guards: section placement uses source bounds and refuses an unresolved boundary gap.
/// Kind: policy
/// Not a type: moving the donor numeric interval across a source boundary changes placement admission while source identity remains fixed.
/// State: [talkbank-transform-transcript-merge-tests-state-2]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn section_placement_uses_source_bounds_and_refuses_a_gap() {
    let sections = valid_fixture(include_str!(
        "../../../../../corpus/reference/edge-cases/postcodes-and-gems.cha"
    ));
    let begin = sections.lines().iter().find(|line| {
        matches!(line, Line::Header(header) if matches!(header.as_ref(), Header::BeginGem { .. }))
    }).unwrap().clone();
    let end = sections.lines().iter().find(|line| {
        matches!(line, Line::Header(header) if matches!(header.as_ref(), Header::EndGem { .. }))
    }).unwrap().clone();
    let mut reference = valid_fixture(FIX_REF_RICH_CHI).into_editable();
    let donor = valid_fixture(FIX_ASR_LABELED_RICH);
    let positions: Vec<_> = reference
        .lines()
        .iter()
        .enumerate()
        .filter_map(|(index, line)| matches!(line, Line::Utterance(_)).then_some(index))
        .collect();
    reference.lines_mut().insert(positions[1], end);
    reference.lines_mut().insert(positions[0], begin);
    // The original fixture brackets the boundary between 3500 and 5000 ms.
    // Its donor begins at 3500: neither side is established by that bracket.
    let reference = valid_edit(reference);
    assert!(matches!(
        merge_chat_files(&reference, &donor, &[SpeakerCode::new("CHI")], &[]),
        Err(MergeError::AmbiguousSectionPlacement {
            previous_end: Some(3500),
            next_start: Some(5000),
            ..
        })
    ));

    // Extend the first source utterance to the next one's existing start,
    // making the boundary exactly 5000 ms. The donor at 3500 belongs before it.
    let mut reference = reference.into_editable();
    for line in reference.lines_mut().as_mut_slice() {
        if let Line::Utterance(utterance) = line {
            utterance
                .edit_tiers()
                .main
                .content
                .bullet
                .as_mut()
                .and_then(talkbank_model::BulletState::as_parsed_mut)
                .unwrap()
                .timing
                .end_ms = 5000;
            break;
        }
    }
    let reference = valid_edit(reference);
    let merged = merge_chat_files(&reference, &donor, &[SpeakerCode::new("CHI")], &[])
        .unwrap()
        .report(|_, _| {})
        .into_file();
    let donor_position = merged.lines().iter().position(|line| matches!(line, Line::Utterance(utterance) if utterance.main.speaker.as_str() == "INV")).unwrap();
    let end_position = merged.lines().iter().position(|line| matches!(line, Line::Header(header) if matches!(header.as_ref(), Header::EndGem { .. }))).unwrap();
    assert!(
        donor_position < end_position,
        "donor speech before the boundary must remain in the section"
    );

    let mut at_boundary = donor.into_editable();
    for line in at_boundary.lines_mut().as_mut_slice() {
        if let Line::Utterance(utterance) = line {
            let bullet = utterance
                .edit_tiers()
                .main
                .content
                .bullet
                .as_mut()
                .and_then(talkbank_model::BulletState::as_parsed_mut)
                .unwrap();
            bullet.timing.end_ms += 1500;
            bullet.timing.start_ms += 1500;
        }
    }
    let at_boundary = valid_edit(at_boundary);
    let merged = merge_chat_files(&reference, &at_boundary, &[SpeakerCode::new("CHI")], &[])
        .unwrap()
        .report(|_, _| {})
        .into_file();
    let donor_position = merged.lines().iter().position(|line| matches!(line, Line::Utterance(utterance) if utterance.main.speaker.as_str() == "INV")).unwrap();
    let end_position = merged.lines().iter().position(|line| matches!(line, Line::Header(header) if matches!(header.as_ref(), Header::EndGem { .. }))).unwrap();
    assert!(
        end_position < donor_position,
        "the boundary precedes an utterance starting exactly there"
    );
}
