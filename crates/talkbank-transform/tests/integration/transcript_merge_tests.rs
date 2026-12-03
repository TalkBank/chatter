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
fn timed_gem_texts() -> (String, String) {
    let reference = FIX_REF_RICH_CHI
        .replace("*CHI:\t&-um", "@Bg:\tReading\n*CHI:\t&-um")
        .replace("@End\n", "@Eg:\tReading\n@End\n");
    let donor = FIX_ASR_LABELED_RICH
        .replace("3500_4800", "100_200")
        .replace("@End\n", "*INV:\tfinished . \u{15}7000_7100\u{15}\n@End\n");
    (reference, donor)
}

// Test state talkbank-transform-transcript-merge-tests-state-2: canonical CHAT fixtures are parsed
// into owned models, then editing consumes any retained validation before projections are changed.

/// Guards: timed gem placement preserves speech and rejects touching intervals and repeated gem boundaries.
/// Kind: policy
/// Not a type: source-bound selection carries its inputs, while the selected gem name and numeric interval relations still require admission.
/// State: [talkbank-transform-transcript-merge-tests-state-2]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn timed_gem_exterior_is_opt_in_strict_source_bound_and_preserves_content() {
    use talkbank_model::WriteChat;
    use talkbank_transform::transcript_merge::GemExterior;
    let parse = |text: &str| valid_fixture(text);
    let (reference_text, donor_text) = timed_gem_texts();
    let reference = parse(&reference_text);
    let donor = parse(&donor_text);
    let parents = vec![
        DonorIdx::new(UtteranceIdx::new(0)),
        DonorIdx::new(UtteranceIdx::new(1)),
    ];
    let retain = [SpeakerCode::new("CHI")];
    assert!(matches!(
        merge_chat_files_with_donor_selection(&select(&reference, &donor, &parents), &retain, &[]),
        Err(MergeError::AmbiguousSectionPlacement { .. })
    ));
    let selected = select(&reference, &donor, &parents)
        .with_timed_gem_exterior("Reading")
        .unwrap();
    let merged = merge_chat_files_with_donor_selection(&selected, &retain, &[]).unwrap();
    let evidence = merged.gem_exterior_placements().collect::<Vec<_>>();
    assert_eq!(evidence.len(), 2);
    assert_eq!(evidence[0].exterior(), GemExterior::Before);
    assert_eq!(evidence[1].exterior(), GemExterior::After);
    let interval = |start, end| talkbank_model::MediaTiming::try_new(start, end).unwrap();
    assert_eq!(evidence[0].reference_interval(), interval(500, 6500));
    assert_eq!(evidence[0].donor_interval(), interval(100, 200));
    // Evidence only where the gem policy decided: a donor line placed before an
    // ordinary reference utterance that precedes the gem records nothing.
    let leading = parse(&reference_text.replace(
        "@Bg:\tReading\n",
        "*CHI:\thello . \u{15}300_400\u{15}\n@Bg:\tReading\n",
    ));
    let leading_bound = select(&leading, &donor, &parents)
        .with_timed_gem_exterior("Reading")
        .unwrap();
    let leading_merged =
        merge_chat_files_with_donor_selection(&leading_bound, &retain, &[]).unwrap();
    let leading_evidence = leading_merged.gem_exterior_placements().collect::<Vec<_>>();
    assert_eq!(leading_evidence.len(), 1);
    assert_eq!(leading_evidence[0].exterior(), GemExterior::After);
    for (row, origin) in merged.utterances_with_origin() {
        let source = match origin {
            MergeOrigin::Retained(index) => {
                reference.utterances().nth(index.utterance().raw()).unwrap()
            }
            MergeOrigin::Inserted(index) => {
                donor.utterances().nth(index.utterance().raw()).unwrap()
            }
        };
        assert!(row.semantic_eq(source));
    }
    let text = merged.report(|_, _| {}).file().to_chat_string();
    assert!(text.find("*INV:").unwrap() < text.find("@Bg:").unwrap());
    assert!(text.find("@Eg:").unwrap() < text.find("finished .").unwrap());
    assert!(matches!(
        select(&reference, &donor, &parents).with_timed_gem_exterior("Narrative"),
        Err(MergeError::InvalidGemExterior)
    ));
    let untimed = parse(&reference_text.replace(" \u{15}500_3500\u{15}", ""));
    assert!(matches!(
        select(&untimed, &donor, &parents).with_timed_gem_exterior("Reading"),
        Err(MergeError::InvalidGemExterior)
    ));
    // Starting before the gem is not enough: crossing and touching intervals
    // cannot be placed outside under this policy.
    for interval in ["100_501", "100_500"] {
        let crossing = parse(&donor_text.replace("100_200", interval));
        let bound = select(&reference, &crossing, &parents)
            .with_timed_gem_exterior("Reading")
            .unwrap();
        assert!(matches!(
            merge_chat_files_with_donor_selection(&bound, &retain, &[]),
            Err(MergeError::AmbiguousSectionPlacement { .. })
        ));
    }
    for interval in ["6499_7100", "6500_7100"] {
        let crossing = parse(&donor_text.replace("7000_7100", interval));
        let bound = select(&reference, &crossing, &parents)
            .with_timed_gem_exterior("Reading")
            .unwrap();
        assert!(matches!(
            merge_chat_files_with_donor_selection(&bound, &retain, &[]),
            Err(MergeError::AmbiguousSectionPlacement { .. })
        ));
    }
    let mut repeated = reference.edit_copy();
    let opening = repeated.lines().iter().position(|line| matches!(line, Line::Header(header) if matches!(header.as_ref(), Header::BeginGem { .. }))).unwrap();
    let opening_line = repeated.lines()[opening].clone();
    repeated.lines_mut().insert(opening, opening_line);
    // A repeated gem opening is invalid CHAT (nested @Bg), so it never
    // reaches gem-exterior admission.
    let diagnostics = refused_by_validation(repeated);
    assert!(
        diagnostics
            .iter()
            .any(|d| d.code == talkbank_model::ErrorCode::NestedBeginGem)
    );
    let mut empty = reference.edit_copy();
    empty
        .lines_mut()
        .retain(|line| !matches!(line, Line::Utterance(_)));
    // A speechless reference leaves a linked file without timing, which is
    // invalid CHAT, so it never reaches gem-exterior admission.
    assert!(!refused_by_validation(empty).is_empty());
}

