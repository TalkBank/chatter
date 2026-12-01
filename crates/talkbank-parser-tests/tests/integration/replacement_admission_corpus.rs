//! Public replacement and word-timing admission over spec/reference CHAT.
use talkbank_model::ReadChatFile as _;
use talkbank_model::WriteChat;
use talkbank_model::model::TranscriptName;
use talkbank_model::{ChatParser, ErrorCode};
use talkbank_parser::{
    AdmittedDisposition, RemovalCause, RemovedTier, ReplacementTiers, TreeSitterParser,
    WordTimingPlan,
};

/// One line per removal receipt: domain, source span, recovery, cause and the
/// codes that cost the tier. Stable structured output for a snapshot.
fn receipt_inventory(removed: &[RemovedTier]) -> String {
    removed
        .iter()
        .map(|tier| {
            let (cause, diagnostics) = match tier.cause() {
                RemovalCause::Selected => ("Selected", &[][..]),
                RemovalCause::OwnLowering { diagnostics, .. } => ("OwnLowering", &diagnostics[..]),
                RemovalCause::LocatedValidation { diagnostics } => {
                    ("LocatedValidation", &diagnostics[..])
                }
                RemovalCause::UnattributedValidation { diagnostics } => {
                    ("UnattributedValidation", &diagnostics[..])
                }
            };
            let codes: Vec<_> = diagnostics.iter().map(|d| d.code.as_str()).collect();
            format!(
                "{:?} {}..{} recovery={} {cause} {codes:?}",
                tier.tier(),
                tier.span().start(),
                tier.span().end(),
                tier.had_syntax_recovery(),
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The codes of the validation diagnostics bound to one removed tier.
fn located_codes(removed: &RemovedTier) -> Vec<ErrorCode> {
    match removed.cause() {
        RemovalCause::LocatedValidation { diagnostics } => {
            diagnostics.iter().map(|d| d.code).collect()
        }
        other @ (RemovalCause::Selected
        | RemovalCause::OwnLowering { .. }
        | RemovalCause::UnattributedValidation { .. }) => {
            panic!("expected a located validation cause, found {other:?}")
        }
    }
}

/// Guards: word-only timing removal retains named pending observations, consuming regeneration completion returns fresh pending, complete or refused model evidence, and a parse holding recovery is refused an editable model, so it cannot enter a regeneration draft.
/// Kind: contract
/// Not a type: actual recovered and reversed source intervals determine removal receipts, W110 depends on stored spelling, and the edited bytes and model determine whether complete construction remains pending or fails.
/// State: one immutable public timing reference and its source-timing/fault derivatives supply actual parser input. Local drafts, native parsers and diagnostic sinks exercise completion without writes.
/// Concurrency: [immutable-input-owned-models]
#[test]
fn word_only_regeneration_carries_linkage_until_complete_validation() {
    let parser = TreeSitterParser::new().expect("grammar loads");
    let reference = include_str!("../../../../corpus/reference/tiers/wor.cha");
    let timed = parser
        .admit_word_timing_plan(reference, TranscriptName::Anonymous, |_| {
            WordTimingPlan::Preserve
        })
        .expect("timed reference is admitted");
    let word_only = reference
        .replace(" . \u{15}100_600\u{15}", " .")
        .replace(" ? \u{15}700_1200\u{15}", " ?")
        .replace(" . \u{15}2000_2400\u{15}", " .");
    let retained = parser
        .admit_word_timing_plan(&word_only, TranscriptName::Anonymous, |_| {
            WordTimingPlan::PreferRetained
        })
        .expect("valid word-only timing is retained");
    assert!(matches!(
        retained.into_disposition(),
        AdmittedDisposition::Preserved(_)
    ));

    // One word bullet the grammar can only recover: only that tier is
    // removed, and the timing the other two retain satisfies the linkage, so
    // the disposition is a complete replacement rather than regeneration.
    let one_corrupt = word_only.replacen("100_300", "invalid", 1);
    let admitted = parser
        .admit_word_timing_plan(&one_corrupt, TranscriptName::Anonymous, |_| {
            WordTimingPlan::PreferRetained
        })
        .expect("retained word timing keeps the document complete");
    assert_eq!(admitted.removed_tiers().len(), 1);
    assert!(matches!(
        admitted.into_disposition(),
        AdmittedDisposition::Replaced(_)
    ));

    // Every word tier faulty: the first recovers, the other two carry a
    // reversed bullet (E362). Removing all three discards the file's only
    // timing, so the result is pending regeneration.
    let corrupt =
        one_corrupt
            .replacen("700_800", "800_700", 1)
            .replacen("2000_2400", "2400_2000", 1);
    let admitted = parser
        .admit_word_timing_plan(&corrupt, TranscriptName::Anonymous, |_| {
            WordTimingPlan::PreferRetained
        })
        .expect("source timing permits pending regeneration");
    let AdmittedDisposition::Regenerating(pending) = admitted.into_disposition() else {
        panic!("removing the only timing cannot issue complete validity");
    };
    assert_eq!(pending.parsed_source().source(), corrupt);
    insta::assert_snapshot!(
        "every_word_tier_faulty_removal_receipts",
        receipt_inventory(pending.removed_tiers())
    );
    let [recovered, reversed @ ..] = pending.removed_tiers() else {
        panic!("every word tier is removed");
    };
    assert!(recovered.had_syntax_recovery());
    assert!(matches!(
        recovered.cause(),
        RemovalCause::OwnLowering { diagnostics, .. } if !diagnostics.is_empty()
    ));
    assert_eq!(reversed.len(), 2);
    for tier in reversed {
        assert_eq!(located_codes(tier), [ErrorCode::TimestampBackwards]);
    }
    assert!(
        pending
            .document()
            .utterances()
            .all(|u| u.wor_tier().is_none())
    );
    assert_eq!(
        pending.document().media_header(),
        timed.document().media_header()
    );
    assert!(
        !pending
            .pending_file()
            .obligation()
            .header_location()
            .span()
            .is_none()
    );
    // Mutation first consumes pending admission. Completing without added timing
    // produces a freshly checked pending snapshot, then a real main-tier bullet
    // makes the next complete construction ready.
    let pending_file = pending
        .into_pending_file()
        .into_editable()
        .complete(&talkbank_model::NullErrorSink)
        .expect("an unchanged timing draft remains structurally admissible");
    let talkbank_model::validation::TimingRegenerationAdmission::Pending(pending_file) =
        pending_file
    else {
        panic!("no timing was added to the first completed draft");
    };
    let bullet = timed
        .document()
        .utterances()
        .next()
        .expect("the reference has a timed utterance")
        .main
        .content
        .bullet
        .clone()
        .expect("reference timing is present");
    let mut draft = pending_file.into_editable();
    let utterance = draft
        .document_mut()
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
            talkbank_model::Line::Utterance(utterance) => Some(utterance),
            talkbank_model::Line::Header(_) => None,
        })
        .expect("retained speech is present");
    utterance.edit_tiers().main.content.bullet = Some(bullet.clone());
    let completed = draft
        .complete(&talkbank_model::NullErrorSink)
        .expect("actual timing completes construction admission");
    let talkbank_model::validation::TimingRegenerationAdmission::Ready(completed) = completed
    else {
        panic!("the retained media declaration now has actual timing");
    };
    assert_eq!(
        completed
            .document()
            .utterances()
            .next()
            .unwrap()
            .main
            .content
            .bullet,
        Some(bullet)
    );

    assert!(
        completed
            .document()
            .utterances()
            .all(|utterance| utterance.parse_health()
                == talkbank_model::model::ParseHealthState::Constructed)
    );

    for fault in [
        corrupt.replace("hello world .", "<hello world ."),
        corrupt.replace("@End", "%mor:\tn|extra n|other .\n@End"),
        corrupt.replace("@End", "@Media:\tother, audio\n@End"),
    ] {
        assert!(
            parser
                .admit_word_timing_plan(&fault, TranscriptName::Anonymous, |_| {
                    WordTimingPlan::PreferRetained
                })
                .is_err(),
            "pending timing must not excuse another fault"
        );
    }
    // Fixed removal does not carry source timing obligations and remains strict.
    assert!(
        parser
            .admit_replacing_tiers(
                &word_only,
                ReplacementTiers::WordTiming,
                TranscriptName::Anonymous
            )
            .is_err()
    );

    // Named retained-structure admission must keep an unrelated warning while
    // E544 stays an obligation, not a filtered diagnostic or output permission.
    // The unchanged reference declares `wor`; the caller's stored spelling
    // differs only in case, exactly the W110 spec's named-media condition.
    let name = TranscriptName::Named(
        talkbank_model::model::FileStem::from_stem("WOR").expect("stored name"),
    );
    let named = parser
        .admit_word_timing_plan(&corrupt, name, |_| WordTimingPlan::PreferRetained)
        .expect("the named warning does not prevent pending regeneration");
    let AdmittedDisposition::Regenerating(named) = named.into_disposition() else {
        panic!("the named document still owes its only timing");
    };
    assert_eq!(named.parsed_source().source(), corrupt);
    let [warning] = named.pending_file().diagnostics() else {
        panic!("retained admission keeps exactly the named-media warning");
    };
    assert_eq!(warning.code.as_str(), "W110");
    assert!(matches!(
        warning.location,
        talkbank_model::DiagnosticLocation::Known { .. }
    ));
    let warning = warning.clone();
    let before = named
        .document()
        .unvalidated_text()
        .into_unvalidated_string();
    assert_eq!(named.pending_file().name(), name);
    let draft = named.into_pending_file().into_editable();
    assert_eq!(draft.name(), name);
    let completed = draft
        .complete(&talkbank_model::NullErrorSink)
        .expect("named regeneration keeps its original validation identity");
    let talkbank_model::validation::TimingRegenerationAdmission::Pending(pending_file) = completed
    else {
        panic!("the unchanged named model still owes timing");
    };
    assert_eq!(
        pending_file
            .document()
            .unvalidated_text()
            .into_unvalidated_string(),
        before
    );
    assert_eq!(pending_file.diagnostics(), [warning]);
    assert_eq!(pending_file.name(), name);
    let mut draft = pending_file.into_editable();
    *draft.document_mut().lines_mut() = Vec::new().into();
    let failure = draft
        .complete(&talkbank_model::NullErrorSink)
        .expect_err("the edited empty model fails full construction validation");
    let talkbank_model::validation::TimingRegenerationFailure::Validation(failure) = failure else {
        panic!("empty structure is a validation refusal without parser recovery");
    };
    assert_eq!(failure.name(), name);
    assert!(failure.document().lines().is_empty());
    assert!(!failure.diagnostics().is_empty());

    // A parse holding recovery has no editable model, so it can never be
    // placed in a regeneration draft: the refusal keeps the same read-only
    // model, whose view cannot be copied into a file.
    let errors = talkbank_model::ErrorCollector::new();
    let recovered = ChatParser::parse_chat_file(&parser, &corrupt, 0, &errors)
        .into_option()
        .expect("raw file parsing retains malformed word-tier source");
    assert!(errors.has_errors());
    let recovered_text = recovered.unvalidated_text().into_unvalidated_string();
    let refused = recovered
        .into_editable()
        .expect_err("a recovered parse has no editable model");
    assert_eq!(
        refused.file().unvalidated_text().into_unvalidated_string(),
        recovered_text
    );
}

/// Guards: complete, partial and drifted valid timing remain byte-preserved.
/// Kind: contract
/// Not a type: header admission selects a concrete retain-all or deferred route. Retain-all has an uninhabited deferred type, while only the deferred owner can retain pending lines. The three concrete reference timing layouts must still survive native lowering and serialization with their original optional bullets.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn adaptive_word_plan_retains_complete_partial_and_drifted_valid_timing() {
    let parser = TreeSitterParser::new().expect("grammar loads");
    let reference = include_str!("../../../../corpus/reference/tiers/wor.cha");
    let partial = reference.replacen("hello \u{15}100_300\u{15}", "hello", 1);
    let drifted = include_str!("../../../../corpus/reference/tiers/wor-drift.cha");
    for input in [reference, partial.as_str(), drifted] {
        let admitted = parser
            .admit_word_timing_plan(input, TranscriptName::Anonymous, |_| {
                WordTimingPlan::PreferRetained
            })
            .expect("valid timing must be retained, not only complete timing");
        assert_eq!(admitted.selection(), None);
        assert!(admitted.removed_tiers().is_empty());
        assert_eq!(
            admitted
                .document()
                .unvalidated_text()
                .into_unvalidated_string(),
            input
        );
        assert!(matches!(
            admitted.into_disposition(),
            AdmittedDisposition::Preserved(_)
        ));
    }
}

/// Guards: one recovered word tier is removed with its source-bound receipt while neighboring timings survive.
/// Kind: contract
/// Not a type: Tree-sitter recovery of the invalid bullet bytes determines the concrete removal span and the two remaining timed utterances.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn adaptive_word_plan_removes_only_the_recovered_word_tier() {
    let parser = TreeSitterParser::new().expect("grammar loads");
    let reference = include_str!("../../../../corpus/reference/tiers/wor.cha");
    let input = reference.replacen("100_300", "invalid", 1);
    let admitted = parser
        .admit_word_timing_plan(&input, TranscriptName::Anonymous, |_| {
            WordTimingPlan::PreferRetained
        })
        .expect("word recovery is wholly inside one concrete tier");
    assert_eq!(admitted.selection(), Some(ReplacementTiers::WordTiming));
    let [removed] = admitted.removed_tiers() else {
        panic!("only the recovered tier is removed");
    };
    assert!(removed.had_syntax_recovery());
    assert!(input[removed.span().to_range()].starts_with("%wor:\thello \u{15}invalid"));
    assert!(matches!(removed.cause(), RemovalCause::OwnLowering { .. }));
    assert_eq!(
        admitted
            .document()
            .utterances()
            .filter(|u| u.wor_tier().is_some())
            .count(),
        2
    );
    assert!(
        admitted
            .document()
            .utterances()
            .all(|u| u.parse_health().permits_validation())
    );
    assert_eq!(admitted.parsed_source().source(), input);
    assert!(matches!(
        admitted.into_disposition(),
        AdmittedDisposition::Replaced(_)
    ));
    assert!(
        parser
            .admit_word_timing_plan(&input, TranscriptName::Anonymous, |_| {
                WordTimingPlan::Preserve
            })
            .is_err(),
        "preservation has no recovery exemption"
    );
}

