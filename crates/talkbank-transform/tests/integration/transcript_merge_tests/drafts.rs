//! Draft timing repair, input obligations, and media settlement.

use super::*;

/// A bullet with no source location, for a draft edit.
fn bullet(start_ms: u64, end_ms: u64) -> talkbank_model::model::Bullet {
    talkbank_model::model::Bullet::new(talkbank_model::Location::Unlocated, start_ms, end_ms)
}

/// Draft typestate: the merge the validator refuses for backward starts is
/// available as a `MergeDraft` that cannot validate as assembled, admits only
/// end-of-line bullet edits, keeps its origins and utterance count, and
/// validates once its timing is repaired.
/// Guards: draft bullet repair retains origins, assembled timing and edit history.
///   A refused edit leaves the untimed utterance's parser provenance intact.
/// Kind: contract
/// Not a type: `repair_terminal_bullet` derives the edited output from the
///   finding, so a repair of an utterance the finding does not name cannot be
///   written. The authored intervals decide whether a claim holds and whether
///   an edit restores assembled timing. The untimed line carries real parser
///   evidence which edit admission must preserve on refusal.
/// State: none
/// Concurrency: none
#[test]
fn a_refused_merge_draft_admits_only_bullet_repair_before_validation() {
    use talkbank_transform::transcript_merge::{
        BulletEdit, BulletEditError, BulletEditReason, FindingTurn, RelativeOrderConstraint,
        StoredReason, TerminalBulletOutcome, TerminalEdit,
    };
    let replaced = |edit: &BulletEdit<Widened>| match edit.outcome() {
        TerminalBulletOutcome::Replaced(timing) => timing,
        TerminalBulletOutcome::Withdrawn => panic!("no bullet is withdrawn here"),
    };
    let parse = |text: &str| valid_fixture(text);
    let untimed = FIX_REF_RICH_CHI.replace(" \u{15}500_3500\u{15}", "");
    let donor = parse(FIX_ASR_LABELED_RICH);
    let r = ReferenceIdx::new(UtteranceIdx::new(0));
    let d = DonorIdx::new(UtteranceIdx::new(0));
    let after = RelativeOrderConstraint::DonorBefore {
        reference: r,
        donor: d,
    };
    let retain = [SpeakerCode::new("CHI")];
    for text in [
        FIX_REF_RICH_CHI.replace("500_3500", "0_4800"),
        untimed.replace("5000_6500", "0_6500"),
    ] {
        let reference = parse(&text);
        let bound = select(&reference, &donor, &[d])
            .with_relative_order(vec![after])
            .unwrap();
        let mut draft =
            merge_chat_files_with_donor_selection_draft::<Widened>(&bound, &retain, &[]).unwrap();
        assert!(matches!(
            draft.clone().validate(),
            Err(MergeError::InvalidOutput(_))
        ));
        let origins = draft.origins().collect::<Vec<_>>();
        let count = output_idx(draft.utterances_with_origin().count());
        assert_eq!(
            draft.set_terminal_bullet(count, bullet(1, 2), Widened),
            Err(BulletEditError::NoSuchUtterance { output: count })
        );
        let untimed = draft
            .utterances_with_origin()
            .enumerate()
            .find(|(_, (utterance, _))| utterance.main.content.bullet.is_none())
            .map(|(index, (utterance, _))| (index, utterance.parse_health()));
        if let Some((index, health)) = untimed {
            let untimed_output = output_idx(index);
            assert_eq!(
                draft.set_terminal_bullet(untimed_output, bullet(1, 2), Widened),
                Err(BulletEditError::NoTerminalBullet {
                    output: untimed_output
                })
            );
            let utterance = draft.file().utterances().nth(index).unwrap();
            assert_eq!(utterance.parse_health(), health);
        }
        // Repair: move each backward start to its previous start, citing the
        // finding the draft itself reports.
        let findings: Vec<_> = draft.file().speaker_timing_findings().collect();
        let repaired = findings.len();
        for finding in &findings {
            let start = finding.previous().timing().start_ms;
            draft
                .repair_terminal_bullet(
                    finding,
                    FindingTurn::Current,
                    TerminalEdit::Replace(bullet(start, start + 1)),
                )
                .unwrap();
        }
        // A finding already repaired no longer holds, so citing it again is refused.
        let stale = &findings[0];
        assert_eq!(
            draft.repair_terminal_bullet(stale, FindingTurn::Current, TerminalEdit::Withdraw),
            Err(BulletEditError::RepairNotHeld {
                output: OutputIdx::new(stale.current().idx())
            })
        );
        // The draft records every edit itself, in the utterance's own receipt
        // (so one per utterance, in output order, by construction).
        let edits: Vec<(OutputIdx, BulletEdit<Widened>)> = draft
            .bullet_edits()
            .map(|(output, edit)| (output, edit.clone()))
            .collect();
        assert_eq!(edits.len(), repaired);
        assert!(edits.iter().all(|(_, edit)| {
            edit.assembled() != replaced(edit)
                && replaced(edit).end_ms == replaced(edit).start_ms + 1
                && edit.reasons().iter().all(|reason| {
                    reason.stored_name() == StoredReason::Repairs("backward_document_start")
                })
        }));
        // Editing again keeps the assembled timing and adds the new reason;
        // restoring the assembled timing removes the record.
        let (first, first_edit) = edits[0].clone();
        let again = replaced(&first_edit);
        draft
            .set_terminal_bullet(first, bullet(again.start_ms, again.end_ms + 5), Widened)
            .unwrap();
        let reedited = draft.utterances()[first.utterance().raw()]
            .bullet_edit()
            .unwrap();
        assert_eq!(reedited.assembled(), first_edit.assembled());
        assert_eq!(
            reedited
                .reasons()
                .iter()
                .map(BulletEditReason::stored_name)
                .collect::<Vec<_>>(),
            [
                StoredReason::Repairs("backward_document_start"),
                StoredReason::Caller("widened")
            ]
        );
        let assembled = first_edit.assembled();
        draft
            .set_terminal_bullet(first, bullet(assembled.start_ms, assembled.end_ms), Widened)
            .unwrap();
        assert!(draft.utterances()[first.utterance().raw()].is_verbatim());
        let BulletEditReason::Repairs(original) = first_edit.reasons().first() else {
            panic!("the first edit was a repair");
        };
        draft
            .repair_terminal_bullet(
                original,
                FindingTurn::Current,
                TerminalEdit::Replace(bullet(again.start_ms, again.end_ms)),
            )
            .unwrap();
        assert_eq!(
            (
                draft.origins().collect::<Vec<_>>(),
                draft.utterances_with_origin().count()
            ),
            (origins.clone(), count.utterance().raw())
        );
        let merged = draft.validate().unwrap();
        assert_eq!(merged.origins().collect::<Vec<_>>(), origins);
        assert_eq!(
            merged
                .bullet_edits()
                .map(|(output, edit)| (output, edit.clone()))
                .collect::<Vec<_>>(),
            edits
        );
    }
}

