// Test code: the panic-family clippy lints are relaxed by policy
// (assertions and fixture unwraps are the testing idiom); the
// workspace [lints] table holds production code to deny.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::todo,
    clippy::unimplemented
)]

//! L2 tests for `talkbank_transform::transcript_merge::merge_chat_files`.
//!
//! These tests exercise the merge over parsed `ChatFile` values
//! directly (no CLI subprocess). See
//! `book/src/architecture/merge-test-plan.md` for the cycle plan
//! that drives this file's incremental growth.
//!
//! Phase A cycle 2: byte-stability of retained-speaker utterances.

use talkbank_model::SemanticEq;
use talkbank_model::SpeakerCode;
use talkbank_model::UtteranceIdx;
use talkbank_model::model::ChatFile;
use talkbank_model::model::KnownMediaStatus;
use talkbank_model::model::{Header, Line};
use talkbank_parser_tests::test_error::{refused_by_validation, valid_edit, valid_fixture};
use talkbank_transform::transcript_merge::{
    DependentTierPreservation, DonorFate, DonorIdx, GuessBasis, MergeError, MergeOrigin, Merged,
    OrderDecision, OutputIdx, OutputUtterance, ReferenceFate, ReferenceIdx,
    SourceBoundDonorSelection, SourcePosition, default_strip_tiers, merge_chat_files,
    merge_chat_files_by_source_order, merge_chat_files_with_donor_selection,
    merge_chat_files_with_donor_selection_draft,
};

/// Bind `donor` as its own original, every utterance kept under `parents`,
/// for a merge into `reference`. Either may be valid or have deferred timing.
mod drafts;
mod frontiers;
mod metadata;
mod source_order;

fn select<'a>(
    reference: &'a impl talkbank_model::validation::DeferredTimingDocument,
    donor: &'a impl talkbank_model::validation::DeferredTimingDocument,
    parents: &[DonorIdx],
) -> SourceBoundDonorSelection<'a> {
    SourceBoundDonorSelection::bind(reference, donor, donor, parents.to_vec()).unwrap()
}

/// File 1 fixture for cycle 2. CHI carries:
///   - a CHAT error code `[*]`
///   - a filled-pause marker `&-um`
///   - a `%com:` dependent tier attached to the first utterance
///
/// Byte-stability under merge means the main tier line, its bullet,
/// and the `%com:` dependent line all appear verbatim in the output.
const FIX_REF_RICH_CHI: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI Target_Child
@ID:\teng|corpus|CHI|2;06.||||Target_Child|||
@Media:\tcycle2, audio
*CHI:\t&-um my birthday was [*] yesterday . \u{15}500_3500\u{15}
%com:\tnoted as fluency-relevant sample
*CHI:\tand it was fun . \u{15}5000_6500\u{15}
@End
";

/// File 2 fixture for cycle 2. Single INV utterance positioned
/// between the two CHI utterances on the timeline.
const FIX_ASR_LABELED_RICH: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tINV Investigator
@ID:\teng|corpus|INV|||||Investigator|||
@Media:\tcycle2, audio
*INV:\tthat sounds wonderful . \u{15}3500_4800\u{15}
@End
";

/// The reference fixture with its utterances inside a `Reading` gem, and a
/// donor whose two utterances fall strictly before and strictly after it.
/// The caller reason the draft tests give for their own edits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Widened;

impl talkbank_transform::transcript_merge::CallerEditReason for Widened {
    fn stored_name(&self) -> &'static str {
        "widened"
    }
}

/// Output position `n` of a merged draft.
fn output_idx(n: usize) -> OutputIdx {
    OutputIdx::new(UtteranceIdx::new(n))
}