/// Guards: word recovery grants no exemption for malformed main text, extra morphology or duplicate media.
/// Kind: contract
/// Not a type: the three unrelated external source mutations must still fail their retained parser or semantic rules after the adaptive plan removes the corrupt word tier.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn adaptive_word_plan_never_exempts_retained_source_faults() {
    let parser = TreeSitterParser::new().expect("grammar loads");
    let reference = include_str!("../../../../corpus/reference/tiers/wor.cha");
    let word_recovery = reference.replacen("100_300", "invalid", 1);
    for input in [
        word_recovery.replace("hello world .", "<hello [/] world ."),
        word_recovery.replace("@End", "%mor:\tnoun|extra noun|other .\n@End"),
        word_recovery.replace("@End", "@Media:\tother, audio\n@End"),
    ] {
        assert!(
            parser
                .admit_word_timing_plan(&input, TranscriptName::Anonymous, |_| {
                    WordTimingPlan::PreferRetained
                })
                .is_err(),
            "the word plan must retain every unrelated fault"
        );
    }
}

/// A nonpositive `%wor` bullet is E362. The adaptive plan removes only the tier
/// that carries it and retains the other two timed tiers; preservation has no
/// exemption.
/// Guards: nonpositive intervals remove only their own word tier and retain E362 removal evidence.
/// Kind: contract
/// Not a type: the concrete reversed and zero-length interval bytes determine source attribution and the exact E362 finding that the private repair phase must carry.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn a_nonpositive_word_interval_removes_only_its_own_tier() {
    let parser = TreeSitterParser::new().expect("grammar loads");
    let reference = include_str!("../../../../corpus/reference/tiers/wor.cha");
    for interval in ["300_100", "100_100"] {
        let input = reference.replacen("100_300", interval, 1);
        let admitted = parser
            .admit_word_timing_plan(&input, TranscriptName::Anonymous, |_| {
                WordTimingPlan::PreferRetained
            })
            .expect("the faulty word tier is removed, the rest retained");
        assert_eq!(admitted.selection(), Some(ReplacementTiers::WordTiming));
        let [removed] = admitted.removed_tiers() else {
            panic!("only the tier with the nonpositive bullet is removed");
        };
        assert!(
            input[removed.span().to_range()].starts_with(&format!("%wor:\thello \u{15}{interval}"))
        );
        assert_eq!(located_codes(removed), [ErrorCode::TimestampBackwards]);
        assert!(removed.cause().diagnostics().iter().all(|d| {
            removed
                .span()
                .contains_span(d.location.span().expect("located diagnostic"))
        }));
        assert_eq!(
            admitted
                .document()
                .utterances()
                .filter(|u| u.wor_tier().is_some())
                .count(),
            2
        );
        let retained = admitted
            .document()
            .unvalidated_text()
            .into_unvalidated_string();
        assert!(!retained.contains("%wor:\thello"));
        assert!(retained.contains("%wor:\thow \u{15}700_800\u{15}"));
        assert!(matches!(
            admitted.into_disposition(),
            AdmittedDisposition::Replaced(_)
        ));
        assert!(
            parser
                .admit_word_timing_plan(&input, TranscriptName::Anonymous, |_| {
                    WordTimingPlan::Preserve
                })
                .is_err(),
            "preservation cannot exempt a nonpositive interval"
        );
    }
}