/// Guards: an E704 overlap is repaired by shortening the earlier turn and,
///   when that cannot reach the bound, moving the later turn's start, both
///   edits citing the finding as first observed; when the first edit reaches
///   the bound, citing the finding again is refused.
/// Kind: contract
/// Not a type: `FindingKey` makes "the same finding" one comparison at both
///   checks, but whether a finding still holds after an edit is a fact of the
///   edited draft's timings, known only by walking it.
/// State: none
/// Concurrency: none
#[test]
fn an_overlap_repair_may_edit_both_turns_citing_the_first_observed_finding() {
    use talkbank_model::validation::{
        TimingRuleKind, same_speaker_end_ceiling, same_speaker_start_floor,
    };
    use talkbank_transform::transcript_merge::{
        BulletEditError, BulletEditReason, FindingTurn, StoredReason, TerminalEdit,
    };
    let reference = valid_fixture(FIX_REF_RICH_CHI);
    let donor = valid_fixture(FIX_ASR_LABELED_RICH);
    let d = DonorIdx::new(UtteranceIdx::new(0));
    let bound = select(&reference, &donor, &[d]);
    let mut draft = merge_chat_files_with_donor_selection_draft::<Widened>(
        &bound,
        &[SpeakerCode::new("CHI")],
        &[],
    )
    .unwrap();
    // CHI 500_3500, INV 3500_4800, CHI 5000_6500. Widening the first CHI turn
    // to 6000 runs it 1000 ms into the second: E704 between outputs 0 and 2.
    let (earlier, later) = (output_idx(0), output_idx(2));
    draft
        .set_terminal_bullet(earlier, bullet(500, 6000), Widened)
        .unwrap();
    let overlap = |draft: &talkbank_transform::transcript_merge::MergeDraft<Widened>| {
        draft
            .file()
            .speaker_timing_findings()
            .find(|finding| finding.key().kind() == TimingRuleKind::ExcessOverlap)
    };
    let observed = overlap(&draft).unwrap();
    assert_eq!(
        (observed.key().previous(), observed.key().current()),
        (earlier.utterance(), later.utterance())
    );
    let ceiling = same_speaker_end_ceiling(&observed.current().timing()).milliseconds();

    // One edit reaches the bound: the finding is gone, so citing it again is
    // refused.
    let mut once = draft.clone();
    once.repair_terminal_bullet(
        &observed,
        FindingTurn::Previous,
        TerminalEdit::Replace(bullet(500, ceiling)),
    )
    .unwrap();
    assert_eq!(
        once.repair_terminal_bullet(&observed, FindingTurn::Current, TerminalEdit::Withdraw),
        Err(BulletEditError::RepairNotHeld { output: later })
    );
    assert!(once.validate().is_ok());

    // The earlier turn cannot be shortened that far (here it keeps 5800), so
    // the first edit leaves the finding held with a smaller overlap: a
    // different value with the same key. The second edit cites the finding as
    // first observed and moves the later start to the floor.
    draft
        .repair_terminal_bullet(
            &observed,
            FindingTurn::Previous,
            TerminalEdit::Replace(bullet(500, 5800)),
        )
        .unwrap();
    let held = overlap(&draft).unwrap();
    assert_ne!(held, observed);
    assert_eq!(held.key(), observed.key());
    let floor = same_speaker_start_floor(&held.previous().timing()).milliseconds();
    draft
        .repair_terminal_bullet(
            &observed,
            FindingTurn::Current,
            TerminalEdit::Replace(bullet(floor, 6500)),
        )
        .unwrap();
    let merged = draft.validate().unwrap();
    let reasons = |output: OutputIdx| {
        merged.utterances()[output.utterance().raw()]
            .bullet_edit()
            .unwrap()
            .reasons()
            .iter()
            .map(BulletEditReason::stored_name)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        reasons(earlier),
        [
            StoredReason::Caller("widened"),
            StoredReason::Repairs("excess_overlap")
        ]
    );
    assert_eq!(reasons(later), [StoredReason::Repairs("excess_overlap")]);
}