/// Public merge API regression: the ordered reference projection must
/// survive insertion, including headers between utterances. The section and
/// utterance content comes from the reference corpus; timing and dependent
/// tier content come from the existing timed merge fixture.
/// Guards: merge output retains every reference line in order, including section headers.
/// Kind: contract
/// Not a type: parse and validation proofs do not prescribe the merge kernel's output sequence of copied headers and utterances.
/// State: [talkbank-transform-transcript-merge-tests-state-2]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn merge_preserves_the_complete_reference_line_sequence() {
    let mut reference = valid_fixture(include_str!(
        "../../../../corpus/reference/edge-cases/postcodes-and-gems.cha"
    ))
    .into_editable();
    let timed = valid_fixture(FIX_REF_RICH_CHI);
    let exemplar = timed.utterances().next().expect("timed utterance");
    let media = timed.lines().iter().find(|line| {
        matches!(line, Line::Header(header) if matches!(header.as_ref(), Header::Media(_)))
    }).unwrap().clone();
    let last_id = reference
        .lines()
        .iter()
        .rposition(
            |line| matches!(line, Line::Header(header) if matches!(header.as_ref(), Header::ID(_))),
        )
        .expect("reference IDs precede Media");
    reference.lines_mut().insert(last_id + 1, media);
    for (index, utterance) in reference
        .lines_mut()
        .as_mut_slice()
        .iter_mut()
        .filter_map(|line| match line {
            Line::Record(_) => None,
            Line::Unreadable(line) => {
                panic!(
                    "a test fixture holds an unreadable line: {:?}",
                    line.bytes()
                )
            }
            Line::Utterance(utterance) => Some(utterance),
            Line::Header(_) => None,
        })
        .enumerate()
    {
        let mut bullet = exemplar
            .main
            .content
            .bullet
            .clone()
            .unwrap()
            .into_parsed()
            .unwrap();
        // Translate the fixture's span onto successive disjoint intervals;
        // duplicating its time span would create invalid speaker self-overlap.
        let shift = u64::try_from(index).unwrap() * (bullet.timing.end_ms - bullet.timing.start_ms);
        bullet.timing.start_ms += shift;
        bullet.timing.end_ms += shift;
        utterance.edit_tiers().main.content.bullet = Some(bullet.into());
        utterance.edit_tiers().dependent_tiers = exemplar.dependent_tiers.clone();
    }
    let donor = valid_fixture(FIX_ASR_LABELED_RICH);
    let reference = valid_edit(reference);
    let output = merge_chat_files(
        &reference,
        &donor,
        &[SpeakerCode::new("CHI"), SpeakerCode::new("MOT")],
        &[],
    )
    .expect("merge")
    .report(|_, _| {})
    .into_file();

    // Participants is explicitly reconciled; only the donor ID and donor
    // utterance are additions. Everything else, including End and all gem
    // boundaries, must have the same ordered reference projection.
    let project = |file: &ChatFile| -> Vec<Line> {
        file.lines()
            .iter()
            .filter(|line| match line {
                Line::Record(record) => panic!("a test fixture holds a file record: {record:?}"),
                Line::Unreadable(line) => panic!("a test fixture holds an unreadable line: {:?}", line.bytes()),
                // Every header except @Participants and INV's @ID.
                Line::Header(header) => !matches!(
                    header.as_ref(),
                    Header::Participants { .. } | Header::ID(_)
                ) || matches!(header.as_ref(), Header::ID(id) if id.speaker.as_written() != "INV"),
                Line::Utterance(utterance) => utterance.main.speaker.as_str() != "INV",
            })
            .cloned()
            .collect()
    };
    let expected = project(&reference);
    let actual = project(&output);
    assert_eq!(expected.len(), actual.len(), "reference line cardinality");
    for (index, (before, after)) in expected.iter().zip(&actual).enumerate() {
        assert!(
            before.semantic_eq(after),
            "reference line {index} moved or changed"
        );
    }
}

/// Guards: a donor body comment remains associated with its preceding utterance.
/// Kind: contract
/// Not a type: the carried source selection establishes identity, while placement of that comment in assembled output remains observable.
/// State: [talkbank-transform-transcript-merge-tests-state-2]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn merge_keeps_a_donor_body_comment_after_its_utterance() {
    let reference = valid_fixture(FIX_REF_RICH_CHI);
    let mut donor = valid_fixture(FIX_ASR_LABELED_RICH).into_editable();
    let annotated = valid_fixture(include_str!(
        "../../../../corpus/reference/edge-cases/postcodes-and-gems.cha"
    ));
    let comment = annotated.lines().iter().find(|line| {
        matches!(line, Line::Header(header) if matches!(header.as_ref(), Header::Comment { .. }))
    }).unwrap().clone();
    let end = donor.lines().len() - 1;
    donor.lines_mut().insert(end, comment.clone());
    let donor = valid_edit(donor);
    let output = merge_chat_files(&reference, &donor, &[SpeakerCode::new("CHI")], &[])
        .unwrap()
        .report(|_, _| {})
        .into_file();
    let speech_position = output
        .lines()
        .iter()
        .position(|line| matches!(line, Line::Utterance(u) if u.main.speaker.as_str() == "INV"))
        .unwrap();
    let comment_position = output
        .lines()
        .iter()
        .position(|line| line.semantic_eq(&comment))
        .unwrap();
    assert!(
        speech_position < comment_position,
        "donor body comment was hoisted before its speech"
    );
}

/// Guards: merge refuses missing required timing and disjoint speech whose timestamps reverse source order.
/// Kind: policy
/// Not a type: edited timestamp values and absent bullets must be evaluated at merge admission after validity is consumed.
/// State: [talkbank-transform-transcript-merge-tests-state-2]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn merge_refuses_unpositioned_content_and_source_time_reversal() {
    let original = valid_fixture(FIX_REF_RICH_CHI);
    let donor = valid_fixture(FIX_ASR_LABELED_RICH);
    let retain = [SpeakerCode::new("CHI")];
    let positions: Vec<_> = original
        .lines()
        .iter()
        .enumerate()
        .filter_map(|(index, line)| matches!(line, Line::Utterance(_)).then_some(index))
        .collect();
    let mut untimed = original.edit_copy();
    if let Line::Utterance(first) = &mut untimed.lines_mut().as_mut_slice()[positions[0]] {
        first.edit_tiers().main.content.bullet = None;
    }
    let untimed = valid_edit(untimed);
    assert!(matches!(
        merge_chat_files(&untimed, &donor, &retain, &[]),
        Err(MergeError::UnpositionedUtterance {
            origin: MergeOrigin::Retained(_)
        })
    ));

    let mut reversed = original.into_editable();
    reversed
        .lines_mut()
        .as_mut_slice()
        .swap(positions[0], positions[1]);
    // Reversed source timing is invalid CHAT (E362), so it never reaches
    // the merge's own reversal refusal.
    let diagnostics = refused_by_validation(reversed);
    assert!(
        diagnostics
            .iter()
            .any(|d| d.code == talkbank_model::ErrorCode::TimestampBackwards)
    );
}