/// A fault located outside every word tier is a retained fault: removing word
/// tiers never exempts it, even when a word tier was also at fault.
/// Guards: a retained fault survives word-tier repair after its E362 cause disappears.
/// Kind: contract
/// Not a type: model revalidation must discover the remaining morphology or header defect in the actual reduced source structure instead of repeating a removed timing finding.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn a_fault_outside_any_word_tier_still_refuses() {
    let parser = TreeSitterParser::new().expect("grammar loads");
    let reference = include_str!("../../../../corpus/reference/tiers/wor.cha");
    let reversed = reference.replacen("100_300", "300_100", 1);
    for input in [
        reversed.replace("@End", "%mor:\tnoun|extra noun|other .\n@End"),
        reversed.replace("@End", "@Media:\tother, audio\n@End"),
    ] {
        let failure = parser
            .admit_word_timing_plan(&input, TranscriptName::Anonymous, |_| {
                WordTimingPlan::PreferRetained
            })
            .expect_err("a retained fault refuses admission");
        assert!(!failure.has_internal_failure());
        assert!(
            failure
                .diagnostics()
                .iter()
                .all(|d| d.code != ErrorCode::TimestampBackwards),
            "the word tier at fault was removed before the refusal"
        );
    }
}

/// A duplicated `%wor` tier is E401 at the duplicate's own span: only the
/// duplicate is removed, and the original tier stays in its position.
/// Guards: duplicate timing removes the second tier and preserves the original source order.
/// Kind: contract
/// Not a type: the repeated tier bytes have equal content but distinct source spans, so actual validation attribution must select the second occurrence.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn a_duplicate_word_tier_removes_only_the_duplicate() {
    let parser = TreeSitterParser::new().expect("grammar loads");
    let reference = include_str!("../../../../corpus/reference/tiers/wor.cha");
    let tier = "%wor:\thello \u{15}100_300\u{15} world \u{15}300_600\u{15} .\n";
    let input = reference.replacen(tier, &format!("{tier}{tier}"), 1);
    let admitted = parser
        .admit_word_timing_plan(&input, TranscriptName::Anonymous, |_| {
            WordTimingPlan::PreferRetained
        })
        .expect("the duplicate is removed, the original retained");
    let [removed] = admitted.removed_tiers() else {
        panic!("only the duplicate is removed");
    };
    let second = input.find(tier).map(|first| first + tier.len());
    assert_eq!(Some(removed.span().start()), second);
    assert_eq!(located_codes(removed), [ErrorCode::DuplicateDependentTier]);
    assert_eq!(
        admitted
            .document()
            .unvalidated_text()
            .into_unvalidated_string(),
        reference
    );
}