/// A lab transcript declaring linked video, with no bullets: E544 on its own.
const FIX_LAB_UNTIMED_VIDEO: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI Target_Child
@ID:\teng|corpus|CHI|2;06.||||Target_Child|||
@Media:\tlab, video
*CHI:\tmy birthday was yesterday .
@End
";

/// The donor (an ASR projection) that brings the timing.
const FIX_ASR_TIMED_VIDEO: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tINV Investigator
@ID:\teng|corpus|INV|||||Investigator|||
@Media:\tlab, video
*INV:\tthat sounds wonderful . \u{15}3500_4800\u{15}
@End
";

/// The codes of `diagnostics`, in order.
fn codes(diagnostics: &[talkbank_model::ParseError]) -> Vec<talkbank_model::ErrorCode> {
    diagnostics
        .iter()
        .map(|diagnostic| diagnostic.code)
        .collect()
}

/// Guards: of two failed repairs, merge refusal names the earlier finding in
///   file order and carries the updated timing that still violates the rule.
///   A completed rejection reused as a merge input restores the same file order.
/// Kind: contract
/// Not a type: the typed findings bind the compared turns and rule. Edits to
///   the authored intervals decide whether a claim still fails, and the earlier
///   overlap appears after the later inversion in validation's diagnostic order.
/// State: none
/// Concurrency: none
#[test]
fn failed_repairs_name_the_earliest_finding_in_file_order() {
    use talkbank_model::model::TranscriptName;
    use talkbank_model::validation::{ClassifiedFailure, TimingRuleKind};
    use talkbank_model::{NullErrorSink, RuleSelection};
    use talkbank_transform::transcript_merge::{FindingTurn, TerminalEdit};

    let reference = valid_fixture(FIX_REF_RICH_CHI);
    let donor = valid_fixture(&FIX_ASR_LABELED_RICH.replace("3500_4800", "5500_6800"));
    let bound = select(&reference, &donor, &[donor_idx(0)]);
    let mut draft = merge_chat_files_with_donor_selection_draft::<Widened>(
        &bound,
        &[SpeakerCode::new("CHI")],
        &[],
    )
    .unwrap();
    // The two CHI turns now overlap at output 1. The INV turn at output 2
    // starts before output 1 and has the first timing diagnostic.
    draft
        .set_terminal_bullet(output_idx(0), bullet(500, 6000), Widened)
        .unwrap();
    draft
        .set_terminal_bullet(output_idx(2), bullet(3500, 4800), Widened)
        .unwrap();
    let findings: Vec<_> = draft.file().speaker_timing_findings().collect();
    let [overlap, inversion] = findings.as_slice() else {
        panic!("the draft must hold an overlap and a document inversion");
    };
    assert_eq!(overlap.rule().kind(), TimingRuleKind::ExcessOverlap);
    assert_eq!(
        inversion.rule().kind(),
        TimingRuleKind::BackwardDocumentStart
    );
    let rejected = draft
        .file()
        .clone()
        .validate_construction(
            RuleSelection::new(),
            &NullErrorSink,
            TranscriptName::Anonymous,
        )
        .expect_err("standalone validation reports both timing violations");
    let ClassifiedFailure::Invalid(invalid) = rejected.classify() else {
        panic!("both violations must come from a complete validation");
    };
    let deferred = invalid
        .into_deferred_timing(&NullErrorSink)
        .expect("the successor can repair both timing violations");
    assert_eq!(deferred.deferred_timing().speaker_timing(), findings);
    for finding in &findings {
        let interval = finding.current().timing();
        draft
            .repair_terminal_bullet(
                finding,
                FindingTurn::Current,
                TerminalEdit::Replace(bullet(interval.start_ms, interval.end_ms + 1)),
            )
            .unwrap();
    }
    let Err(MergeError::UnrepairedTimingFinding { output, finding }) = draft.validate() else {
        panic!("expected a repair refusal");
    };
    assert_eq!(output, output_idx(1));
    assert_eq!(finding.rule().kind(), TimingRuleKind::ExcessOverlap);
    assert_eq!(finding.current().timing().end_ms, 6501);
}