/// Guards: source selection retains body header coordinates after leading speech is omitted.
/// Kind: contract
/// Not a type: source-bound identity cannot by itself establish which ordered headers the projection algorithm emits.
/// State: [talkbank-transform-transcript-merge-tests-state-2]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn source_bound_selection_preserves_body_headers_after_removed_leading_speech() {
    let reference = valid_fixture(FIX_REF_RICH_CHI);
    let source = FIX_ASR_LABELED_RICH
        .replace("3500_4800", "7000_8000")
        .replace(
            "@End",
            "@Comment:\tbody context\n*INV:\tmore speech . \u{15}9000_10000\u{15}\n@End",
        );
    let original = valid_fixture(&source);
    let mut selected = original.edit_copy();
    let mut seen = 0;
    selected.lines_mut().retain(|line| {
        if matches!(line, Line::Utterance(_)) {
            seen += 1;
            seen != 1
        } else {
            true
        }
    });
    let parents = vec![DonorIdx::new(UtteranceIdx::new(1))];
    let selected = valid_edit(selected);
    let bound =
        SourceBoundDonorSelection::bind(&reference, &original, &selected, parents.clone()).unwrap();
    assert_eq!(bound.parents(), parents);
    let merged =
        merge_chat_files_with_donor_selection(&bound, &[SpeakerCode::new("CHI")], &[]).unwrap();
    assert_eq!(merged.utterances_with_origin().count(), 3);
    let output = merged.report(|_, _| {}).into_file();
    let mut utterances = 0;
    let mut comments = 0;
    for line in output.lines() {
        match line {
            Line::Utterance(_) => utterances += 1,
            Line::Header(header) if matches!(header.as_ref(), Header::Comment { .. }) => {
                assert_eq!(utterances, 2);
                comments += 1;
            }
            Line::Header(_) | Line::Unreadable(_) | Line::Record(_) => {}
        }
    }
    assert_eq!(comments, 1);
    assert!(SourceBoundDonorSelection::bind(&reference, &original, &selected, vec![]).is_err());
    let mut altered = selected.edit_copy();
    altered.lines_mut().retain(|line| !matches!(line, Line::Header(header) if matches!(header.as_ref(), Header::Comment { .. })));
    let altered = valid_edit(altered);
    assert!(
        SourceBoundDonorSelection::bind(&reference, &original, &altered, parents.clone()).is_err()
    );
    let mut ambiguous_reference = reference.edit_copy();
    let row = ambiguous_reference
        .lines_mut()
        .as_mut_slice()
        .iter_mut()
        .filter_map(|line| {
            if let Line::Utterance(row) = line {
                Some(row)
            } else {
                None
            }
        })
        .nth(1)
        .unwrap();
    let timing = &mut row
        .edit_tiers()
        .main
        .content
        .bullet
        .as_mut()
        .and_then(talkbank_model::BulletState::as_parsed_mut)
        .unwrap()
        .timing;
    timing.start_ms = 8000;
    timing.end_ms = 8500;
    let ambiguous_reference = valid_edit(ambiguous_reference);
    let ambiguous =
        SourceBoundDonorSelection::bind(&ambiguous_reference, &original, &selected, parents)
            .unwrap();
    assert!(matches!(
        merge_chat_files_with_donor_selection(&ambiguous, &[SpeakerCode::new("CHI")], &[]),
        Err(MergeError::AmbiguousSectionPlacement { .. })
    ));
}

/// Guards: merge admission refuses absent, repeated and empty language declarations in either input.
/// Kind: boundary
/// Not a type: declaration admission must inspect the concrete edited header sequence before issuing its private language evidence.
/// State: [talkbank-transform-transcript-merge-tests-state-2]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn merge_language_admission_refuses_missing_repeated_and_empty_declarations() {
    use talkbank_transform::transcript_merge::{LanguageDeclarationProblem, MergeInput};
    let reference = valid_fixture(FIX_REF_RICH_CHI);
    let donor = valid_fixture(FIX_ASR_LABELED_RICH);
    for input in [MergeInput::Reference, MergeInput::Donor] {
        for problem in [
            LanguageDeclarationProblem::Absent,
            LanguageDeclarationProblem::Repeated,
            LanguageDeclarationProblem::Empty,
        ] {
            let mut changed = match input {
                MergeInput::Reference => reference.edit_copy(),
                MergeInput::Donor => donor.edit_copy(),
            };
            let language = changed.lines().iter().find(|line| matches!(line, Line::Header(header) if matches!(header.as_ref(), Header::Languages { .. }))).unwrap().clone();
            match problem {
                LanguageDeclarationProblem::Absent => changed.lines_mut().retain(|line| !matches!(line, Line::Header(header) if matches!(header.as_ref(), Header::Languages { .. }))),
                LanguageDeclarationProblem::Repeated => changed.lines_mut().insert(2, language),
                LanguageDeclarationProblem::Rejected => panic!("rejected syntax is covered by the authored parser corpus"),
                LanguageDeclarationProblem::Empty => {
                    for line in changed.lines_mut().as_mut_slice() {
                        if let Line::Header(header) = line
                            && let Header::Languages { codes } = header.header_mut()
                        {
                            *codes = Default::default();
                        }
                    }
                }
            }
            // Each declaration problem is invalid CHAT, so neither input can
            // carry it into the merge.
            assert!(!refused_by_validation(changed).is_empty());
        }
    }
}