/// Guards: comment and explanation tiers retain their positions around word timing.
/// Kind: contract
/// Not a type: typed tier variants retain identity while lowering and rendering must preserve the concrete interleaving of the external comment, word and explanation lines.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn adaptive_word_plan_preserves_dependent_tier_order() {
    let parser = TreeSitterParser::new().expect("grammar loads");
    let reference = include_str!("../../../../corpus/reference/tiers/wor.cha");
    let input = reference
        .replacen("%wor:\thello", "%com:\tbefore timing\n%wor:\thello", 1)
        .replacen("*MOT:", "%exp:\tafter timing\n*MOT:", 1);
    let admitted = parser
        .admit_word_timing_plan(&input, TranscriptName::Anonymous, |_| {
            WordTimingPlan::PreferRetained
        })
        .expect("typed comment tiers remain in their original order");
    assert_eq!(
        admitted
            .document()
            .unvalidated_text()
            .into_unvalidated_string(),
        input
    );
    assert_eq!(admitted.selection(), None);
}

/// Guards: selected incomplete morphology is removed before retained-input validation.
/// Kind: contract
/// Not a type: the E305 morphology-terminator example must actually lose its selected CST tier before model validation can complete.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn replacement_admission_removes_incomplete_morphology_before_retained_validation() {
    let input =
        include_str!("../../../../spec/rules/E305/delete-only-the-morphology-terminator.cha");
    let parser = TreeSitterParser::new().expect("grammar loads");
    let admitted = parser
        .admit_replacing_tiers(
            input,
            ReplacementTiers::Morphosyntax,
            TranscriptName::Anonymous,
        )
        .expect("retained source is valid without the replaced morphology");
    assert_eq!(admitted.removed_tiers().len(), 1);
    assert!(
        admitted
            .document()
            .utterances()
            .all(|u| u.mor_tier().is_none())
    );
}