/// Guards: an input refused standalone only for an untimed linked `@Media`
///   (E544) is admitted with that declaration as an obligation, merges, and
///   validates only after `settle_media` links the draft's `@Media` from
///   the draft's own timing, recording linkage before, after and evidence;
///   an untimed draft cannot settle; an input with any other invalidity is
///   still refused, for exactly its other findings.
/// Kind: contract
/// Not a type: the obligation's discharge is a typed transition, but whether
///   the draft has timing evidence, and that deferral refuses exactly the
///   non-timing findings, are facts of the authored inputs' validation.
/// State: none
/// Concurrency: none
#[test]
fn an_untimed_linked_lab_reference_merges_once_the_draft_settles_its_media() {
    use talkbank_model::ErrorCode;
    use talkbank_parser_tests::test_error::deferred_timing_fixture;
    use talkbank_transform::media_timing::MediaLinkage;
    use talkbank_transform::transcript_merge::{
        MediaSettleError, MergeInput, NoCallerReason, RelativeOrderConstraint,
        UndischargedObligation,
    };
    let (lab, standalone) = deferred_timing_fixture(FIX_LAB_UNTIMED_VIDEO);
    assert_eq!(codes(&standalone), [ErrorCode::MediaLinkageWithoutTiming]);
    let lab = lab.unwrap();

    // Any other invalidity still refuses the input, for its other findings.
    let (refused, standalone) =
        deferred_timing_fixture(&FIX_LAB_UNTIMED_VIDEO.replace("*CHI:\tmy", "*MOT:\tmy"));
    let mut other = codes(&standalone);
    other.retain(|code| *code != ErrorCode::MediaLinkageWithoutTiming);
    assert!(!other.is_empty());
    assert_eq!(codes(refused.unwrap_err().diagnostics()), other);

    let retain = [SpeakerCode::new("CHI")];
    let (r, d) = (reference_idx(0), donor_idx(0));
    let order = vec![RelativeOrderConstraint::ReferenceBefore {
        reference: r,
        donor: d,
    }];
    let donor = admit_deferring(FIX_ASR_TIMED_VIDEO).unwrap();
    let bound = SourceBoundDonorSelection::bind(&lab, &donor, &donor, vec![d])
        .unwrap()
        .with_relative_order(order.clone())
        .unwrap();
    // The strict entry point validates at once, so the obligation refuses it.
    assert!(matches!(
        merge_chat_files_with_donor_selection(&bound, &retain, &[]),
        Err(MergeError::UndischargedObligations { .. })
    ));
    let mut draft =
        merge_chat_files_with_donor_selection_draft::<NoCallerReason>(&bound, &retain, &[])
            .unwrap();
    let pending = draft.pending_media_obligations().to_vec();
    assert_eq!(
        pending.iter().map(|o| o.input()).collect::<Vec<_>>(),
        [MergeInput::Reference]
    );
    match draft.clone().validate() {
        Err(MergeError::UndischargedObligations { obligations }) => assert_eq!(
            obligations.as_slice(),
            [UndischargedObligation::Media(pending[0].clone())]
        ),
        other => panic!("expected the media obligation, got {other:?}"),
    }

    // The draft carries the donor's bullet and the declaration stays linked.
    let linked = draft.settle_media().expect("settle the linked draft");
    let merged = draft.validate().unwrap();
    let receipt = merged
        .media_settlement()
        .expect("retained settlement receipt");
    assert_eq!(receipt.outcome(), linked);
    assert_eq!(
        (receipt.before(), receipt.after()),
        (MediaLinkage::Linked, MediaLinkage::Linked)
    );
    assert_eq!(settled_evidence(receipt), (3500, 4800));
    assert_eq!(receipt.discharged(), pending);

    // A draft with no timing at all cannot settle: nothing links the
    // declaration, so the obligation stands and validation refuses it.
    let untimed_donor = valid_fixture(
        &FIX_ASR_TIMED_VIDEO
            .replace("@Media:\tlab, video\n", "")
            .replace(" \u{15}3500_4800\u{15}", ""),
    );
    let bound = SourceBoundDonorSelection::bind(&lab, &untimed_donor, &untimed_donor, vec![d])
        .unwrap()
        .with_relative_order(order)
        .unwrap();
    let mut draft =
        merge_chat_files_with_donor_selection_draft::<NoCallerReason>(&bound, &retain, &[])
            .unwrap();
    assert_eq!(
        draft.settle_media().err(),
        Some(MediaSettleError::UntimedLinkedInput {
            input: MergeInput::Reference
        })
    );
    assert_eq!(draft.pending_media_obligations(), pending);
    assert!(matches!(
        draft.validate(),
        Err(MergeError::UndischargedObligations { .. })
    ));
}