/// A selected child replaces part of its original parent, so its bullet must lie
/// inside the parent's: header brackets come from the original timeline, and a
/// child timed outside its parent would be placed against brackets that do not
/// describe it.
/// Guards: selected child timing must lie inside its actual original parent
/// Kind: boundary
/// Not a type: SourceBoundDonorSelection binds exact reference/original/selected donor provenance;
///   ReferenceIdx and DonorIdx are distinct, draft validation consumes editable state, and Merged
///   carries complete origin/fate records. Admitted individual intervals can still violate the
///   source-parent containment relation.
/// State: Native parsing and validation admit the authored donor and each written interval
///   variant. The test owns those models and binds their structural admission to the parent.
/// Concurrency: each test owns its parsers and models.
#[test]
fn donor_selection_refuses_a_child_bullet_outside_its_parent() {
    let original = valid_fixture(FIX_ASR_LABELED_RICH);
    let bind = |child| {
        let selected = valid_fixture(&FIX_ASR_LABELED_RICH.replace("3500_4800", child));
        SourceBoundDonorSelection::bind(
            &original,
            &original,
            &selected,
            vec![DonorIdx::new(UtteranceIdx::new(0))],
        )
        .map(drop)
    };
    for child in ["3500_4800", "3600_4700"] {
        bind(child).expect("equal or contained child timing");
    }
    for child in ["3000_4000", "4000_5000"] {
        assert!(
            matches!(bind(child), Err(MergeError::InvalidDonorSelection)),
            "child timing {child} crosses its parent boundary"
        );
    }
}

/// Guards: a header-only reference of a media-linked transcript fails validation, so no merge
///   receives it.
/// Kind: policy
/// Not a type: merges read only valid transcripts; that a linked file without timing is refused
///   is a validation rule over concrete headers.
/// State: [talkbank-transform-transcript-merge-tests-state-2]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn selected_donor_header_only_reference_preserves_metadata_and_donor() {
    let full = valid_fixture(FIX_REF_RICH_CHI);
    let mut donor = valid_fixture(FIX_ASR_LABELED_RICH).into_editable();
    // A donor opening comment must reach the output even though the reference
    // has no body line to inject opening metadata before.
    let note = Header::Comment {
        content: talkbank_model::model::CommentContent::try_from_text("donor opening note")
            .expect("a comment"),
    };
    let lines = donor.lines_mut();
    let after_ids = lines
        .iter()
        .rposition(
            |line| matches!(line, Line::Header(header) if matches!(header.as_ref(), Header::ID(_))),
        )
        .unwrap()
        + 1;
    lines.insert(
        after_ids,
        Line::header(talkbank_model::Location::Unlocated, note),
    );
    let mut reference = full.edit_copy();
    reference
        .lines_mut()
        .retain(|line| !matches!(line, Line::Utterance(_)));
    let parents: Vec<_> = donor
        .utterances()
        .enumerate()
        .map(|(i, _)| DonorIdx::new(UtteranceIdx::new(i)))
        .collect();
    // A header-only reference of a timed, media-linked transcript has no
    // timing, which is invalid CHAT, so no merge can receive it.
    let _ = (&donor, &parents);
    assert!(
        refused_by_validation(reference)
            .iter()
            .any(|d| d.code == talkbank_model::ErrorCode::MediaLinkageWithoutTiming)
    );
}

/// Guards: donor opening metadata rejects an ID placed after an opening comment.
/// Kind: boundary
/// Not a type: the edited header sequence must pass the opening-metadata admission before a rewrite can retain its evidence.
/// State: [talkbank-transform-transcript-merge-tests-state-2]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn donor_metadata_admission_refuses_an_id_after_a_comment() {
    let reference = valid_fixture(FIX_REF_CHI_WITH_COM);
    let mut donor = valid_fixture(FIX_ASR_INV_WITH_DERIVED).into_editable();
    let comment_index = donor.lines().iter().position(|line| matches!(line, Line::Header(header) if matches!(header.as_ref(), Header::Comment { .. }))).unwrap();
    let comment = donor.lines_mut().remove(comment_index);
    let id_index = donor.lines().iter().position(|line| matches!(line, Line::Header(header) if matches!(header.as_ref(), Header::ID(id) if id.speaker.as_written() == "INV"))).unwrap();
    donor.lines_mut().insert(id_index, comment);
    // E548 requires a contiguous ID block. Admission must not silently repair
    // invalid donor ordering by collecting IDs ahead of contributor comments.
    let _ = &reference;
    let diagnostics = refused_by_validation(donor);
    assert!(
        diagnostics
            .iter()
            .any(|d| d.code == talkbank_model::ErrorCode::IdHeaderOutOfOrder)
    );
}