/// Guards: word-timing replacement retains the malformed morphology refusal.
/// Kind: contract
/// Not a type: the selection type names a domain while the E305 source bytes determine that a different domain still contains the parser fault.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn replacement_admission_does_not_exempt_a_retained_morphology_tier() {
    let input =
        include_str!("../../../../spec/rules/E305/delete-only-the-morphology-terminator.cha");
    let parser = TreeSitterParser::new().expect("grammar loads");
    assert!(
        parser
            .admit_replacing_tiers(
                input,
                ReplacementTiers::WordTiming,
                TranscriptName::Anonymous,
            )
            .is_err()
    );
}

/// Guards: orphaned GRA removal preserves the independently specified main-tier output.
/// Kind: contract
/// Not a type: the E604 example must render the exact retained headers and speech after its concrete grammar tier is removed.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn replacement_admission_removes_orphaned_grammar_without_changing_main_tier() {
    let input = include_str!("../../../../spec/rules/E604/gra-without-mor.cha");
    let parser = TreeSitterParser::new().expect("grammar loads");
    let admitted = parser
        .admit_replacing_tiers(
            input,
            ReplacementTiers::Morphosyntax,
            TranscriptName::Anonymous,
        )
        .expect("orphaned grammar is actually removed");
    assert_eq!(admitted.removed_tiers().len(), 1);
    assert!(
        admitted
            .document()
            .utterances()
            .all(|u| u.gra_tier().is_none())
    );
    insta::assert_snapshot!(admitted.valid_file().to_chat_string(), @"
    @UTF8
    @Begin
    @Languages:\teng
    @Participants:\tCHI Target_Child
    @ID:\teng|corpus|CHI|||||Target_Child|||
    *CHI:\thello world .
    @End
    ");
}