/// A lab transcript declaring `unlinked` video, with no bullets: valid on
/// its own, since nothing is timed.
const FIX_LAB_UNLINKED_VIDEO: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI Target_Child
@ID:\teng|corpus|CHI|2;06.||||Target_Child|||
@Media:\tlab, video, unlinked
*CHI:\tmy birthday was yesterday .
@End
";

/// Admit `text` by the deferring route, as a merge consumer admits every
/// input: parse, then `ChatFile::validate_construction_deferring_timing`.
#[allow(clippy::expect_used)] // Fixture parse of authored, error-free input.
fn admit_deferring(
    text: &str,
) -> Result<
    talkbank_model::validation::DeferredTimingChatFile,
    talkbank_model::validation::ValidationFailure,
> {
    use talkbank_parser_tests::test_error::ParseProductTestExt;
    talkbank_parser::TreeSitterParser::new()
        .expect("native parser")
        .parse_chat_file(text)
        .expect_error_free()
        .into_document()
        .validate_construction_deferring_timing(
            talkbank_model::RuleSelection::new(),
            &talkbank_model::NullErrorSink,
            talkbank_model::model::TranscriptName::Anonymous,
        )
}

/// The status of `file`'s one `@Media` declaration.
fn media_status(file: &ChatFile) -> Option<talkbank_model::model::MediaStatus> {
    let mut statuses = file.media_headers().map(|media| media.status.clone());
    let status = statuses.next().expect("one @Media declaration");
    assert!(statuses.next().is_none(), "exactly one @Media declaration");
    status
}

/// The evidence a settlement that linked the draft's `@Media` recorded, as
/// (start, end) milliseconds.
fn settled_evidence(
    settlement: &talkbank_transform::transcript_merge::MediaSettlement,
) -> (u64, u64) {
    use talkbank_transform::transcript_merge::MediaSettlementOutcome;
    match settlement.outcome() {
        MediaSettlementOutcome::Linked { evidence, .. } => (evidence.start_ms, evidence.end_ms),
        MediaSettlementOutcome::StaysUnlinked => panic!("expected a linking settlement"),
    }
}

/// A selection binding `reference` and `donor` with donor utterance 0 kept
/// after reference utterance 0.
fn lab_then_donor<'a>(
    reference: &'a impl talkbank_model::validation::DeferredTimingDocument,
    donor: &'a impl talkbank_model::validation::DeferredTimingDocument,
) -> SourceBoundDonorSelection<'a> {
    use talkbank_transform::transcript_merge::RelativeOrderConstraint;
    let (r, d) = (reference_idx(0), donor_idx(0));
    SourceBoundDonorSelection::bind(reference, donor, donor, vec![d])
        .unwrap()
        .with_relative_order(vec![RelativeOrderConstraint::ReferenceBefore {
            reference: r,
            donor: d,
        }])
        .unwrap()
}