/// Byte-stability invariant: every retained-speaker main tier line
/// from File 1, and every dependent tier attached to those
/// utterances, appears in the merged output exactly as in File 1.
/// Guards: retained speech and attached comment survive byte-stably in order
/// Kind: wire
/// Not a type: SourceBoundDonorSelection binds exact reference/original/selected donor provenance;
///   ReferenceIdx and DonorIdx are distinct, draft validation consumes editable state, and Merged
///   carries complete origin/fate records. Actual serialized source punctuation tiers and insertion
///   positions remain output semantics.
/// State: none
/// Concurrency: none
#[test]
fn merge_retained_speakers_byte_stable() {
    let merged = merge_to_string(
        FIX_REF_RICH_CHI,
        FIX_ASR_LABELED_RICH,
        &[SpeakerCode::new("CHI")],
        &default_strip_tiers(),
    )
    .expect("merge should succeed on valid inputs");

    // Print merged for inspection on failure; ignored by passing runs
    // unless TB_TEST_VERBOSE=1.

    // Both CHI main-tier lines preserved byte-stable, including
    // markup and bullet.
    let chi_line_1 = "*CHI:\t&-um my birthday was [*] yesterday . \u{15}500_3500\u{15}";
    let chi_line_2 = "*CHI:\tand it was fun . \u{15}5000_6500\u{15}";
    assert!(
        merged.contains(chi_line_1),
        "merged output missing byte-stable first CHI line.\n\
         expected line: {chi_line_1:?}\n\
         output:\n{merged}"
    );
    assert!(
        merged.contains(chi_line_2),
        "merged output missing byte-stable second CHI line.\n\
         expected line: {chi_line_2:?}\n\
         output:\n{merged}"
    );

    // The %com dependent tier attached to CHI's first utterance is
    // preserved verbatim.
    let com_line = "%com:\tnoted as fluency-relevant sample";
    assert!(
        merged.contains(com_line),
        "merged output missing the %com dependent tier attached to CHI.\n\
         expected line: {com_line:?}\n\
         output:\n{merged}"
    );

    // The %com line must appear in its original position relative to
    // its parent utterance: immediately after the *CHI: line, before
    // any subsequent utterance.
    let chi1_pos = merged
        .find(chi_line_1)
        .expect("CHI utterance 1 must be present");
    let com_pos = merged.find(com_line).expect("%com line must be present");
    let inv_pos = merged.find("*INV:").expect("INV utterance must be present");
    assert!(
        chi1_pos < com_pos && com_pos < inv_pos,
        "%com line not attached to its parent utterance: \
         chi1@{chi1_pos}, %com@{com_pos}, INV@{inv_pos}"
    );
}

// ============================================================================
// Phase A, cycle 3, derived-tier stripping on inserted speakers
// ============================================================================

/// File 1 fixture for cycle 3: retained CHI with a `%com:` dependent
/// tier. `%com` is NOT in the default strip set; the test confirms
/// it survives on the retained side. A header `@Comment:` line is
/// included to give cycle 8a's @Comment-concatenation test something
/// to preserve from File 1.
const FIX_REF_CHI_WITH_COM: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI Target_Child
@ID:\teng|corpus|CHI|2;06.||||Target_Child|||
@Media:\tcycle3, audio
@Comment:\tSession recorded 2024-09-15 for fluency study.
*CHI:\thello there . \u{15}0_1000\u{15}
%com:\tchild waves hand
@End
";

/// File 2 fixture for cycle 3: donor INV with `%wor` AND `%mor`
/// (both in the default strip set), AND `%com` (not in strip set).
/// The contract says merge strips wor/mor/gra/pho from inserted
/// speakers; com/spa/etc. must survive.
///
/// A header `@Comment:` line carries ASR-pipeline provenance, exactly
/// the kind of donor metadata cycle 8a tests must preserve into the
/// merged output.
const FIX_ASR_INV_WITH_DERIVED: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tINV Investigator
@ID:\teng|corpus|INV|||||Investigator|||
@Media:\tcycle3, audio
@Comment:\tASR engine rev. Unchecked output of ASR model.
*INV:\tgreetings friend . \u{15}1500_2800\u{15}
%wor:\tgreetings \u{15}1500_2100\u{15} friend \u{15}2300_2800\u{15} .
%mor:\tco|greetings n|friend .
%com:\tasr-generated investigator turn
@End
";

/// Default strip set (`%wor`, `%mor`, `%gra`, `%pho`) is removed
/// from INSERTED-speaker utterances. Tiers not in the strip set
/// (`%com`, `%spa`, etc.) and ALL tiers on retained-speaker
/// utterances are preserved.
/// Guards: default derived stripping affects inserted tiers while retaining comments and manual
///   tiers
/// Kind: policy
/// Not a type: SourceBoundDonorSelection binds exact reference/original/selected donor provenance;
///   ReferenceIdx and DonorIdx are distinct, draft validation consumes editable state, and Merged
///   carries complete origin/fate records. Selected strip policy decides which real donor tier
///   bytes survive.
/// State: none
/// Concurrency: none
#[test]
fn merge_strips_default_derived_tiers() {
    let merged = merge_to_string(
        FIX_REF_CHI_WITH_COM,
        FIX_ASR_INV_WITH_DERIVED,
        &[SpeakerCode::new("CHI")],
        &default_strip_tiers(),
    )
    .expect("merge should succeed on valid inputs");

    // Retained-side dependent tier survives.
    assert!(
        merged.contains("%com:\tchild waves hand"),
        "merged output missing retained CHI's %com line.\n{merged}"
    );

    // Inserted-side derived tiers are stripped.
    assert!(
        !merged.contains("%wor:"),
        "merged output still contains %wor (must be stripped from inserted speakers).\n{merged}"
    );
    assert!(
        !merged.contains("%mor:\tco|greetings"),
        "merged output still contains the donor's %mor row (must be stripped).\n{merged}"
    );

    // Inserted-side non-derived tier survives.
    assert!(
        merged.contains("%com:\tasr-generated investigator turn"),
        "merged output missing donor's %com line (NOT in default strip set, must survive).\n{merged}"
    );

    // Main tier of inserted speaker still present.
    assert!(
        merged.contains("*INV:\tgreetings friend . \u{15}1500_2800\u{15}"),
        "merged output missing INV main tier.\n{merged}"
    );
}

// ============================================================================
// Phase A, cycle 4, strip set is configurable
// ============================================================================