/// Guards: Both replacement domains preserve retained structural and
///   control-character diagnostics, including misleading generated-tier labels
///   and lines too broken to be read as a `%mor` tier: a stray `%` before
///   `%mor:` (E324) and a `%mor` label with no colon or tab (E316) refuse the
///   file under `Morphosyntax` too, so a regenerating caller (BA3 morphotag)
///   cannot repair them by removing `%mor`.
/// Kind: contract
/// Not a type: The removal selector can only name typed tiers. The actual
///   retrace, primary-tier punctuation, control characters and unreadable
///   tier lines still determine the failure produced from their source bytes,
///   and which lines the grammar reads as a `%mor` tier is the grammar's.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn replacement_admission_preserves_retained_source_diagnostics() {
    let parser = TreeSitterParser::new().expect("grammar loads");
    let references = [
        (
            include_str!("../../../../spec/rules/E342/an-angle-group-with-no-annotation.cha"),
            "E342",
        ),
        (
            include_str!(
                "../../../../spec/rules/E370/a-tab-inside-main-tier-speech-is-a-structural-error.cha"
            ),
            "E370",
        ),
        (
            include_str!("../../../../spec/rules/E315/control-character-on-a-mor-like-tier.cha"),
            "E315",
        ),
        (
            include_str!("../../../../spec/rules/E315/control-character-on-a-gra-like-tier.cha"),
            "E315",
        ),
        (
            include_str!("../../../../spec/rules/E324/stray-percent-before-a-tier.cha"),
            "E324",
        ),
        (
            include_str!(
                "../../../../spec/rules/E241/xx-before-an-utterance-with-a-broken-mor-tier.cha"
            ),
            "E316",
        ),
    ];
    for (input, code) in references {
        for selection in [ReplacementTiers::Morphosyntax, ReplacementTiers::WordTiming] {
            let failure = parser
                .admit_replacing_tiers(input, selection, TranscriptName::Anonymous)
                .expect_err("retained source faults refuse admission");
            assert!(
                failure
                    .diagnostics()
                    .iter()
                    .any(|finding| finding.code.as_str() == code),
                "{selection:?} must retain {code}"
            );
        }
    }
}

/// Guards: selected morphology recovery retains a removal receipt and healthy remaining speech.
/// Kind: contract
/// Not a type: the actual E702 CST recovery must lie wholly within the removed morphology span before the retained source can receive parser-health evidence.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn replacement_admission_discards_only_source_bound_morphology_recovery() {
    let input = include_str!("../../../../spec/rules/E702/pos-with-no-lemma.cha");
    let parser = TreeSitterParser::new().expect("grammar loads");
    let admitted = parser
        .admit_replacing_tiers(
            input,
            ReplacementTiers::Morphosyntax,
            TranscriptName::Anonymous,
        )
        .expect("recovery is wholly inside the removed morphology tier");
    assert_eq!(admitted.removed_tiers().len(), 1);
    assert!(admitted.removed_tiers()[0].had_syntax_recovery());
    assert_eq!(admitted.parsed_source().source(), input);
    assert!(
        admitted
            .document()
            .utterances()
            .all(|u| u.parse_health().permits_validation())
    );
}

/// Guards: word-tier removal preserves the three reference main-tier bullets.
/// Kind: contract
/// Not a type: the typed selection cannot establish that actual source lowering removes all three word tiers while preserving each separate main-tier timing payload.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn replacement_admission_removes_word_timing_but_preserves_main_timing() {
    let input = include_str!("../../../../corpus/reference/tiers/wor.cha");
    let parser = TreeSitterParser::new().expect("grammar loads");
    let admitted = parser
        .admit_replacing_tiers(
            input,
            ReplacementTiers::WordTiming,
            TranscriptName::Anonymous,
        )
        .expect("retained main timing is valid");
    assert_eq!(admitted.removed_tiers().len(), 3);
    assert!(
        admitted
            .document()
            .utterances()
            .all(|u| u.wor_tier().is_none())
    );
    assert!(
        admitted
            .document()
            .utterances()
            .all(|u| u.main.content.bullet.is_some())
    );
}

/// Guards: both replacement domains retain the concrete E501 duplicate-header finding.
/// Kind: contract
/// Not a type: the header rule judges the actual duplicate declarations outside selected dependent tiers and must retain its diagnostic through the public failure adapter.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn replacement_admission_preserves_header_refusal() {
    let input = include_str!("../../../../spec/rules/E501/second-media.cha");
    let parser = TreeSitterParser::new().expect("grammar loads");
    for selection in [ReplacementTiers::Morphosyntax, ReplacementTiers::WordTiming] {
        let failure = parser
            .admit_replacing_tiers(input, selection, TranscriptName::Anonymous)
            .expect_err("duplicate retained media headers remain invalid");
        assert!(!failure.has_internal_failure());
        assert!(
            failure
                .diagnostics()
                .iter()
                .any(|d| d.code.as_str() == "E501")
        );
    }
}

/// Guards: planning observes all parsed headers and carries the selected morphology removal.
/// Kind: contract
/// Not a type: FnOnce and consuming plan admission constrain invocation and phase order. Native lowering must still supply the actual Languages and End headers and preserve the selected and preservation source outcomes.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn planned_admission_observes_complete_headers_and_selected_source() {
    let input =
        include_str!("../../../../spec/rules/E305/delete-only-the-morphology-terminator.cha");
    let parser = TreeSitterParser::new().expect("grammar loads");
    let admitted = parser
        .admit_planned_tiers(input, TranscriptName::Anonymous, |headers| {
            assert!(
                headers
                    .iter()
                    .any(|h| matches!(h, talkbank_model::Header::Languages { .. }))
            );
            assert!(
                headers
                    .iter()
                    .any(|h| matches!(h, talkbank_model::Header::End))
            );
            Some(ReplacementTiers::Morphosyntax)
        })
        .expect("selected morphology is removed");
    assert_eq!(admitted.selection(), Some(ReplacementTiers::Morphosyntax));
    assert_eq!(admitted.parsed_source().source(), input);
    assert_eq!(admitted.removed_tiers().len(), 1);
    assert!(
        parser
            .admit_planned_tiers(input, TranscriptName::Anonymous, |_| None)
            .is_err()
    );
}

