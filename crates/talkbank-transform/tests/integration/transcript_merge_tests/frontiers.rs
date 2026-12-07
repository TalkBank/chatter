//! Gem placement, draft review, and the evidence behind frontier decisions.

use super::*;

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

/// Guards: both ordering modes place equal-start speech reference first and
///   record the selected source and output ordinals on the donor receipt.
/// Kind: policy
/// Not a type: Only an emitted reference row can supply an order guess's
///   coordinates. The equal-start predicate and tie convention depend on the
///   actual intervals and must agree across both public ordering modes.
/// State: An authored pair with a tied onset. Both modes share the same parsed inputs.
/// Concurrency: Each invocation owns the merge outputs.
#[test]
fn equal_starts_record_reference_first_in_both_ordering_modes() {
    let reference = valid_fixture(FIX_REF_RICH_CHI);
    let donor = valid_fixture(&FIX_ASR_LABELED_RICH.replace("3500_4800", "5000_5200"));
    let retain = [SpeakerCode::new("CHI")];
    let strip = default_strip_tiers();
    for merged in [
        merge_chat_files(&reference, &donor, &retain, &strip),
        merge_chat_files_by_source_order(&reference, &donor, &retain, &strip),
    ] {
        let merged = merged.expect("both modes admit the actual equal-start pair");
        assert_eq!(
            merged.origins().collect::<Vec<_>>(),
            [
                MergeOrigin::Retained(reference_idx(0)),
                MergeOrigin::Retained(reference_idx(1)),
                MergeOrigin::Inserted(donor_idx(0)),
            ]
        );
        let [OrderDecision::Guess(guess)] = merged.utterances()[2].order_decisions() else {
            panic!("one equal-start guess on the donor utterance");
        };
        assert_eq!(
            (guess.reference(), guess.reference_output(), guess.basis()),
            (
                reference_idx(1),
                output_idx(1),
                GuessBasis::EqualStart { start_ms: 5000 }
            )
        );
    }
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