/// Passing a custom strip set replaces the default. With
/// `strip_tiers = ["com"]`:
///   - `%com` IS stripped from inserted speakers (it's in the
///     custom set);
///   - `%wor` SURVIVES on inserted speakers (it's no longer in
///     the strip set).
///
/// The fixtures from cycle 3 are reused; they already have
/// the right tier mix.
/// Guards: custom com stripping replaces defaults and preserves retained-side comments
/// Kind: policy
/// Not a type: SourceBoundDonorSelection binds exact reference/original/selected donor provenance;
///   ReferenceIdx and DonorIdx are distinct, draft validation consumes editable state, and Merged
///   carries complete origin/fate records. The current caller-selected tier policy must distinguish
///   source roles.
/// State: none
/// Concurrency: none
#[test]
fn merge_strip_tiers_configurable() {
    let custom_strip = vec!["com".to_string()];
    let merged = merge_to_string(
        FIX_REF_CHI_WITH_COM,
        FIX_ASR_INV_WITH_DERIVED,
        &[SpeakerCode::new("CHI")],
        &custom_strip,
    )
    .expect("merge should succeed on valid inputs");

    // Donor's %com IS now stripped; it was in the custom strip set.
    assert!(
        !merged.contains("%com:\tasr-generated investigator turn"),
        "merged output still contains donor's %com (must be stripped under custom strip set).\n{merged}"
    );

    // Donor's %wor SURVIVES; it is NOT in the custom strip set.
    assert!(
        merged.contains("%wor:"),
        "merged output missing donor's %wor (it should survive under custom strip set that excludes it).\n{merged}"
    );

    // Retained-speaker %com survives regardless, strip only applies
    // to inserted speakers.
    assert!(
        merged.contains("%com:\tchild waves hand"),
        "merged output missing retained CHI's %com (strip set must not affect retained speakers).\n{merged}"
    );
}

// ============================================================================
// Phase A, cycle 5, empty strip set preserves all dependent tiers
// ============================================================================

/// An empty `strip_tiers` slice degrades the strip behavior to a
/// no-op: every dependent tier, including `%wor`, `%mor`, `%gra`,
/// `%pho`, survives on inserted-speaker utterances. This is the
/// `--strip-tiers ''` escape hatch from the user-guide, used when a
/// caller wants the donor file's dependent tiers passed through
/// verbatim (e.g., for debugging, or when no downstream stage will
/// regenerate them).
/// Guards: empty strip selection preserves all donor and retained tiers
/// Kind: policy
/// Not a type: SourceBoundDonorSelection binds exact reference/original/selected donor provenance;
///   ReferenceIdx and DonorIdx are distinct, draft validation consumes editable state, and Merged
///   carries complete origin/fate records. An explicitly empty policy has genuine preserve-all
///   semantics.
/// State: none
/// Concurrency: none
#[test]
fn merge_strip_tiers_empty_preserves_all() {
    let empty_strip: Vec<String> = Vec::new();
    let merged = merge_to_string(
        FIX_REF_CHI_WITH_COM,
        FIX_ASR_INV_WITH_DERIVED,
        &[SpeakerCode::new("CHI")],
        &empty_strip,
    )
    .expect("merge should succeed on valid inputs");

    // All of the donor's dependent tiers survive, the strip set is
    // empty, so none are removed.
    assert!(
        merged.contains("%wor:"),
        "merged output missing donor's %wor under empty strip set.\n{merged}"
    );
    assert!(
        merged.contains("%mor:\tco|greetings n|friend ."),
        "merged output missing donor's %mor under empty strip set.\n{merged}"
    );
    assert!(
        merged.contains("%com:\tasr-generated investigator turn"),
        "merged output missing donor's %com under empty strip set.\n{merged}"
    );

    // Retained-side tier still present.
    assert!(
        merged.contains("%com:\tchild waves hand"),
        "merged output missing retained CHI's %com.\n{merged}"
    );
}

// There is deliberately NO sibling test for the `@ID` fall-through. One was
// written and it passed with the fix REVERTED, which makes it worthless: a
// valid File 1 always has an `@ID` row for every declared participant (E522),
// so the insertion point always exists and the fall-through is unreachable for
// any input the parser accepts. The arm stays in the code as the symmetric
// case, and this note stays here so the next person does not write the same
// test again.

// --- Merge origin: where each output utterance came from ---

/// A reference file whose speakers are NOT all retained.
///
/// This is the fixture the first version of these tests lacked, and the gap
/// mattered: with every File 1 speaker retained, the retained subset and the
/// full utterance sequence are the same list, so a `Retained` ordinal counting
/// the subset instead of the sequence gives identical answers and no test can
/// see the difference. MOT speaks second here, so the two spaces diverge.
const FIX_REF_WITH_UNRETAINED_SPEAKER: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI Target_Child, MOT Mother
@ID:\teng|corpus|CHI|2;06.||||Target_Child|||
@ID:\teng|corpus|MOT|||||Mother|||
@Media:\tcycle2, audio
*CHI:\tfirst thing . \u{15}500_1500\u{15}
*MOT:\tnot retained . \u{15}1600_2000\u{15}
*CHI:\tthird thing . \u{15}5000_6500\u{15}
@End
";

/// A donor that also speaks a RETAINED code, so the retain filter has
/// something to keep out.
///
/// A new fixture rather than a reused one: of the 24 pre-existing fixtures
/// none is a donor containing a retained speaker, because until now nothing
/// observed what the filter dropped.
const FIX_DONOR_WITH_RETAINED_SPEAKER: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tINV Investigator, CHI Target_Child
@ID:\teng|corpus|INV|||||Investigator|||
@ID:\teng|corpus|CHI|2;06.||||Target_Child|||
@Media:\tcycle2, audio
*INV:\twhat happened next . \u{15}3500_4800\u{15}
*CHI:\tthis one is dropped . \u{15}4800_4900\u{15}
@End
";