/// Guards: a preservation plan retains exact source, all timing tiers and original-source admission.
/// Kind: contract
/// Not a type: the private disposition constructors establish capability separation while real lowering and serialization must preserve the three timed source tiers and their complete bytes.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn planned_preservation_retains_the_complete_reference_document() {
    let input = include_str!("../../../../corpus/reference/tiers/wor.cha");
    let parser = TreeSitterParser::new().expect("grammar loads");
    let admitted = parser
        .admit_planned_tiers(input, TranscriptName::Anonymous, |_| None)
        .expect("whole reference is valid");
    assert_eq!(admitted.selection(), None);
    assert!(admitted.removed_tiers().is_empty());
    assert_eq!(
        admitted
            .document()
            .utterances()
            .filter(|u| u.wor_tier().is_some())
            .count(),
        3
    );
    assert_eq!(admitted.valid_file().to_chat_string(), input);
    let AdmittedDisposition::Preserved(preserved) = admitted.into_disposition() else {
        panic!("a preservation plan must retain original-source admission");
    };
    assert_eq!(preserved.source(), input);
    assert_eq!(
        preserved
            .document()
            .unvalidated_text()
            .into_unvalidated_string(),
        input
    );
}

/// Guards: selection yields a replaced disposition even when no source tier matches.
/// Kind: contract
/// Not a type: the semantic selection policy distinguishes choosing removal from observing whether either concrete reference actually contains a removable tier.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn selected_replacement_cannot_acquire_original_source_admission() {
    let parser = TreeSitterParser::new().expect("grammar loads");
    let input = include_str!("../../../../corpus/reference/languages/eng-conversation.cha");
    // Selecting removal is distinct from certifying the original bytes, even
    // when this source has no tier matching the selected operation.
    let admitted = parser
        .admit_replacing_tiers(
            input,
            ReplacementTiers::WordTiming,
            TranscriptName::Anonymous,
        )
        .expect("retained document is valid");
    assert!(admitted.removed_tiers().is_empty());
    assert!(matches!(
        admitted.into_disposition(),
        AdmittedDisposition::Replaced(_)
    ));

    let input = include_str!("../../../../corpus/reference/tiers/wor.cha");
    let admitted = parser
        .admit_replacing_tiers(
            input,
            ReplacementTiers::WordTiming,
            TranscriptName::Anonymous,
        )
        .expect("retained document is valid");
    assert_eq!(admitted.removed_tiers().len(), 3);
    assert!(matches!(
        admitted.into_disposition(),
        AdmittedDisposition::Replaced(_)
    ));
}

/// Guards: planned removal preserves independent retrace and header refusals.
/// Kind: contract
/// Not a type: the planning callback can choose morphology removal but the E342 and E501 source examples still require their own unrelated runtime admission decisions.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn planned_removal_still_refuses_retained_recovery_and_header_faults() {
    let parser = TreeSitterParser::new().expect("grammar loads");
    for input in [
        include_str!("../../../../spec/rules/E342/an-angle-group-with-no-annotation.cha"),
        include_str!("../../../../spec/rules/E501/second-media.cha"),
    ] {
        assert!(
            parser
                .admit_planned_tiers(input, TranscriptName::Anonymous, |_| {
                    Some(ReplacementTiers::Morphosyntax)
                })
                .is_err()
        );
    }
}