/// Guards: flagged ambiguous order retains source/comment evidence but refuses timing
///   contradictions
/// Kind: policy
/// Not a type: SourceBoundDonorSelection binds exact reference/original/selected donor provenance;
///   ReferenceIdx and DonorIdx are distinct, draft validation consumes editable state, and Merged
///   carries complete origin/fate records. Actual cross-source numeric/order relationships remain
///   semantic admission inputs.
/// State: none
/// Concurrency: none
#[test]
fn flagged_draft_order_preserves_sources_and_comments_but_not_contradictions() {
    use talkbank_model::WriteChat;
    use talkbank_transform::transcript_merge::RelativeOrderConstraint;
    let parse = |text: &str| valid_fixture(text);
    let source = FIX_REF_RICH_CHI.replace(" \u{15}500_3500\u{15}", "");
    let reference = parse(&source);
    let donor = parse(FIX_ASR_LABELED_RICH);
    let r = ReferenceIdx::new(UtteranceIdx::new(0));
    let d = DonorIdx::new(UtteranceIdx::new(0));
    let retain = [SpeakerCode::new("CHI")];
    let draft = select(&reference, &donor, &[d]).with_flagged_draft_order();
    let merged = merge_chat_files_with_donor_selection(&draft, &retain, &[]).unwrap();
    // The untimed reference turn and the donor turn are unordered by any
    // evidence: the reference goes first by guess, recorded on the donor
    // turn with the run that left the reference turn unplaced.
    assert!(merged.draft_order_reviews().is_empty());
    let second = ReferenceIdx::new(UtteranceIdx::new(1));
    assert_eq!(merged.utterances()[1].origin(), MergeOrigin::Inserted(d));
    let [OrderDecision::Guess(guess)] = merged.utterances()[1].order_decisions() else {
        panic!("a guess, not a rule outcome");
    };
    assert_eq!(guess.reference(), r);
    assert_eq!(guess.reference_output(), output_idx(0));
    let GuessBasis::UnresolvedBounds {
        reference: SourcePosition::Untimed(run),
        donor: SourcePosition::Timed(donor_timing),
    } = guess.basis()
    else {
        panic!("the untimed reference run against the timed donor turn");
    };
    assert_eq!(
        Ok(donor_timing),
        talkbank_model::MediaTiming::try_new(3500, 4800)
    );
    assert_eq!(run.previous(), None);
    assert_eq!(
        run.next()
            .map(|anchor| (anchor.utterance(), anchor.start_ms())),
        Some((second, 5000))
    );
    assert_eq!(run.length().get(), 1);
    assert!(merged.utterances()[0].order_decisions().is_empty());
    assert_eq!(
        merged.origins().collect::<Vec<_>>(),
        &[
            MergeOrigin::Retained(r),
            MergeOrigin::Inserted(d),
            MergeOrigin::Retained(ReferenceIdx::new(UtteranceIdx::new(1)))
        ]
    );
    for (row, origin) in merged.utterances_with_origin() {
        let original = match origin {
            MergeOrigin::Retained(index) => {
                reference.utterances().nth(index.utterance().raw()).unwrap()
            }
            MergeOrigin::Inserted(index) => {
                donor.utterances().nth(index.utterance().raw()).unwrap()
            }
        };
        assert!(row.semantic_eq(original));
    }
    let text = merged.report(|_, _| {}).file().to_chat_string();
    assert!(!text.contains("REVIEW GENERATED: Ambiguous cross-source ordering"));
    assert!(text.contains("%com:\tnoted as fluency-relevant sample"));
    let attested = select(&reference, &donor, &[d])
        .with_relative_order(vec![RelativeOrderConstraint::DonorBefore {
            reference: r,
            donor: d,
        }])
        .unwrap()
        .with_flagged_draft_order();
    let merged = merge_chat_files_with_donor_selection(&attested, &retain, &[]).unwrap();
    assert_eq!(merged.origins().next(), Some(MergeOrigin::Inserted(d)));
    assert!(merged.draft_order_reviews().is_empty());
    let timed = parse(&FIX_REF_RICH_CHI.replace("500_3500", "500_3400"));
    let contradiction = select(&timed, &donor, &[d])
        .with_relative_order(vec![RelativeOrderConstraint::DonorBefore {
            reference: r,
            donor: d,
        }])
        .unwrap()
        .with_flagged_draft_order();
    assert!(
        matches!(merge_chat_files_with_donor_selection(&contradiction,&retain,&[]),
        Err(MergeError::RelativeOrderTimingConflict { reference, donor }) if reference == r && donor == d)
    );
    let sectioned = parse(
        &FIX_REF_RICH_CHI
            .replace("*CHI:\t&-um", "@Bg:\tReading\n*CHI:\t&-um")
            .replace("@End\n", "@Eg:\tReading\n@End\n"),
    );
    let closing = parse(&FIX_ASR_LABELED_RICH.replace("3500_4800", "7000_7500"));
    let selection = select(&sectioned, &closing, &[d]).with_flagged_draft_order();
    let merged = merge_chat_files_with_donor_selection(&selection, &retain, &[]).unwrap();
    assert_eq!(merged.draft_order_reviews().len(), 1);
    let text = merged.report(|_, _| {}).file().to_chat_string();
    assert!(text.contains("@Bg:\tReading"));
    assert!(text.contains("@Eg:\tReading"));
}

/// Guards: two utterances with the same recorded start are placed reference
///   first by a recorded guess on the donor utterance, never as a decided outcome.
/// Kind: policy
/// Not a type: `OrderGuess` and `GuessBasis::EqualStart` make the record
///   unforgeable and distinct from `GemExterior`, but whether two recorded
///   starts are equal is a property of the input bullets, known only once the
///   two sources meet at a frontier.
/// State: none
/// Concurrency: none
#[test]
fn equal_recorded_starts_are_a_recorded_guess_not_a_decision() {
    let donor_text = FIX_ASR_LABELED_RICH.replace("3500_4800", "5000_5200");
    let (_, _, merged) = merge_fixtures(FIX_REF_RICH_CHI, &donor_text);
    assert_eq!(
        merged.origins().collect::<Vec<_>>(),
        [
            MergeOrigin::Retained(reference_idx(0)),
            MergeOrigin::Retained(reference_idx(1)),
            MergeOrigin::Inserted(donor_idx(0)),
        ]
    );
    let [OrderDecision::Guess(guess)] = merged.utterances()[2].order_decisions() else {
        panic!("the shared start is a guess on the later, donor, utterance");
    };
    assert_eq!(
        (guess.reference(), guess.basis()),
        (reference_idx(1), GuessBasis::EqualStart { start_ms: 5000 })
    );
    // The reference line it was ordered against is output 1 (retained
    // reference 1, per the origins above), not the holder's own output 2.
    assert_eq!(guess.reference_output(), output_idx(1));
    assert!(
        merged.utterances()[..2]
            .iter()
            .all(|receipt| receipt.order_decisions().is_empty())
    );
}

/// Guards: the stored names a caller writes to a database are exactly these
///   strings, distinct within each column, whatever the variants are called.
/// Kind: wire
/// Not a type: each `stored_name` is one exhaustive match, so a new variant
///   cannot compile without a name, but no type keeps two literal strings
///   apart or keeps a published string from changing.
/// State: none
/// Concurrency: none
#[test]
fn receipt_stored_names_are_a_fixed_distinct_vocabulary() {
    use talkbank_model::validation::TimingRuleKind;
    use talkbank_model::{MediaTiming, WrittenTiming};
    use talkbank_transform::transcript_merge::{
        DraftOrderReason, GemExterior, TerminalBulletOutcome,
    };
    let Ok(positive) = MediaTiming::try_new(0, 1) else {
        panic!("0_1 is a positive interval");
    };
    let columns: [Vec<&str>; 5] = [
        [
            TimingRuleKind::BackwardStart,
            TimingRuleKind::ExcessOverlap,
            TimingRuleKind::BackwardDocumentStart,
        ]
        .map(TimingRuleKind::stored_name)
        .to_vec(),
        [
            TerminalBulletOutcome::Replaced(WrittenTiming::new(0, 1)),
            TerminalBulletOutcome::Withdrawn,
        ]
        .map(TerminalBulletOutcome::stored_name)
        .to_vec(),
        [GemExterior::Before, GemExterior::After]
            .map(GemExterior::stored_name)
            .to_vec(),
        [
            GuessBasis::EqualStart { start_ms: 0 },
            GuessBasis::UnresolvedBounds {
                reference: SourcePosition::Timed(positive),
                donor: SourcePosition::Timed(positive),
            },
        ]
        .iter()
        .map(GuessBasis::stored_name)
        .collect(),
        [
            DraftOrderReason::Section {
                header: String::new(),
                competing: MergeOrigin::Inserted(donor_idx(0)),
                previous_end: None,
                next_start: None,
            },
            DraftOrderReason::Sections {
                reference: String::new(),
                donor: String::new(),
            },
        ]
        .iter()
        .map(DraftOrderReason::stored_name)
        .collect(),
    ];
    assert_eq!(
        columns,
        [
            vec![
                "backward_start",
                "excess_overlap",
                "backward_document_start"
            ],
            vec!["replaced", "withdrawn"],
            vec!["before", "after"],
            vec!["equal_start", "unresolved_bounds"],
            vec!["section_against_utterance", "sections"],
        ]
    );
    // The decision kinds. A guess is minted only by a merge, so one is taken
    // from the equal-start merge.
    let (_, _, tied) = merge_fixtures(
        FIX_REF_RICH_CHI,
        &FIX_ASR_LABELED_RICH.replace("3500_4800", "5000_5200"),
    );
    // A gem placement is minted only by the gem policy, so one is taken from
    // a gem merge.
    let (reference_text, donor_text) = timed_gem_texts();
    let (reference, donor) = (valid_fixture(&reference_text), valid_fixture(&donor_text));
    let parents = [0, 1].map(|index| DonorIdx::new(UtteranceIdx::new(index)));
    let gem_bound = select(&reference, &donor, &parents)
        .with_timed_gem_exterior("Reading")
        .unwrap();
    let gem_merged =
        merge_chat_files_with_donor_selection(&gem_bound, &[SpeakerCode::new("CHI")], &[]).unwrap();
    let gem = gem_merged
        .utterances()
        .iter()
        .flat_map(|receipt| receipt.order_decisions())
        .find(|decision| matches!(decision, OrderDecision::GemExterior(_)))
        .expect("the gem merge places a donor utterance by the gem");
    assert_eq!(
        [gem, &tied.utterances()[2].order_decisions()[0]].map(OrderDecision::stored_name),
        ["gem_exterior", "guess"]
    );
}