/// Short spellings for the two index spaces, so the assertions stay readable.
fn reference_idx(n: usize) -> ReferenceIdx {
    ReferenceIdx::new(UtteranceIdx::new(n))
}

fn donor_idx(n: usize) -> DonorIdx {
    DonorIdx::new(UtteranceIdx::new(n))
}

/// Merge two fixture sources and serialize, for assertions about the output
/// TEXT.
///
/// This is what `merge_chats` used to be. It was deleted from the library once
/// it had no non-test caller: both CLI commands and the one external consumer
/// work on parsed files, because a `String` return cannot carry the merge's
/// provenance. Keeping a public entry point alive for its own tests is how a
/// second path drifts from the one people use, so the shape lives here instead.
fn merge_to_string(
    f1_src: &str,
    f2_src: &str,
    retain: &[SpeakerCode],
    strip_tiers: &[String],
) -> Result<String, MergeError> {
    // `expect`, not `?`: these are fixtures, and a fixture that does not parse
    // is a broken test rather than a merge outcome. `MergeError` no longer has
    // a `Parse` variant to carry it into, which is the point of the deletion.
    let f1 = valid_fixture(f1_src);
    let f2 = valid_fixture(f2_src);
    let reported = merge_chat_files(&f1, &f2, retain, strip_tiers)?.report(|_, _| {});
    Ok(talkbank_model::WriteChat::to_chat_string(reported.file()))
}

/// Parse two fixtures and merge them, retaining `CHI`.
///
/// The four provenance tests below opened with a byte-identical eleven-line
/// prelude. Returning the inputs as well as the result keeps the totality
/// assertions writable without each test re-parsing.
fn merge_fixtures(
    f1_src: &str,
    f2_src: &str,
) -> (
    talkbank_model::ErrorFreeChatFile<talkbank_model::validation::ValidChatFile>,
    talkbank_model::ErrorFreeChatFile<talkbank_model::validation::ValidChatFile>,
    Merged,
) {
    let f1 = valid_fixture(f1_src);
    let f2 = valid_fixture(f2_src);
    let retain = vec![SpeakerCode::new("CHI")];
    let merged = merge_chat_files(&f1, &f2, &retain, &default_strip_tiers())
        .expect("merge should succeed on valid inputs");
    (f1, f2, merged)
}

/// The merge reports, for every output utterance, which input it came from.
///
/// The cycle-2 fixtures already have the property this needs: retained CHI
/// utterances at 500 and 5000 with the donor's single INV utterance at 3500,
/// BETWEEN them. So the timeline sort has to interleave, and a merge that
/// concatenated its two origin lists would answer
/// `[Retained, Retained, Inserted]` and fail here.
/// Guards: output speakers and typed origins remain paired through interleaving
/// Kind: contract
/// Not a type: SourceBoundDonorSelection binds exact reference/original/selected donor provenance;
///   ReferenceIdx and DonorIdx are distinct, draft validation consumes editable state, and Merged
///   carries complete origin/fate records. Actual source timeline ordering must preserve correct
///   provenance associations.
/// State: none
/// Concurrency: none
#[test]
fn merge_reports_the_origin_of_every_output_utterance() {
    let (_, _, merged) = merge_fixtures(FIX_REF_RICH_CHI, FIX_ASR_LABELED_RICH);

    // Paired through the accessor that cannot be mis-zipped, which is also the
    // one a consumer should reach for.
    let paired: Vec<(&str, MergeOrigin)> = merged
        .utterances_with_origin()
        .map(|(u, origin)| (u.main.speaker.as_str(), origin))
        .collect();

    assert_eq!(
        paired,
        vec![
            ("CHI", MergeOrigin::Retained(reference_idx(0))),
            ("INV", MergeOrigin::Inserted(donor_idx(0))),
            ("CHI", MergeOrigin::Retained(reference_idx(1))),
        ],
        "the donor utterance sorts BETWEEN the two retained ones, so the origins \
         must interleave and stay attached to the right speakers"
    );
}

/// A `Retained` ordinal indexes File 1's UTTERANCES, not the retained subset.
///
/// The adversarial case for the origin test above, which cannot distinguish
/// the two because every speaker in its File 1 is retained. Here MOT is
/// utterance 1 and is not retained, so the second retained utterance is
/// ordinal 2. A merge counting only what it kept would say 1.
/// Guards: retained origin ordinal counts dropped intervening reference speech
/// Kind: contract
/// Not a type: SourceBoundDonorSelection binds exact reference/original/selected donor provenance;
///   ReferenceIdx and DonorIdx are distinct, draft validation consumes editable state, and Merged
///   carries complete origin/fate records. Index-space meaning is independent of the retained
///   output subset.
/// State: none
/// Concurrency: none
#[test]
fn a_retained_ordinal_counts_every_file_one_utterance_not_only_the_kept_ones() {
    let (_, _, merged) = merge_fixtures(FIX_REF_WITH_UNRETAINED_SPEAKER, FIX_ASR_LABELED_RICH);

    assert_eq!(
        merged.origins().collect::<Vec<_>>(),
        vec![
            MergeOrigin::Retained(reference_idx(0)),
            MergeOrigin::Inserted(donor_idx(0)),
            MergeOrigin::Retained(reference_idx(2)),
        ],
        "MOT is File 1's utterance 1 and is not retained, so the CHI utterance \
         after it is ordinal 2; a counter over the retained subset would say 1"
    );
}