/// Guards: the never-timed alignment route a downstream aligner (BA3) takes, as it takes it:
///   word-timing admission refuses a linked transcript with no timing by validation, with E544
///   alone and no incomplete parse; that refusal is then admitted for timing regeneration as
///   Pending, both through the consuming `InvalidModel::into_timing_regeneration` (reached by
///   `ValidationFailure::classify`) and through the older `into_unchecked` then
///   `validate_for_timing_regeneration` sequence, which must check an unknown-provenance model
///   as a construction rather than refuse it as incomplete. The same transcript with a second
///   invalidity beside E544 (an undeclared speaker) is refused by both routes with that
///   invalidity, so the route defers only E544. A recovered parse never reaches the route
///   (word-timing admission refuses it as a retained parse), and a recovered parse has no
///   editable model, so it never reaches validation or either sequence.
/// Kind: contract
/// Not a type: the route is the composition of a real parse, the removal plan, validation and
///   timing admission; only real input shows which outcome each file draws.
/// State: one authored E544 example and its recovered derivative supply actual parser input;
///   native parsers are local.
/// Concurrency: [immutable-input-owned-models]
#[test]
fn a_never_timed_transcript_is_admitted_pending_and_a_recovered_one_is_refused() {
    use talkbank_model::validation::{
        ClassifiedFailure, TimingRegenerationAdmission, ValidationFailure,
    };
    use talkbank_model::{ErrorCollector, NullErrorSink, ParseOutcome};
    use talkbank_parser::ReplacementFailure;

    /// The two routes from a validation refusal to timing admission.
    #[derive(Clone, Copy, Debug)]
    enum Route {
        /// The consuming transition, which keeps the observed provenance.
        Consuming,
        /// Release the model unchecked, then admit it for timing.
        Unchecked,
    }
    fn admit(
        route: Route,
        failure: ValidationFailure,
    ) -> Result<TimingRegenerationAdmission, ValidationFailure> {
        match route {
            Route::Consuming => match failure.classify() {
                ClassifiedFailure::Invalid(model) => {
                    model.into_timing_regeneration(&ErrorCollector::new())
                }
                ClassifiedFailure::Internal(failure) | ClassifiedFailure::Incomplete(failure) => {
                    Err(failure)
                }
            },
            // The old route, kept as a contract until downstream adopts
            // `classify`; deprecated for new callers.
            #[allow(deprecated)]
            Route::Unchecked => failure.into_unchecked().validate_for_timing_regeneration(
                &ErrorCollector::new(),
                TranscriptName::Anonymous,
            ),
        }
    }

    let parser = TreeSitterParser::new().expect("grammar loads");
    let never_timed = include_str!("../../../../spec/rules/E544/audio-without-timing.cha");
    let prefer_retained = |_: &[&talkbank_model::Header]| WordTimingPlan::PreferRetained;
    let damaged = never_timed.replace("hello world .", "hello [: wor@] .");
    let also_invalid = never_timed.replace("*CHI:\thello", "*MOT:\thello");
    assert_ne!(
        also_invalid, never_timed,
        "the fixture names CHI's utterance"
    );

    for route in [Route::Consuming, Route::Unchecked] {
        // E544 and an undeclared speaker: regeneration defers only E544.
        let Err(ReplacementFailure::Validation(doubly)) = parser.admit_word_timing_plan(
            &also_invalid,
            TranscriptName::Anonymous,
            prefer_retained,
        ) else {
            panic!("an untimed transcript with an undeclared speaker is refused by validation");
        };
        assert!(!doubly.has_incomplete_parse());
        let refused_codes = |failure: &ValidationFailure| {
            failure
                .diagnostics()
                .iter()
                .filter(|diagnostic| diagnostic.is_error())
                .map(|diagnostic| diagnostic.code)
                .collect::<Vec<_>>()
        };
        assert!(refused_codes(&doubly).contains(&ErrorCode::MediaLinkageWithoutTiming));
        let other: Vec<_> = refused_codes(&doubly)
            .into_iter()
            .filter(|code| *code != ErrorCode::MediaLinkageWithoutTiming)
            .collect();
        assert!(!other.is_empty(), "a second invalidity beside E544");
        match admit(route, doubly) {
            Ok(_) => panic!("{route:?}: a second invalidity is not deferred"),
            Err(refusal) => assert_eq!(
                refused_codes(&refusal)
                    .into_iter()
                    .filter(|code| *code != ErrorCode::MediaLinkageWithoutTiming)
                    .collect::<Vec<_>>(),
                other,
                "{route:?}: refused for the other invalidity"
            ),
        }

        let Err(ReplacementFailure::Validation(clean)) =
            parser.admit_word_timing_plan(never_timed, TranscriptName::Anonymous, prefer_retained)
        else {
            panic!("a linked transcript with no timing is refused by validation");
        };
        assert!(!clean.has_incomplete_parse());
        assert_eq!(
            clean
                .diagnostics()
                .iter()
                .filter(|diagnostic| diagnostic.is_error())
                .map(|diagnostic| diagnostic.code)
                .collect::<Vec<_>>(),
            [ErrorCode::MediaLinkageWithoutTiming]
        );
        let admitted = admit(route, clean);
        assert!(
            matches!(admitted, Ok(TimingRegenerationAdmission::Pending(_))),
            "{route:?}: a never-timed transcript is admitted pending its timing: {:?}",
            admitted.err()
        );

        // A recovered parse of the same file has no editable model, so it
        // never reaches validation or either route.
        let ParseOutcome::Parsed(recovered) =
            ChatParser::parse_chat_file(&parser, &damaged, 0, &NullErrorSink)
        else {
            panic!("the damaged file parses leniently");
        };
        let refused = recovered
            .into_editable()
            .expect_err("a recovered parse has no editable model");
        assert_eq!(refused.recovered().label(), "*CHI", "{route:?}");
    }

    let recovered =
        parser.admit_word_timing_plan(&damaged, TranscriptName::Anonymous, prefer_retained);
    assert!(
        matches!(recovered, Err(ReplacementFailure::RetainedParse { .. })),
        "a recovered parse is refused before validation: {:?}",
        recovered.err()
    );
}