/// Guards: the deferring admission keeps an untimed `unlinked` `@Media` as a
///   pending linkage, and a `missing` or `notrans` one as nothing. A timed
///   donor merged into the unlinked lab makes a timed draft whose `unlinked`
///   declaration would be E552: validation refuses the draft by naming the
///   pending obligation until `settle_media` links it, recording the move
///   from unlinked to linked with the evidence; the same lab admitted as a
///   valid document carries no obligation, and its unsettled draft is held
///   to complete validation, which reports E552.
/// Kind: contract
/// Not a type: the obligation's kind and its discharge are typed, but whether
///   the draft is timed is a fact of the authored inputs. The substituted
///   donor interval must be observed after editing, with the first linkage
///   and discharged obligations retained in the validated receipt. Removing
///   the only interval must refuse a fresh settlement and keep the earlier one.
/// State: Local parsers and models admit the authored lab and donor and produce
///   the actual merge draft. The draft owns the timing edit.
/// Concurrency: Each test owns its parsers, input models and draft.
#[test]
fn an_unlinked_lab_settles_to_linked_when_the_donor_brings_timing() {
    use talkbank_model::ErrorCode;
    use talkbank_model::model::MediaStatus;
    use talkbank_model::validation::DeferredMedia;
    use talkbank_transform::media_timing::MediaLinkage;
    use talkbank_transform::transcript_merge::{
        MediaSettleError, MediaSettlementOutcome, MergeInput, NoCallerReason,
        UndischargedObligation,
    };
    let lab = admit_deferring(FIX_LAB_UNLINKED_VIDEO).expect("a valid unlinked lab is admitted");
    assert!(matches!(
        lab.deferred_timing().media(),
        Some(DeferredMedia::LinkagePending(_))
    ));
    for status in ["missing", "notrans"] {
        let other = admit_deferring(&FIX_LAB_UNLINKED_VIDEO.replace("unlinked", status))
            .expect("a valid lab is admitted");
        assert_eq!(other.deferred_timing().media(), None, "{status}");
    }

    let retain = [SpeakerCode::new("CHI")];
    let donor = valid_fixture(FIX_ASR_TIMED_VIDEO);
    let bound = lab_then_donor(&lab, &donor);
    let mut draft =
        merge_chat_files_with_donor_selection_draft::<Widened>(&bound, &retain, &[]).unwrap();
    let pending = draft.pending_media_obligations().to_vec();
    assert_eq!(
        pending.iter().map(|o| o.input()).collect::<Vec<_>>(),
        [MergeInput::Reference]
    );
    // Skipping the settlement refuses by naming the pending linkage.
    match draft.clone().validate() {
        Err(MergeError::UndischargedObligations { obligations }) => assert_eq!(
            obligations.as_slice(),
            [UndischargedObligation::Media(pending[0].clone())]
        ),
        other => panic!("expected the pending linkage, got {other:?}"),
    }

    let first = draft.settle_media().expect("settle the donor's timing");
    assert!(matches!(
        first,
        MediaSettlementOutcome::Linked { before: MediaLinkage::Unlinked, evidence }
            if (evidence.start_ms, evidence.end_ms) == (3500, 4800)
    ));
    assert_eq!(
        draft.settle_media().expect("reuse unchanged evidence"),
        first
    );

    let donor_output = draft
        .origins()
        .position(|origin| origin == MergeOrigin::Inserted(donor_idx(0)))
        .map(output_idx)
        .expect("output row for the timed donor");
    let mut withdrawn = draft.clone();
    withdrawn
        .withdraw_terminal_bullet(donor_output, Widened)
        .expect("withdraw the draft's only interval");
    assert_eq!(
        withdrawn.settle_media(),
        Err(MediaSettleError::UntimedLinkedDraft)
    );
    assert_eq!(
        withdrawn
            .media_settlement()
            .expect("earlier receipt")
            .outcome(),
        first
    );
    draft
        .set_terminal_bullet(donor_output, bullet(3400, 4800), Widened)
        .expect("change the observed interval");
    let refreshed = draft.settle_media().expect("refresh after the edit");
    let merged = draft.validate().unwrap();
    let receipt = merged
        .media_settlement()
        .expect("retained settlement receipt");
    assert_eq!(receipt.outcome(), refreshed);
    assert_eq!(settled_evidence(receipt), (3400, 4800));
    assert_eq!(receipt.before(), MediaLinkage::Unlinked);
    assert_eq!(receipt.discharged(), pending);
    assert_eq!(media_status(merged.report(|_, _| {}).file()), None);

    // Admitted as a valid document the lab defers nothing, so nothing
    // requires the settlement, and complete validation catches the output.
    let valid_lab = valid_fixture(FIX_LAB_UNLINKED_VIDEO);
    let bound = lab_then_donor(&valid_lab, &donor);
    let draft = merge_chat_files_with_donor_selection_draft::<NoCallerReason>(&bound, &retain, &[])
        .unwrap();
    assert!(draft.pending_media_obligations().is_empty());
    assert_eq!(
        media_status(draft.file()),
        Some(MediaStatus::Known(KnownMediaStatus::Unlinked))
    );
    match draft.validate() {
        Err(MergeError::InvalidOutput(failure)) => assert!(
            codes(failure.diagnostics()).contains(&ErrorCode::MediaUnlinkedWithTiming),
            "{:?}",
            codes(failure.diagnostics())
        ),
        other => panic!("expected E552 on the output, got {other:?}"),
    }
}