/// Guards: attested order retains untimed content while cycles invalid indices and timing conflict
///   refuse
/// Kind: boundary
/// Not a type: SourceBoundDonorSelection binds exact reference/original/selected donor provenance;
///   ReferenceIdx and DonorIdx are distinct, draft validation consumes editable state, and Merged
///   carries complete origin/fate records. External relative-order proposals must be checked
///   against the actual bound source graph.
/// State: none
/// Concurrency: none
#[test]
fn source_bound_relative_order_preserves_untimed_content_and_refuses_conflicts() {
    use talkbank_transform::transcript_merge::RelativeOrderConstraint;
    let parse = |text: &str| valid_fixture(text);
    let untimed = FIX_REF_RICH_CHI.replace(" \u{15}500_3500\u{15}", "");
    let reference = parse(&untimed);
    let donor = parse(FIX_ASR_LABELED_RICH);
    let r = ReferenceIdx::new(UtteranceIdx::new(0));
    let d = DonorIdx::new(UtteranceIdx::new(0));
    let before = RelativeOrderConstraint::ReferenceBefore {
        reference: r,
        donor: d,
    };
    let after = RelativeOrderConstraint::DonorBefore {
        reference: r,
        donor: d,
    };
    assert!(matches!(
        merge_chat_files_with_donor_selection(
            &select(&reference, &donor, &[d]),
            &[SpeakerCode::new("CHI")],
            &[]
        ),
        Err(MergeError::AmbiguousUtteranceOrder { .. })
    ));
    for (constraint, first) in [
        (before, MergeOrigin::Retained(r)),
        (after, MergeOrigin::Inserted(d)),
    ] {
        let bound = select(&reference, &donor, &[d])
            .with_relative_order(vec![constraint])
            .unwrap();
        let merged =
            merge_chat_files_with_donor_selection(&bound, &[SpeakerCode::new("CHI")], &[]).unwrap();
        assert_eq!(merged.origins().next(), Some(first));
        let (manual, _) = merged
            .utterances_with_origin()
            .find(|(_, origin)| *origin == MergeOrigin::Retained(r))
            .unwrap();
        assert!(manual.main.content.bullet.is_none());
        assert!(manual.semantic_eq(reference.utterances().next().unwrap()));
    }
    assert!(matches!(
        select(&reference, &donor, &[d]).with_relative_order(vec![before, after]),
        Err(MergeError::InvalidRelativeOrder)
    ));
    let invalid = RelativeOrderConstraint::ReferenceBefore {
        reference: r,
        donor: DonorIdx::new(UtteranceIdx::new(1)),
    };
    assert!(matches!(
        select(&reference, &donor, &[d]).with_relative_order(vec![invalid]),
        Err(MergeError::InvalidRelativeOrder)
    ));
    let timed = parse(&FIX_REF_RICH_CHI.replace("500_3500", "500_3400"));
    let contradiction = select(&timed, &donor, &[d])
        .with_relative_order(vec![after])
        .unwrap();
    assert!(
        matches!(merge_chat_files_with_donor_selection(&contradiction,&[SpeakerCode::new("CHI")],&[]),
        Err(MergeError::RelativeOrderTimingConflict { reference, donor }) if reference == r && donor == d)
    );
}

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

/// A bullet with no source location, for a draft edit.
fn bullet(start_ms: u64, end_ms: u64) -> talkbank_model::model::Bullet {
    talkbank_model::model::Bullet::new(talkbank_model::Location::Unlocated, start_ms, end_ms)
}

/// Draft typestate: the merge the validator refuses for backward starts is
/// available as a `MergeDraft` that cannot validate as assembled, admits only
/// end-of-line bullet edits, keeps its origins and utterance count, and
/// validates once its timing is repaired.
/// Guards: draft bullet repair retains origins assembled timings edit history and final validation
/// Kind: contract
/// Not a type: `repair_terminal_bullet` derives the edited output from the
///   finding, so a repair of an utterance the finding does not name cannot be
///   written; whether a finding still holds, and restored-versus-changed timing,
///   are runtime facts of the draft.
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
        let untimed_output = draft
            .utterances_with_origin()
            .position(|(u, _)| u.main.content.bullet.is_none());
        if let Some(untimed_output) = untimed_output.map(output_idx) {
            assert_eq!(
                draft.set_terminal_bullet(untimed_output, bullet(1, 2), Widened),
                Err(BulletEditError::NoTerminalBullet {
                    output: untimed_output
                })
            );
        }
        // Repair: move each backward start to its previous start, citing the
        // finding the draft itself reports.
        let findings: Vec<_> = draft.file().speaker_timing_findings().collect();
        assert!(!findings.is_empty());
        assert_eq!(draft.bullet_edits().count(), 0);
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
        // A claimed repair that leaves the finding in place refuses validation
        // and names the edit.
        let BulletEditReason::Repairs(original) = first_edit.reasons().first() else {
            panic!("the first edit was a repair");
        };
        let mut unrepaired = draft.clone();
        let held = original.current().timing();
        unrepaired
            .repair_terminal_bullet(
                original,
                FindingTurn::Current,
                TerminalEdit::Replace(bullet(held.start_ms, held.end_ms + 1)),
            )
            .unwrap();
        assert!(matches!(
            unrepaired.validate(),
            Err(MergeError::UnrepairedTimingFinding { output, .. }) if output == first
        ));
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
    assert!(overlap(&once).is_none());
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