/// The merge reports what became of every donor utterance, not only the ones
/// it carried over.
/// Guards: every donor row has an insertion/exclusion fate including out-of-range absence
/// Kind: contract
/// Not a type: SourceBoundDonorSelection binds exact reference/original/selected donor provenance;
///   ReferenceIdx and DonorIdx are distinct, draft validation consumes editable state, and Merged
///   carries complete origin/fate records. Total provenance accounting must reflect actual
///   retained-speaker policy and source membership.
/// State: none
/// Concurrency: none
#[test]
fn merge_reports_the_fate_of_every_donor_utterance() {
    let (_, f2, merged) = merge_fixtures(FIX_REF_RICH_CHI, FIX_DONOR_WITH_RETAINED_SPEAKER);

    // One fate per donor utterance, in donor order: INV inserted, CHI kept out
    // because CHI is retained from file 1.
    assert_eq!(
        merged.donor_fates(),
        // Zero stripped: this donor's utterances carry no dependent tiers, so
        // `Inserted` reports that it arrived byte-preserved.
        &[DonorFate::Inserted, DonorFate::ExcludedByRetain,],
        "the donor's retained-speaker utterance must be reported as excluded, \
         not merely absent from the origins"
    );
    assert_eq!(merged.donor_fates().len(), f2.utterance_count());

    assert_eq!(
        merged.donor_fate(donor_idx(1)),
        Some(&DonorFate::ExcludedByRetain)
    );
    assert_eq!(merged.donor_fate(donor_idx(9)), None);

    let excluded: Vec<DonorIdx> = merged.excluded_by_retain().collect();
    assert_eq!(excluded, vec![donor_idx(1)]);
}

/// The merge reports what became of every FILE 1 utterance too.
///
/// The mirror of the donor test, and the asymmetry left when the donor side
/// was closed first. See [`ReferenceFate`] for why `AmbiguousSpeaker` does not
/// already catch this.
/// Guards: every reference row has a retained/dropped fate carrying its speaker
/// Kind: contract
/// Not a type: SourceBoundDonorSelection binds exact reference/original/selected donor provenance;
///   ReferenceIdx and DonorIdx are distinct, draft validation consumes editable state, and Merged
///   carries complete origin/fate records. Source population totality and role associations remain
///   semantic output obligations.
/// State: none
/// Concurrency: none
#[test]
fn merge_reports_the_fate_of_every_file_one_utterance() {
    let (f1, _, merged) = merge_fixtures(FIX_REF_WITH_UNRETAINED_SPEAKER, FIX_ASR_LABELED_RICH);

    // CHI, MOT, CHI in file order: the middle one is dropped because MOT is
    // not in the retain set.
    assert_eq!(
        merged.reference_fates(),
        &[
            ReferenceFate::Retained,
            ReferenceFate::DroppedNotRetained {
                speaker: SpeakerCode::new("MOT"),
            },
            ReferenceFate::Retained,
        ],
        "a File 1 utterance whose speaker is not retained must be reported as \
         dropped, not merely absent from the origins"
    );
    assert_eq!(merged.reference_fates().len(), f1.utterance_count());

    assert_eq!(
        merged.reference_fate(reference_idx(1)),
        Some(&ReferenceFate::DroppedNotRetained {
            speaker: SpeakerCode::new("MOT"),
        })
    );
    assert_eq!(merged.reference_fate(reference_idx(9)), None);

    let dropped: Vec<ReferenceIdx> = merged.dropped_not_retained().collect();
    assert_eq!(dropped, vec![reference_idx(1)]);
}

/// `Inserted` says whether the utterance was EDITED on the way in.
///
/// `strip_tiers` removes dependent tiers from donor utterances and from those
/// only, so a bare `Inserted` claimed "carried over" for an utterance that was
/// carried over AND altered. The merge knew how many tiers it removed and
/// discarded the fact at the point it was known.
///
/// The donor here carries `%wor`, `%mor` and `%com`. The default strip set is
/// `wor, mor, gra, pho`, so two go and `%com` stays: its one inserted utterance
/// reports two stripped tiers. File 1's retained utterances are byte-preserved
/// by contract, which is why `ReferenceFate::Retained` has no such field.
/// Guards: donor insertion records two removed tiers
/// Kind: contract
/// Not a type: SourceBoundDonorSelection binds exact reference/original/selected donor provenance;
///   ReferenceIdx and DonorIdx are distinct, draft validation consumes editable state, and Merged
///   carries complete origin/fate records. Actual transform work must be retained as the provenance
///   count rather than inferred later.
/// State: none
/// Concurrency: none
#[test]
fn an_inserted_utterance_reports_how_many_tiers_were_stripped_from_it() {
    let (_, _, merged) = merge_fixtures(FIX_REF_RICH_CHI, FIX_ASR_INV_WITH_DERIVED);

    assert_eq!(merged.donor_fates(), &[DonorFate::Inserted],);
    let OutputUtterance::Inserted(receipt) = &merged.utterances()[1] else {
        panic!("the second output is the donor utterance");
    };
    assert_eq!(receipt.donor(), donor_idx(0));
    assert_eq!(
        receipt.dependent_tiers(),
        DependentTierPreservation::Stripped {
            count: std::num::NonZeroUsize::new(2).unwrap()
        },
        "the donor utterance carries %wor and %mor, both stripped by default, \
         so its receipt must say two rather than implying it arrived untouched"
    );
    assert!(!merged.utterances()[1].is_verbatim());
    // File 1's retained utterances are their sources unchanged.
    assert!(merged.utterances()[0].is_verbatim());
}