/// The unlinked lab after a merge tool placed its own timing on it (a
/// listening window, say) while its declaration still describes the untimed
/// source. On its own this is E552; as a merge input it is a pending linkage.
const FIX_LAB_UNLINKED_PLACED_TIMING: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI Target_Child
@ID:\teng|corpus|CHI|2;06.||||Target_Child|||
@Media:\tlab, video, unlinked
*CHI:\tmy birthday was yesterday . \u{15}1000_2000\u{15}
@End
";

/// Guards: the deferring admission keeps an `unlinked` `@Media` over timing
///   the merge tool placed on the input (E552 on its own) as a pending
///   linkage, exactly as it keeps an untimed one; the timed draft then
///   settles it to linked and validates. Timing with no `@Media` at all
///   (E752) has no declaration to settle and is still refused at admission.
/// Kind: contract
/// Not a type: whether an input is timed is a fact of its authored bytes;
///   the deferral's reading of the declaration is typed (`DeferredMedia`).
/// State: none
/// Concurrency: none
#[test]
fn an_unlinked_lab_with_placed_timing_is_a_pending_linkage() {
    use talkbank_model::validation::DeferredMedia;
    use talkbank_parser_tests::test_error::deferred_timing_fixture;
    use talkbank_transform::media_timing::MediaLinkage;
    use talkbank_transform::transcript_merge::{MergeInput, NoCallerReason};
    let (lab, standalone) = deferred_timing_fixture(FIX_LAB_UNLINKED_PLACED_TIMING);
    assert_eq!(
        codes(&standalone),
        [talkbank_model::ErrorCode::MediaUnlinkedWithTiming]
    );
    let lab = lab.expect("an unlinked lab with placed timing is admitted for a merge");
    assert!(matches!(
        lab.deferred_timing().media(),
        Some(DeferredMedia::LinkagePending(_))
    ));
    let no_media = FIX_LAB_UNLINKED_PLACED_TIMING.replace("@Media:\tlab, video, unlinked\n", "");
    let (no_media, _) = deferred_timing_fixture(&no_media);
    assert_eq!(
        codes(
            no_media
                .expect_err("timing with no @Media has nothing to settle")
                .diagnostics()
        ),
        [talkbank_model::ErrorCode::TimingWithoutMedia],
    );

    let retain = [SpeakerCode::new("CHI")];
    let donor = valid_fixture(FIX_ASR_TIMED_VIDEO);
    let bound = lab_then_donor(&lab, &donor);
    let mut draft =
        merge_chat_files_with_donor_selection_draft::<NoCallerReason>(&bound, &retain, &[])
            .unwrap();
    assert_eq!(
        draft
            .pending_media_obligations()
            .iter()
            .map(|o| o.input())
            .collect::<Vec<_>>(),
        [MergeInput::Reference]
    );
    let outcome = draft.settle_media().expect("settle placed timing");
    let merged = draft.validate().unwrap();
    let receipt = merged
        .media_settlement()
        .expect("retained settlement receipt");
    assert_eq!(receipt.outcome(), outcome);
    assert_eq!(
        (receipt.before(), receipt.after()),
        (MediaLinkage::Unlinked, MediaLinkage::Linked)
    );
    assert_eq!(media_status(merged.report(|_, _| {}).file()), None);
}

/// Guards: an unlinked lab merged with an untimed donor makes an untimed
///   draft; `settle_media` discharges the pending linkage with the
///   declaration unchanged (unlinked before and after, no evidence), and the
///   output validates still unlinked.
/// Kind: contract
/// Not a type: whether the draft is timed is a fact of the authored inputs.
/// State: none
/// Concurrency: none
#[test]
fn an_unlinked_lab_stays_unlinked_when_the_donor_brings_no_timing() {
    use talkbank_model::model::MediaStatus;
    use talkbank_transform::media_timing::MediaLinkage;
    use talkbank_transform::transcript_merge::{MediaSettlementOutcome, NoCallerReason};
    let lab = admit_deferring(FIX_LAB_UNLINKED_VIDEO).expect("a valid unlinked lab is admitted");
    let untimed_donor = valid_fixture(
        &FIX_ASR_TIMED_VIDEO
            .replace("@Media:\tlab, video\n", "")
            .replace(" \u{15}3500_4800\u{15}", ""),
    );
    let bound = lab_then_donor(&lab, &untimed_donor);
    let mut draft = merge_chat_files_with_donor_selection_draft::<NoCallerReason>(
        &bound,
        &[SpeakerCode::new("CHI")],
        &[],
    )
    .unwrap();
    let pending = draft.pending_media_obligations().to_vec();
    assert_eq!(pending.len(), 1);
    assert!(matches!(
        draft.clone().validate(),
        Err(MergeError::UndischargedObligations { .. })
    ));

    let outcome = draft.settle_media().expect("settle without timing");
    assert_eq!(outcome, MediaSettlementOutcome::StaysUnlinked);
    let merged = draft.validate().unwrap();
    let settlement = merged
        .media_settlement()
        .expect("retained settlement receipt");
    assert_eq!(settlement.outcome(), outcome);
    assert_eq!(
        (settlement.before(), settlement.after()),
        (MediaLinkage::Unlinked, MediaLinkage::Unlinked)
    );
    assert_eq!(settlement.discharged(), pending);
    assert_eq!(
        media_status(merged.report(|_, _| {}).file()),
        Some(MediaStatus::Known(KnownMediaStatus::Unlinked))
    );
}