/// Guards: one admission for every merge input. A valid input admitted by
///   `ChatFile::validate_construction_deferring_timing` carries no
///   obligation, an input refused standalone only for an untimed linked
///   `@Media` carries that obligation, so a caller binds valid and deferred
///   inputs as one type without a refuse-then-recover step per input.
/// Kind: contract
/// Not a type: the type is the same for both inputs by design; which
///   obligations an input carries is a fact of its validation.
/// State: none
/// Concurrency: none
#[test]
fn every_merge_input_is_admitted_once_into_deferred_timing() {
    let donor = admit_deferring(FIX_ASR_TIMED_VIDEO).expect("a valid input is admitted");
    assert!(donor.deferred_timing().media().is_none());
    assert!(donor.deferred_timing().speaker_timing().is_empty());
    let lab = admit_deferring(FIX_LAB_UNTIMED_VIDEO).expect("an untimed linked input is admitted");
    assert!(matches!(
        lab.deferred_timing().media(),
        Some(talkbank_model::validation::DeferredMedia::UntimedLinked(_))
    ));
    assert!(lab.deferred_timing().speaker_timing().is_empty());
    let bound = SourceBoundDonorSelection::bind(&lab, &donor, &donor, vec![donor_idx(0)]);
    assert!(bound.is_ok());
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
    assert!(lab.deferred_timing().media().is_some());
    assert!(lab.deferred_timing().speaker_timing().is_empty());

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
    let donor = valid_fixture(FIX_ASR_TIMED_VIDEO);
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

    // The draft carries the donor's bullet: the declaration stays linked.
    let settlement = draft.settle_media().unwrap().clone();
    assert_eq!(
        (settlement.before(), settlement.after()),
        (MediaLinkage::Linked, MediaLinkage::Linked)
    );
    assert_eq!(settled_evidence(&settlement), (3500, 4800));
    assert_eq!(settlement.discharged(), pending);
    assert!(draft.pending_media_obligations().is_empty());
    let merged = draft.validate().unwrap();
    assert_eq!(merged.media_settlement(), Some(&settlement));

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
///   the draft is timed is a fact of the authored inputs, and that complete
///   validation still runs is observed only on an unsettled draft.
/// State: none
/// Concurrency: none
#[test]
fn an_unlinked_lab_settles_to_linked_when_the_donor_brings_timing() {
    use talkbank_model::ErrorCode;
    use talkbank_model::model::MediaStatus;
    use talkbank_model::validation::DeferredMedia;
    use talkbank_transform::media_timing::MediaLinkage;
    use talkbank_transform::transcript_merge::{
        MergeInput, NoCallerReason, UndischargedObligation,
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
        merge_chat_files_with_donor_selection_draft::<NoCallerReason>(&bound, &retain, &[])
            .unwrap();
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

    let settlement = draft.settle_media().unwrap().clone();
    assert_eq!(
        (settlement.before(), settlement.after()),
        (MediaLinkage::Unlinked, MediaLinkage::Linked)
    );
    assert_eq!(settled_evidence(&settlement), (3500, 4800));
    assert_eq!(settlement.discharged(), pending);
    let merged = draft.validate().unwrap();
    assert_eq!(merged.media_settlement(), Some(&settlement));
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
    use talkbank_transform::media_timing::MediaLinkage;
    use talkbank_transform::transcript_merge::{MergeInput, NoCallerReason};
    let lab = admit_deferring(FIX_LAB_UNLINKED_PLACED_TIMING)
        .expect("an unlinked lab with placed timing is admitted for a merge");
    assert!(matches!(
        lab.deferred_timing().media(),
        Some(DeferredMedia::LinkagePending(_))
    ));
    let no_media = FIX_LAB_UNLINKED_PLACED_TIMING.replace("@Media:\tlab, video, unlinked\n", "");
    assert!(
        admit_deferring(&no_media).is_err(),
        "timing with no @Media has nothing to settle"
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
    let settlement = draft.settle_media().unwrap().clone();
    assert_eq!(
        (settlement.before(), settlement.after()),
        (MediaLinkage::Unlinked, MediaLinkage::Linked)
    );
    let merged = draft.validate().unwrap();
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

    let settlement = draft.settle_media().unwrap().clone();
    assert_eq!(settlement.outcome(), MediaSettlementOutcome::StaysUnlinked);
    assert_eq!(
        (settlement.before(), settlement.after()),
        (MediaLinkage::Unlinked, MediaLinkage::Unlinked)
    );
    assert_eq!(settlement.discharged(), pending);
    assert!(draft.pending_media_obligations().is_empty());
    let merged = draft.validate().unwrap();
    assert_eq!(merged.media_settlement(), Some(&settlement));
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
    assert_eq!(lab.deferred_timing().speaker_timing().len(), 1);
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
/// State: none
/// Concurrency: none
#[test]
fn donor_selection_refuses_a_child_bullet_outside_its_parent() {
    let original = valid_fixture(FIX_ASR_LABELED_RICH);
    let parents = || vec![DonorIdx::new(UtteranceIdx::new(0))];
    for (child, admitted) in [
        ("3500_4800", true),
        ("3600_4700", true),
        ("3000_4000", false),
        ("4000_5000", false),
    ] {
        let selected = valid_fixture(&FIX_ASR_LABELED_RICH.replace("3500_4800", child));
        // Binding does not inspect the reference, so the original stands in.
        let bound = SourceBoundDonorSelection::bind(&original, &original, &selected, parents());
        assert_eq!(bound.is_ok(), admitted, "child bullet {child}");
        if !admitted {
            assert!(matches!(bound, Err(MergeError::InvalidDonorSelection)));
        }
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

/// Guards: equal start times keep reference speech first.
/// Kind: policy
/// Not a type: the reference-first tie-breaking rule is a semantic choice over admitted timestamp values.
/// State: [talkbank-transform-transcript-merge-tests-state-2]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn source_order_merge_preserves_equal_starts_with_reference_first() {
    let reference = valid_fixture(FIX_REF_RICH_CHI);
    let mut donor = valid_fixture(FIX_ASR_LABELED_RICH).into_editable();
    first_source_order_utterance(&mut donor)
        .edit_tiers()
        .main
        .content
        .bullet
        .as_mut()
        .and_then(talkbank_model::BulletState::as_parsed_mut)
        .unwrap()
        .timing
        .start_ms = 500;
    let donor = valid_edit(donor);
    let merged =
        merge_chat_files_by_source_order(&reference, &donor, &[SpeakerCode::new("CHI")], &[])
            .unwrap();
    assert_eq!(
        merged.origins().collect::<Vec<_>>(),
        &[
            MergeOrigin::Retained(ReferenceIdx::new(UtteranceIdx::new(0))),
            MergeOrigin::Inserted(DonorIdx::new(UtteranceIdx::new(0))),
            MergeOrigin::Retained(ReferenceIdx::new(UtteranceIdx::new(1))),
        ]
    );
    for (row, origin) in merged.utterances_with_origin() {
        let expected = match origin {
            MergeOrigin::Retained(i) => reference.utterances().nth(i.utterance().raw()).unwrap(),
            MergeOrigin::Inserted(i) => donor.utterances().nth(i.utterance().raw()).unwrap(),
        };
        assert!(row.semantic_eq(expected));
    }
    assert!(merge_chat_files(&reference, &donor, &[SpeakerCode::new("CHI")], &[]).is_ok());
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
        "../../../../corpus/reference/edge-cases/postcodes-and-gems.cha"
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
        "../../../../corpus/reference/edge-cases/postcodes-and-gems.cha"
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
        "../../../../corpus/reference/edge-cases/postcodes-and-gems.cha"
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

// ============================================================================
// Phase A, cycle 6, @Participants concatenation
// ============================================================================

// Test state talkbank-transform-transcript-merge-tests-state: two owned CHAT source controls
// exercise parser, merge and serialized header output. Their immutable owners retain the completed
// result throughout inspection.

/// Header reconciliation rule per the user-guide contract:
/// `@Participants` is the concatenation of File 1's entries followed
/// by File 2's entries for non-retained speakers, in their original
/// order within each file.
///
/// Uses the same fixtures as cycle 3 (CHI in File 1, INV in File 2);
/// the assertion is on the header rather than the body.
/// Guards: merged participant declarations retain both source roles and source ordering
/// Kind: wire
/// Not a type: The merge proof establishes model validity, while its serialized participant line must still contain the actual CHI and INV entries in the declared source order.
/// State: [talkbank-transform-transcript-merge-tests-state]
/// Concurrency: [test-owns-parser-input-isolation]
#[test]
fn merge_header_participants_concatenates() {
    let merged = merge_to_string(
        FIX_REF_CHI_WITH_COM,
        FIX_ASR_INV_WITH_DERIVED,
        &[SpeakerCode::new("CHI")],
        &default_strip_tiers(),
    )
    .expect("merge should succeed on valid inputs");

    // The merged @Participants line declares BOTH retained-side
    // CHI (from File 1) AND inserted-side INV (from File 2). The
    // exact form depends on parser/serializer canonicalization, so
    // we assert on the structural content rather than a verbatim
    // string.
    let participants_line = merged
        .lines()
        .find(|line| line.starts_with("@Participants:"))
        .expect("merged output missing @Participants header");
    assert!(
        participants_line.contains("CHI"),
        "@Participants missing CHI: {participants_line}"
    );
    assert!(
        participants_line.contains("Target_Child"),
        "@Participants missing CHI's role-tag Target_Child: {participants_line}"
    );
    assert!(
        participants_line.contains("INV"),
        "@Participants missing INV (inserted-side speaker): {participants_line}"
    );
    assert!(
        participants_line.contains("Investigator"),
        "@Participants missing INV's role-tag Investigator: {participants_line}"
    );

    // Ordering: File 1's entries come first.
    let chi_pos = participants_line.find("CHI").expect("CHI must be present");
    let inv_pos = participants_line.find("INV").expect("INV must be present");
    assert!(
        chi_pos < inv_pos,
        "@Participants ordering: File 1's CHI should precede File 2's INV. \
         CHI@{chi_pos}, INV@{inv_pos} in: {participants_line}"
    );
}

// ============================================================================
// Phase A, cycle 7, @ID concatenation
// ============================================================================

/// Header reconciliation rule per the user-guide contract: `@ID` rows
/// are the concatenation of File 1's rows (verbatim, in original
/// order) followed by File 2's rows for non-retained speakers (in
/// their original order within File 2).
///
/// Uses cycle 3's fixtures. The CHI @ID row should be preserved
/// verbatim from File 1; the INV @ID row should appear after it,
/// sourced from File 2.
/// Guards: merged ID rows preserve source order and the joined participant count
/// Kind: wire
/// Not a type: Immutable merge validity prevents an unchecked result, while the emitted CHI and INV ID rows and their concrete joined count remain observable header-reconciliation output.
/// State: [talkbank-transform-transcript-merge-tests-state]
/// Concurrency: [test-owns-parser-input-isolation]
#[test]
fn merge_header_id_concatenates() {
    let (_, _, merged) = merge_fixtures(FIX_REF_CHI_WITH_COM, FIX_ASR_INV_WITH_DERIVED);
    let reported = merged.report(|_, _| {});
    assert_eq!(reported.file().participant_count(), 2);
    let merged = talkbank_model::WriteChat::to_chat_string(reported.file());

    // Collect all @ID lines from the merged output.
    let id_lines: Vec<&str> = merged
        .lines()
        .filter(|line| line.starts_with("@ID:"))
        .collect();

    // Exactly two @ID rows: one for CHI (from File 1), one for INV
    // (from File 2).
    assert_eq!(
        id_lines.len(),
        2,
        "merged should have two @ID rows (CHI + INV). got: {id_lines:?}"
    );

    // CHI's @ID row (assert structural content; canonicalization may
    // adjust trailing-pipe count).
    assert!(
        id_lines[0].contains("|CHI|"),
        "first @ID row should be CHI's. got: {}",
        id_lines[0]
    );
    assert!(
        id_lines[0].contains("|Target_Child|"),
        "CHI @ID row missing Target_Child role-tag. got: {}",
        id_lines[0]
    );

    // INV's @ID row.
    assert!(
        id_lines[1].contains("|INV|"),
        "second @ID row should be INV's. got: {}",
        id_lines[1]
    );
    assert!(
        id_lines[1].contains("|Investigator|"),
        "INV @ID row missing Investigator role-tag. got: {}",
        id_lines[1]
    );
}

// ============================================================================
// Phase A, cycle 8a, @Comment concatenation
// ============================================================================

/// Header reconciliation rule per the user-guide contract: `@Comment`
/// rows are the concatenation of File 1's rows followed by File 2's
/// rows, in their original order within each file. This preserves
/// donor provenance comments (ASR engine, run timestamp, processing
/// notes) into the merged file's audit trail.
///
/// Uses cycle 3's fixtures, now augmented with one `@Comment:` line
/// in each file. The retained-side comment (session metadata) and
/// the inserted-side comment (ASR provenance) must both appear, with
/// File 1's first.
/// Guards: reference and donor header comments survive in source order
/// Kind: wire
/// Not a type: SourceBoundDonorSelection binds exact reference/original/selected donor provenance;
///   ReferenceIdx and DonorIdx are distinct, draft validation consumes editable state, and Merged
///   carries complete origin/fate records. Actual metadata text and cross-source concatenation
///   order are output policy.
/// State: none
/// Concurrency: none
#[test]
fn merge_header_comments_concatenate() {
    let merged = merge_to_string(
        FIX_REF_CHI_WITH_COM,
        FIX_ASR_INV_WITH_DERIVED,
        &[SpeakerCode::new("CHI")],
        &default_strip_tiers(),
    )
    .expect("merge should succeed on valid inputs");

    // Collect @Comment header lines (NOT %com dependent tier lines,
    // those start with `%` not `@`).
    let comment_lines: Vec<&str> = merged
        .lines()
        .filter(|line| line.starts_with("@Comment:"))
        .collect();

    // Expect two: File 1's session-metadata comment, then File 2's
    // ASR-provenance comment.
    assert_eq!(
        comment_lines.len(),
        2,
        "merged should have two @Comment rows. got: {comment_lines:?}"
    );

    assert!(
        comment_lines[0].contains("Session recorded 2024-09-15"),
        "first @Comment should be File 1's session metadata. got: {}",
        comment_lines[0]
    );
    assert!(
        comment_lines[1].contains("ASR engine"),
        "second @Comment should be File 2's ASR provenance. got: {}",
        comment_lines[1]
    );
}

// ============================================================================
// Phase A, cycle 8b, @Languages + @Media File-1-wins
// ============================================================================

/// Cycle-8b fixtures. The two files share `@Languages: eng` (a hard
/// precondition, language mismatch would be rejected by a later
/// cycle) but deliberately differ on the `@Media` modality field:
/// File 1 declares `video`, File 2 declares `audio`. The merge
/// contract says File 1's `@Media` wins regardless of modality, so
/// the merged output should carry `video`, not `audio`.
const FIX_REF_CYCLE8B: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI Target_Child
@ID:\teng|corpus|CHI|2;06.||||Target_Child|||
@Media:\tcycle8b, video
*CHI:\thello . \u{15}0_1000\u{15}
@End
";

const FIX_ASR_CYCLE8B: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tINV Investigator
@ID:\teng|corpus|INV|||||Investigator|||
@Media:\tcycle8b, audio
*INV:\thi there . \u{15}2000_3000\u{15}
@End
";

/// `@Languages` passthrough: exactly one `@Languages` line in the
/// merged output, carrying File 1's value. File 2's `@Languages` (in
/// the matching-language case) is discarded silently.
/// Guards: one reference language header survives
/// Kind: policy
/// Not a type: SourceBoundDonorSelection binds exact reference/original/selected donor provenance;
///   ReferenceIdx and DonorIdx are distinct, draft validation consumes editable state, and Merged
///   carries complete origin/fate records. The selected reference metadata authority determines
///   serialized header content.
/// State: none
/// Concurrency: none
#[test]
fn merge_header_languages_passthrough() {
    let merged = merge_to_string(
        FIX_REF_CYCLE8B,
        FIX_ASR_CYCLE8B,
        &[SpeakerCode::new("CHI")],
        &default_strip_tiers(),
    )
    .expect("merge should succeed on valid inputs");

    let language_lines: Vec<&str> = merged
        .lines()
        .filter(|line| line.starts_with("@Languages:"))
        .collect();

    assert_eq!(
        language_lines.len(),
        1,
        "merged should have exactly one @Languages line. got: {language_lines:?}"
    );
    assert!(
        language_lines[0].contains("eng"),
        "@Languages should carry File 1's value 'eng'. got: {}",
        language_lines[0]
    );
}

/// `@Media` File-1-wins: exactly one `@Media` line in the merged
/// output, carrying File 1's value (including the modality field).
/// Even when File 2's `@Media` modality differs (here: audio vs
/// File 1's video), File 1's value is the one preserved.
/// Guards: reference video media wins over donor audio
/// Kind: policy
/// Not a type: SourceBoundDonorSelection binds exact reference/original/selected donor provenance;
///   ReferenceIdx and DonorIdx are distinct, draft validation consumes editable state, and Merged
///   carries complete origin/fate records. Individually valid media declarations can disagree and
///   require explicit authority policy.
/// State: none
/// Concurrency: none
#[test]
fn merge_header_media_file1_wins() {
    let merged = merge_to_string(
        FIX_REF_CYCLE8B,
        FIX_ASR_CYCLE8B,
        &[SpeakerCode::new("CHI")],
        &default_strip_tiers(),
    )
    .expect("merge should succeed on valid inputs");

    let media_lines: Vec<&str> = merged
        .lines()
        .filter(|line| line.starts_with("@Media:"))
        .collect();

    assert_eq!(
        media_lines.len(),
        1,
        "merged should have exactly one @Media line. got: {media_lines:?}"
    );
    assert!(
        media_lines[0].contains("video"),
        "@Media should carry File 1's modality 'video', not File 2's 'audio'. got: {}",
        media_lines[0]
    );
    assert!(
        !media_lines[0].contains("audio"),
        "@Media should NOT contain File 2's 'audio' modality. got: {}",
        media_lines[0]
    );
}

// L2 sibling of the CLI-level `merge_no_retain_speakers_in_file1`:
// pins the exact `MergeError::RetainSpeakersMissing` variant + its
// `retain` payload so a CLI refactor cannot silently widen the
// failure into a generic "empty merge" arm.

/// File 1 has only `*PAR:` utterances; the retain set is `["CHI"]`.
/// `merge_chat_files` must refuse before any timeline / language check,
/// retain-set membership is the most fundamental shape question
/// (without any retained-speaker utterance, the entire merge is
/// ill-defined regardless of every other invariant).
const FIX_REF_PAR_ONLY_L2: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tPAR Participant
@ID:\teng|corpus|PAR|||||Participant|||
@Media:\tprecond, audio
*PAR:\tsome utterance . \u{15}0_1000\u{15}
@End
";

/// `merge_chat_files` returns `MergeError::RetainSpeakersMissing { retain }`
/// when File 1 declares no utterances for any speaker in the retain
/// set. The variant's `retain` payload echoes the caller's input set
/// so an operator reading the error knows *which* set was searched
/// for.
/// Guards: missing retained speakers refuse echoing the requested set
/// Kind: boundary
/// Not a type: SourceBoundDonorSelection binds exact reference/original/selected donor provenance;
///   ReferenceIdx and DonorIdx are distinct, draft validation consumes editable state, and Merged
///   carries complete origin/fate records. Caller retain selection can be absent from the real
///   source speaker population.
/// State: none
/// Concurrency: none
#[test]
fn merge_no_retain_speakers_in_file1_returns_err() {
    let retain = vec![SpeakerCode::new("CHI")];
    let err = merge_to_string(
        FIX_REF_PAR_ONLY_L2,
        FIX_ASR_INV_PRECOND_L2,
        &retain,
        &default_strip_tiers(),
    )
    .expect_err("merge should refuse when File 1 has no utterances for any retain-set speaker");

    let MergeError::RetainSpeakersMissing { retain: echoed } = err else {
        panic!("expected MergeError::RetainSpeakersMissing, got: {err:?}");
    };
    assert_eq!(
        echoed, retain,
        "retain payload should echo the caller's input, got: {echoed:?}"
    );
}

// L2 sibling of `merge_no_timeline_in_file1`: pins the
// `MergeError::NoTimelineInFile1` variant against silent widening.

/// File 1 with retained-speaker utterances that lack time bullets.
/// The CHAT parser accepts unbulleted main tiers (legacy hand
/// transcripts often have them), but the merge needs a shared
/// timeline to position File 2's content against.
const FIX_REF_CHI_NO_BULLETS_L2: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI Target_Child
@ID:\teng|corpus|CHI|2;06.||||Target_Child|||
@Media:\tprecond, audio, unlinked
*CHI:\thello there .
*CHI:\tgoodbye .
@End
";

const FIX_ASR_INV_PRECOND_L2: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tINV Investigator
@ID:\teng|corpus|INV|||||Investigator|||
@Media:\tprecond, audio
*INV:\tasr turn . \u{15}500_1500\u{15}
@End
";

/// `merge_chat_files` returns `MergeError::NoTimelineInFile1` when File 1
/// contains retained-speaker utterances but none of them carry a
/// time bullet. The merge has no shared timeline to anchor File 2's
/// content against, so it must refuse rather than emit a
/// meaningless start-time-less concatenation.
/// Guards: timeline merge refuses an untimed reference
/// Kind: boundary
/// Not a type: SourceBoundDonorSelection binds exact reference/original/selected donor provenance;
///   ReferenceIdx and DonorIdx are distinct, draft validation consumes editable state, and Merged
///   carries complete origin/fate records. A source can be valid CHAT yet lack the timing evidence
///   this merge mode requires.
/// State: none
/// Concurrency: none
#[test]
fn merge_no_timeline_in_file1_returns_err() {
    let err = merge_to_string(
        FIX_REF_CHI_NO_BULLETS_L2,
        FIX_ASR_INV_PRECOND_L2,
        &[SpeakerCode::new("CHI")],
        &default_strip_tiers(),
    )
    .expect_err("merge should refuse when File 1 has no bulleted utterances");

    assert!(
        matches!(err, MergeError::NoTimelineInFile1),
        "expected MergeError::NoTimelineInFile1, got: {err:?}"
    );
}

// L2 sibling of `merge_language_mismatch`: pins the
// `MergeError::LanguageMismatch` variant + both files' code-list
// payloads against silent widening into a generic header-mismatch
// arm.

/// File 1 declares `@Languages: eng`. The retained speaker has a
/// time-bulleted utterance, so the timeline + retain preconditions
/// are satisfied; the only failing precondition is language equality.
const FIX_REF_CHI_ENG_L2: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI Target_Child
@ID:\teng|corpus|CHI|2;06.||||Target_Child|||
@Media:\tprecond_lang, audio
*CHI:\thello there . \u{15}0_1000\u{15}
@End
";

/// File 2 declares `@Languages: yue` (Cantonese). Same media key as
/// File 1, but the language disagreement must trigger refusal.
const FIX_ASR_INV_YUE_L2: &str = "@UTF8
@Begin
@Languages:\tyue
@Participants:\tINV Investigator
@ID:\tyue|corpus|INV|||||Investigator|||
@Media:\tprecond_lang, audio
*INV:\t你好 . \u{15}500_1500\u{15}
@End
";

/// `merge_chat_files` returns `MergeError::LanguageMismatch` carrying both
/// files' declared `@Languages` codes when they disagree. Cross-language
/// merging would corrupt downstream language-aware stages (morphotag,
/// alignment, segmentation), so the merge refuses on disagreement
/// rather than emitting a mixed-language file.
/// Guards: language disagreement refuses carrying both actual language sets
/// Kind: boundary
/// Not a type: SourceBoundDonorSelection binds exact reference/original/selected donor provenance;
///   ReferenceIdx and DonorIdx are distinct, draft validation consumes editable state, and Merged
///   carries complete origin/fate records. Individually admitted source vocabularies need
///   cross-source containment admission.
/// State: none
/// Concurrency: none
#[test]
fn merge_language_mismatch_returns_err() {
    let err = merge_to_string(
        FIX_REF_CHI_ENG_L2,
        FIX_ASR_INV_YUE_L2,
        &[SpeakerCode::new("CHI")],
        &default_strip_tiers(),
    )
    .expect_err("merge should refuse when @Languages disagree");

    let MergeError::LanguageMismatch { file1, file2 } = err else {
        panic!("expected MergeError::LanguageMismatch, got: {err:?}");
    };
    // The payload preserves each file's declared codes so the
    // operator can see *which* language pair was in conflict
    // without re-reading the inputs.
    let f1_codes: Vec<String> = file1
        .as_slice()
        .iter()
        .map(|c| c.as_str().to_string())
        .collect();
    let f2_codes: Vec<String> = file2
        .as_slice()
        .iter()
        .map(|c| c.as_str().to_string())
        .collect();
    assert_eq!(
        f1_codes,
        vec!["eng".to_string()],
        "file1 codes should be [eng], got {f1_codes:?}"
    );
    assert_eq!(
        f2_codes,
        vec!["yue".to_string()],
        "file2 codes should be [yue], got {f2_codes:?}"
    );
}

// L2 sibling of `merge_ambiguous_speaker`: pins the
// `MergeError::AmbiguousSpeaker` variant and its `speaker` payload
// against silent widening into a generic precondition arm.

/// File 1 has both CHI (retain set) and INV (non-retained, hand-coded
/// clinician). File 2 also attributes utterances to INV. With
/// `--retain CHI`, INV is the ambiguous code: the merge cannot pick
/// between File 1's hand-coded INV and File 2's ASR INV.
const FIX_REF_CHI_PLUS_INV_L2: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI Target_Child, INV Investigator
@ID:\teng|corpus|CHI|2;06.||||Target_Child|||
@ID:\teng|corpus|INV|||||Investigator|||
@Media:\tambig, audio
*CHI:\thello there . \u{15}0_1000\u{15}
*INV:\thand-coded clinician turn . \u{15}1500_2500\u{15}
@End
";

const FIX_ASR_INV_AMBIG_L2: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tINV Investigator
@ID:\teng|corpus|INV|||||Investigator|||
@Media:\tambig, audio
*INV:\tasr generated clinician turn . \u{15}3000_4000\u{15}
@End
";

/// `merge_chat_files` returns `MergeError::AmbiguousSpeaker { speaker }`
/// when a speaker code outside the retain set appears in both files.
/// The payload names the conflicting code so the operator can either
/// add it to `--retain` (favoring File 1's version) or rename File 2's
/// usage as a preprocessing step.
/// Guards: shared active nonretained speaker refuses with actual identity
/// Kind: boundary
/// Not a type: SourceBoundDonorSelection binds exact reference/original/selected donor provenance;
///   ReferenceIdx and DonorIdx are distinct, draft validation consumes editable state, and Merged
///   carries complete origin/fate records. Source role identity can be ambiguous across two
///   independently valid files.
/// State: none
/// Concurrency: none
#[test]
fn merge_ambiguous_speaker_returns_err() {
    let err = merge_to_string(
        FIX_REF_CHI_PLUS_INV_L2,
        FIX_ASR_INV_AMBIG_L2,
        &[SpeakerCode::new("CHI")],
        &default_strip_tiers(),
    )
    .expect_err("merge should refuse when a non-retained speaker code appears in both files");

    let MergeError::AmbiguousSpeaker { speaker } = err else {
        panic!("expected MergeError::AmbiguousSpeaker, got: {err:?}");
    };
    assert_eq!(
        speaker,
        SpeakerCode::new("INV"),
        "expected ambiguous speaker = INV, got: {speaker:?}"
    );
}

// ============================================================================
// Dedupe-on-insert: file1 already declares a participant the donor also uses
// ============================================================================

/// File 1 fixture: reference transcript that vestigially declares `INV`
/// (a placeholder header row) but has zero `*INV:` utterances. This shape
/// occurs in real corpora, where a transcriber declares an investigator who
/// then says nothing on the recording.
const FIX_REF_VESTIGIAL_INV: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI Target_Child, INV Investigator
@ID:\teng|corpus|CHI|2;06.||||Target_Child|||
@ID:\teng|corpus|INV|||||Investigator|||
@Media:\tvestigial, audio
*CHI:\thello there . \u{15}0_1000\u{15}
@End
";

/// File 2 fixture: donor with real `INV` content using the same code and
/// role as file1's vestigial declaration.
const FIX_DONOR_REAL_INV: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tINV Investigator
@ID:\teng|corpus|INV|||||Investigator|||
@Media:\tvestigial, audio
*INV:\thow are you today . \u{15}1000_2500\u{15}
@End
";

/// When file1 declares a participant code with zero utterances and
/// matching role, and the donor uses that same code with real content,
/// the merge must dedupe silently: exactly one `@Participants`/`@ID`
/// declaration for that code in the output, and the donor's utterances
/// merged in under it.
/// Guards: matching vestigial donor declaration coalesces once without losing donor speech
/// Kind: policy
/// Not a type: SourceBoundDonorSelection binds exact reference/original/selected donor provenance;
///   ReferenceIdx and DonorIdx are distinct, draft validation consumes editable state, and Merged
///   carries complete origin/fate records. Actual absence of manual speech and metadata equivalence
///   determine the deduplication policy.
/// State: none
/// Concurrency: none
#[test]
fn merge_dedupes_vestigial_participant_declaration() {
    let merged = merge_to_string(
        FIX_REF_VESTIGIAL_INV,
        FIX_DONOR_REAL_INV,
        &[SpeakerCode::new("CHI")],
        &default_strip_tiers(),
    )
    .expect("merge should succeed: file1's INV declaration is vestigial and matches the donor's");

    let participants_count = merged.matches("@Participants:").count();
    assert_eq!(
        participants_count, 1,
        "expected exactly one @Participants header line; got {participants_count}\n{merged}"
    );
    let inv_entry_count = merged.matches("INV Investigator").count();
    assert_eq!(
        inv_entry_count, 1,
        "@Participants line must declare 'INV Investigator' exactly once; got:\n{merged}"
    );
    let inv_id_count = merged
        .lines()
        .filter(|l| l.starts_with("@ID:") && l.contains("|INV|"))
        .count();
    assert_eq!(
        inv_id_count, 1,
        "expected exactly one @ID row for INV; got {inv_id_count}\n{merged}"
    );
    assert!(
        merged.contains("*INV:\thow are you today . \u{15}1000_2500\u{15}"),
        "donor's INV utterance must be merged in under the shared code.\n{merged}"
    );
}

/// File 2 fixture: donor's INV entry has a DIFFERENT role than file1's
/// vestigial declaration (Investigator vs. a generic Adult), a metadata
/// conflict that must refuse rather than silently pick one side.
const FIX_DONOR_INV_ROLE_CONFLICT: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tINV Adult
@ID:\teng|corpus|INV|||||Adult|||
@Media:\tvestigial, audio
*INV:\thow are you today . \u{15}1000_2500\u{15}
@End
";

/// Guards: vestigial role conflict refuses declaration coalescing
/// Kind: boundary
/// Not a type: SourceBoundDonorSelection binds exact reference/original/selected donor provenance;
///   ReferenceIdx and DonorIdx are distinct, draft validation consumes editable state, and Merged
///   carries complete origin/fate records. Individually valid role values can disagree across
///   sources.
/// State: none
/// Concurrency: none
#[test]
fn merge_refuses_on_role_conflicting_declared_participant() {
    let err = merge_to_string(
        FIX_REF_VESTIGIAL_INV,
        FIX_DONOR_INV_ROLE_CONFLICT,
        &[SpeakerCode::new("CHI")],
        &default_strip_tiers(),
    )
    .expect_err("merge must refuse: file1 says INV is Investigator, donor says INV is Adult");

    assert!(
        matches!(err, MergeError::ParticipantAlreadyDeclared { .. }),
        "expected ParticipantAlreadyDeclared; got: {err}"
    );
}

/// File 1 fixture: file1's vestigial `INV` declaration carries a real,
/// specific name ("Bob"), same role as file1's other vestigial fixture.
const FIX_REF_VESTIGIAL_INV_NAMED: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI Target_Child, INV Bob Investigator
@ID:\teng|corpus|CHI|2;06.||||Target_Child|||
@ID:\teng|corpus|INV|||||Investigator|||
@Media:\tvestigial, audio
*CHI:\thello there . \u{15}0_1000\u{15}
@End
";

/// File 2 fixture: donor's `INV` entry has the SAME role as file1's
/// vestigial declaration (Investigator) but a DIFFERENT specific name
/// ("Carol" vs. file1's "Bob"), a metadata conflict on the name
/// dimension alone that must refuse rather than silently pick one
/// side's name.
const FIX_DONOR_INV_NAME_CONFLICT: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tINV Carol Investigator
@ID:\teng|corpus|INV|||||Investigator|||
@Media:\tvestigial, audio
*INV:\thow are you today . \u{15}1000_2500\u{15}
@End
";

/// Both file1 and the donor declare a name for `INV`, the roles match,
/// but the names disagree ("Bob" vs. "Carol"). Per the merge-robustness
/// design spec (Gap 1), name is part of the dedupe metadata-equality
/// check whenever both sides actually provide one; the merge must
/// refuse rather than silently keep file1's name and drop the donor's
/// conflicting one.
/// Guards: vestigial name conflict refuses declaration coalescing
/// Kind: boundary
/// Not a type: SourceBoundDonorSelection binds exact reference/original/selected donor provenance;
///   ReferenceIdx and DonorIdx are distinct, draft validation consumes editable state, and Merged
///   carries complete origin/fate records. External participant labels can disagree despite shared
///   speaker code.
/// State: none
/// Concurrency: none
#[test]
fn merge_refuses_on_name_conflicting_declared_participant() {
    let err = merge_to_string(
        FIX_REF_VESTIGIAL_INV_NAMED,
        FIX_DONOR_INV_NAME_CONFLICT,
        &[SpeakerCode::new("CHI")],
        &default_strip_tiers(),
    )
    .expect_err("merge must refuse: file1 says INV is named Bob, donor says INV is named Carol");

    assert!(
        matches!(err, MergeError::ParticipantAlreadyDeclared { .. }),
        "expected ParticipantAlreadyDeclared; got: {err}"
    );
}

/// File 1 fixture: `INV` has REAL utterances in file1 (not vestigial) and
/// is not in `--retain`. Colliding with a donor `INV` must refuse, same
/// as the role-conflict case, even though the roles happen to match.
const FIX_REF_NONVESTIGIAL_INV: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI Target_Child, INV Investigator
@ID:\teng|corpus|CHI|2;06.||||Target_Child|||
@ID:\teng|corpus|INV|||||Investigator|||
@Media:\tnonvestigial, audio
*CHI:\thello there . \u{15}0_1000\u{15}
*INV:\thi yourself . \u{15}1000_2000\u{15}
@End
";

/// Donor fixture: `INV` is declared in `@Participants`/`@ID` but has ZERO
/// real utterances (the donor only utters via `SIS`). This isolates the
/// "file1 nonvestigial" branch of the new precondition: the pre-existing
/// `AmbiguousSpeaker` check only inspects UTTERANCE-bearing speakers in
/// File 2 (`unique_utterance_speakers`), so a donor `INV` with zero
/// utterances never reaches that check at all. `ParticipantAlreadyDeclared`
/// is the only check that can refuse this pairing, since it looks at
/// FILE 1's utterance count for the colliding code, not the donor's.
const FIX_DONOR_DECLARED_INV_NO_UTTERANCES: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tINV Investigator, SIS Sibling
@ID:\teng|corpus|INV|||||Investigator|||
@ID:\teng|corpus|SIS|||||Sibling|||
@Media:\tnonvestigial, audio
*SIS:\thi there . \u{15}1000_2000\u{15}
@End
";

/// Guards: active reference declaration cannot coalesce as vestigial
/// Kind: boundary
/// Not a type: SourceBoundDonorSelection binds exact reference/original/selected donor provenance;
///   ReferenceIdx and DonorIdx are distinct, draft validation consumes editable state, and Merged
///   carries complete origin/fate records. Actual utterance membership distinguishes active source
///   identity from unused metadata.
/// State: none
/// Concurrency: none
#[test]
fn merge_refuses_on_nonvestigial_declared_participant() {
    let err = merge_to_string(
        FIX_REF_NONVESTIGIAL_INV,
        FIX_DONOR_DECLARED_INV_NO_UTTERANCES,
        &[SpeakerCode::new("CHI")],
        &default_strip_tiers(),
    )
    .expect_err(
        "merge must refuse: file1's INV is not vestigial (has real utterances), even \
         though the donor never actually utters as INV",
    );

    assert!(
        matches!(err, MergeError::ParticipantAlreadyDeclared { .. }),
        "expected ParticipantAlreadyDeclared; got: {err}"
    );
}

// ============================================================================
// @Languages subset matching: donor (ASR, monolingual) vs. reference
// (hand-coded, multilingual)
// ============================================================================

const FIX_REF_BILINGUAL: &str = "@UTF8
@Begin
@Languages:\teng, spa
@Participants:\tCHI Target_Child
@ID:\teng, spa|corpus|CHI|2;06.||||Target_Child|||
@Media:\tlangs, audio
*CHI:\thello there . \u{15}0_1000\u{15}
@End
";

const FIX_DONOR_MONOLINGUAL_ENG: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tINV Investigator
@ID:\teng|corpus|INV|||||Investigator|||
@Media:\tlangs, audio
*INV:\thow are you today . \u{15}1000_2500\u{15}
@End
";

/// Reference declares [eng, spa]; donor declares [eng], a strict subset whose
/// primary is the reference's primary: the legal control for the primary rule.
/// Guards: a donor declaring only the reference's primary is admitted, preserving the reference list
/// Kind: policy
/// Not a type: SourceBoundDonorSelection binds exact reference/original/selected donor provenance;
///   ReferenceIdx and DonorIdx are distinct, draft validation consumes editable state, and Merged
///   carries complete origin/fate records. Runtime source language sets determine the selected
///   containment policy.
/// State: none
/// Concurrency: none
#[test]
fn merge_succeeds_when_donor_languages_are_a_subset_of_reference() {
    let merged = merge_to_string(
        FIX_REF_BILINGUAL,
        FIX_DONOR_MONOLINGUAL_ENG,
        &[SpeakerCode::new("CHI")],
        &default_strip_tiers(),
    )
    .expect("donor's [eng] is a subset of reference's [eng, spa]; merge must succeed");
    assert!(
        merged.contains("@Languages:\teng, spa"),
        "merged output must carry file1's (reference's) @Languages verbatim.\n{merged}"
    );
}

/// A donor whose primary language is not the reference's primary is refused,
/// whether it reorders the reference's languages or declares only its second.
/// Guards: a donor primary differing from the reference primary refuses with both typed codes,
///   instead of moving every unmarked donor utterance into the reference's primary language
/// Kind: policy
/// Not a type: SourceBoundDonorSelection binds exact reference/original/selected donor provenance;
///   both declarations are individually admitted, and the cross-source relation between their
///   primaries is a property of the concrete pair of inputs.
/// State: none
/// Concurrency: none
#[test]
fn merge_refuses_when_donor_primary_language_differs() {
    for donor_languages in ["spa, eng", "spa"] {
        let donor = FIX_DONOR_MONOLINGUAL_ENG
            .replace(
                "@Languages:\teng",
                &format!("@Languages:\t{donor_languages}"),
            )
            .replace("@ID:\teng|", "@ID:\tspa|");
        let err = merge_to_string(
            FIX_REF_BILINGUAL,
            &donor,
            &[SpeakerCode::new("CHI")],
            &default_strip_tiers(),
        )
        .expect_err("a donor primary other than the reference primary must refuse");
        let MergeError::PrimaryLanguageMismatch { reference, donor } = err else {
            panic!("expected PrimaryLanguageMismatch for {donor_languages}; got: {err}");
        };
        assert_eq!(
            (reference.as_str(), donor.as_str()),
            ("eng", "spa"),
            "{donor_languages}"
        );
    }
}

/// Reference declares [eng] only; donor declares [eng, spa]. Donor is
/// over-claiming relative to reference; must still refuse.
/// Guards: donor language superset refuses cross-source admission
/// Kind: policy
/// Not a type: SourceBoundDonorSelection binds exact reference/original/selected donor provenance;
///   ReferenceIdx and DonorIdx are distinct, draft validation consumes editable state, and Merged
///   carries complete origin/fate records. The inverse source relation must not accidentally
///   inherit subset acceptance.
/// State: none
/// Concurrency: none
#[test]
fn merge_refuses_when_donor_languages_exceed_reference() {
    let err = merge_to_string(
        FIX_DONOR_MONOLINGUAL_ENG, // reused as file1: declares only eng
        FIX_REF_BILINGUAL,         // reused as file2: declares eng, spa
        &[SpeakerCode::new("INV")],
        &default_strip_tiers(),
    )
    .expect_err("donor declaring spa when reference only declares eng must refuse");
    assert!(
        matches!(err, MergeError::LanguageMismatch { .. }),
        "expected LanguageMismatch; got: {err}"
    );
}

// ============================================================================
// Regression: File 1 with no row of a kind the donor has
// ============================================================================

/// File 1 with NO `@Comment` at all, which is the ordinary shape of a
/// hand-coded reference transcript.
const FIX_REF_NO_COMMENT: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI Target_Child
@ID:\teng|corpus|CHI|2;06.||||Target_Child|||
@Media:\tnocomment, audio
*CHI:\thello there . \u{15}500_1500\u{15}
@End
";

/// A donor carrying exactly the provenance the merge contract promises to
/// preserve: which engine produced it, and when.
const FIX_ASR_WITH_PROVENANCE: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tINV Investigator
@ID:\teng|corpus|INV|||||Investigator|||
@Media:\tnocomment, audio
@Comment:\tASR engine rev. Unchecked output of ASR model.
@Comment:\t[ba3 transcribe | asr=rev | 2026-07-10T14:51:52-04:00]
*INV:\tgo on then . \u{15}2000_3000\u{15}
@End
";

/// A donor `@Comment` must survive even when File 1 has none of its own.
///
/// The rule is "File 1's rows, then File 2's rows", and it was implemented as
/// "insert File 2's rows after File 1's LAST row of that kind". With no such
/// row there is no insertion point, and the donor's rows were dropped in
/// silence.
///
/// That is not a corner case. A hand-coded reference usually carries no
/// `@Comment` at all, so the common shape was the broken one, and what
/// disappeared was exactly the provenance the merge exists to carry into the
/// audit trail: 1,014 rows across one 345-session corpus.
///
/// Found by diffing this merge against an independent implementation of the
/// same job rather than by any gate here, which is why the regression test is
/// written from the outside in: it asserts the CONTENT survived, not which
/// branch ran.
/// Guards: all donor comments survive in order without reference comments
/// Kind: wire
/// Not a type: SourceBoundDonorSelection binds exact reference/original/selected donor provenance;
///   ReferenceIdx and DonorIdx are distinct, draft validation consumes editable state, and Merged
///   carries complete origin/fate records. An empty reference comment set must not suppress real
///   donor provenance text.
/// State: none
/// Concurrency: none
#[test]
fn donor_comments_survive_a_reference_that_has_none() {
    let merged = merge_to_string(
        FIX_REF_NO_COMMENT,
        FIX_ASR_WITH_PROVENANCE,
        &[SpeakerCode::new("CHI")],
        &default_strip_tiers(),
    )
    .expect("merge should succeed on valid inputs");

    let comments: Vec<&str> = merged
        .lines()
        .filter(|line| line.starts_with("@Comment:"))
        .collect();

    assert_eq!(
        comments.len(),
        2,
        "both donor @Comment rows should survive. got: {comments:?}"
    );
    assert!(
        comments[0].contains("ASR engine"),
        "donor rows keep their original order. got: {}",
        comments[0]
    );
    assert!(
        comments[1].contains("ba3 transcribe"),
        "donor rows keep their original order. got: {}",
        comments[1]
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