/// Guards: a lab reference refused standalone only for a same-speaker E704
///   pair is admitted with the finding as an obligation placed at its output
///   positions, with its bullets kept exactly; the draft refuses validation
///   naming the obligation until a repair edit removes the finding, and the
///   result records which finding edited which lab line.
/// Kind: contract
/// Not a type: the placement is computed from the receipt by type, but
///   whether the draft still holds the finding after an edit is a fact of
///   the edited timings, known only by walking them.
/// State: none
/// Concurrency: none
#[test]
fn a_lab_reference_with_an_overlap_merges_once_the_draft_repairs_it() {
    use talkbank_model::ErrorCode;
    use talkbank_model::validation::{TimingRuleKind, same_speaker_end_ceiling};
    use talkbank_parser_tests::test_error::deferred_timing_fixture;
    use talkbank_transform::transcript_merge::{
        BulletEditReason, FindingTurn, MergeInput, NoCallerReason, ObligationPlacement,
        StoredReason, TerminalEdit, UndischargedObligation,
    };
    // CHI 500_4000 runs 1000 ms into CHI 3000_6500: E704 between lab lines 0
    // and 1. The donor's INV line follows both.
    let lab_text = FIX_REF_RICH_CHI
        .replace("500_3500", "500_4000")
        .replace("5000_6500", "3000_6500");
    let (lab, standalone) = deferred_timing_fixture(&lab_text);
    assert_eq!(codes(&standalone), [ErrorCode::SpeakerSelfOverlap]);
    let lab = lab.unwrap();
    let donor = valid_fixture(&FIX_ASR_LABELED_RICH.replace("3500_4800", "7000_7500"));
    let bound = select(&lab, &donor, &[donor_idx(0)]);
    let retain = [SpeakerCode::new("CHI")];
    let draft = merge_chat_files_with_donor_selection_draft::<NoCallerReason>(&bound, &retain, &[])
        .unwrap();

    // The lab's bullets are kept exactly, and the obligation names its lines'
    // output positions.
    let obligation = match draft.timing_obligations() {
        [obligation] => obligation.clone(),
        other => panic!("expected one timing obligation, got {other:?}"),
    };
    let (earlier, later) = (output_idx(0), output_idx(1));
    assert_eq!(obligation.input(), MergeInput::Reference);
    assert_eq!(
        obligation.placement(),
        ObligationPlacement::Draft {
            previous: earlier,
            current: later
        }
    );
    assert!(draft.utterances().iter().all(|u| u.is_verbatim()));
    assert!(draft.pending_media_obligations().is_empty());

    // Unrepaired: refused, naming the obligation.
    match draft.clone().validate() {
        Err(MergeError::UndischargedObligations { obligations }) => assert_eq!(
            obligations.as_slice(),
            [UndischargedObligation::SpeakerTiming(obligation.clone())]
        ),
        other => panic!("expected the timing obligation, got {other:?}"),
    }

    // Repaired in the draft: shorten the earlier lab turn to the bound.
    let mut draft = draft;
    let finding = draft
        .file()
        .speaker_timing_findings()
        .find(|finding| finding.key().kind() == TimingRuleKind::ExcessOverlap)
        .unwrap();
    let ceiling = same_speaker_end_ceiling(&finding.current().timing()).milliseconds();
    draft
        .repair_terminal_bullet(
            &finding,
            FindingTurn::Previous,
            TerminalEdit::Replace(bullet(500, ceiling)),
        )
        .unwrap();
    let merged = draft.validate().unwrap();
    assert_eq!(merged.timing_obligations(), [obligation]);
    let edits: Vec<_> = merged.bullet_edits().collect();
    assert_eq!(edits.len(), 1);
    let (output, edit) = edits[0];
    assert_eq!(output, earlier);
    assert!(matches!(
        merged.utterances()[output.utterance().raw()].origin(),
        MergeOrigin::Retained(line) if line == reference_idx(0)
    ));
    assert!(matches!(
        edit.reasons().first(),
        BulletEditReason::Repairs(repaired) if repaired.key() == finding.key()
    ));
    assert_eq!(
        edit.reasons().first().stored_name(),
        StoredReason::Repairs("excess_overlap")
    );
}
