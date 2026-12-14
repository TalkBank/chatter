//! Public timing-edit transitions over admitted canonical merge inputs.

use super::*;
use talkbank_model::ReadChatFile as _;
use talkbank_model::model::Bullet;
use talkbank_transform::transcript_merge::{
    BulletEdit, BulletEditError, CallerEditReason, MergeDraft, OutputIdx, TerminalBulletOutcome,
    merge_chat_files_with_donor_selection_draft,
};

/// The caller reason these tests give: a timing the test chose. The merge
/// stores it and never reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Chosen;

impl CallerEditReason for Chosen {
    fn stored_name(&self) -> &'static str {
        "chosen"
    }
}

/// Output position `n` of a merged draft.
fn output(n: usize) -> OutputIdx {
    OutputIdx::new(UtteranceIdx::new(n))
}

/// An output position past every draft's last utterance.
fn past_the_end() -> OutputIdx {
    output(usize::MAX)
}

/// The timing a replacement record holds; a withdrawal here is a test failure.
fn replaced(edit: &BulletEdit<Chosen>) -> talkbank_model::model::WrittenTiming {
    match edit.outcome() {
        TerminalBulletOutcome::Replaced(timing) => timing,
        TerminalBulletOutcome::Withdrawn => panic!("expected a replacement, found a withdrawal"),
    }
}

fn reference(path: &str) -> ErrorFreeChatFile<talkbank_model::validation::ValidChatFile> {
    let path = talkbank_parser_tests::repo_paths::workspace_root().join(path);
    let source = std::fs::read_to_string(&path).expect("canonical reference");
    let parser = TreeSitterParser::new().expect("parser");
    strict_parse(parser.parse_chat_file(&source))
        .expect("reference parses")
        .align()
        .validated(
            RuleSelection::new(),
            &NullErrorSink,
            TranscriptName::for_path(&path),
        )
        .expect("reference validates")
}

fn draft(source: &impl talkbank_model::ErrorFreeDocument) -> MergeDraft<Chosen> {
    let parents = source
        .document()
        .utterances()
        .enumerate()
        .map(|(i, _)| DonorIdx::new(UtteranceIdx::new(i)))
        .collect();
    let selection = SourceBoundDonorSelection::bind(source, source, source, parents)
        .expect("identity source selection");
    merge_chat_files_with_donor_selection_draft(
        &selection,
        &source.document().unique_utterance_speakers(),
        &[],
    )
    .expect("retained speech draft")
}

// Test state talkbank-parser-tests-merge-timing-corpus-state: canonical timed and untimed CHAT
// files are read to supply the original intervals and speech. Each test owns its parser and draft.

/// Guards: timing edits retain assembled and latest intervals, restore original values, and leave the source untouched.
/// Kind: contract
/// Not a type: MergeDraft restricts edits to timing, while numeric replacement, restoration and failed-index transactionality remain admission behavior.
/// State: [talkbank-parser-tests-merge-timing-corpus-state]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn reference_merge_timing_edits_preserve_original_and_latest_evidence() {
    let source = reference("corpus/reference/content/media-bullets.cha");
    let before = source.to_chat_string();
    let originals: Vec<_> = source
        .utterances()
        .map(|u| {
            u.main
                .content
                .bullet
                .clone()
                .expect("timed reference turn")
                .into_parsed()
                .expect("valid reference timing")
        })
        .collect();
    assert_eq!(originals.len(), 2);
    let mut edited = draft(&source);
    let origins = edited.origins().collect::<Vec<_>>();
    // Apply in reverse order: reporting is by output ordinal, not edit order.
    for i in [1, 0] {
        let timing = originals[i].timing;
        edited
            .set_terminal_bullet(
                output(i),
                Bullet::new(
                    talkbank_model::Location::Unlocated,
                    timing.start_ms,
                    timing.end_ms + 10,
                ),
                Chosen,
            )
            .expect("replace existing timing");
    }
    let latest = Bullet::new(
        talkbank_model::Location::Unlocated,
        originals[0].timing.start_ms,
        originals[0].timing.end_ms + 20,
    );
    edited
        .set_terminal_bullet(output(0), latest.clone(), Chosen)
        .expect("repeat edit");
    let records: Vec<_> = edited.bullet_edits().collect();
    assert_eq!(records.len(), 2);
    for (i, (position, record)) in records.iter().enumerate() {
        assert_eq!(*position, output(i));
        assert_eq!(record.assembled(), originals[i].timing);
    }
    assert_eq!(replaced(records[0].1), latest.timing);
    // Each edit's reason is kept: the repeated edit of output 0 holds two.
    assert_eq!(records[0].1.reasons().len(), 2);
    assert_eq!(
        replaced(records[1].1).end_ms,
        originals[1].timing.end_ms + 10
    );
    assert_eq!(edited.origins().collect::<Vec<_>>(), origins);

    // Refusal is transactional even after successful edits.
    let edited_before = edited.file().unvalidated_text().into_unvalidated_string();
    assert_eq!(
        edited.set_terminal_bullet(past_the_end(), latest, Chosen),
        Err(BulletEditError::NoSuchUtterance {
            output: past_the_end()
        })
    );
    assert_eq!(
        edited.file().unvalidated_text().into_unvalidated_string(),
        edited_before
    );
    assert_eq!(edited.bullet_edits().count(), 2);

    edited
        .set_terminal_bullet(output(0), originals[0].clone(), Chosen)
        .expect("restore original");
    assert_eq!(
        edited
            .bullet_edits()
            .map(|(position, _)| position)
            .collect::<Vec<_>>(),
        vec![output(1)]
    );
    let accepted = edited.validate().expect("edited draft still validates");
    let accepted_edits: Vec<_> = accepted.bullet_edits().collect();
    assert_eq!(accepted_edits.len(), 1);
    assert_eq!(accepted_edits[0].0, output(1));
    assert_eq!(accepted_edits[0].1.assembled(), originals[1].timing);
    assert_eq!(
        replaced(accepted_edits[0].1).end_ms,
        originals[1].timing.end_ms + 10
    );
    let reported = accepted.report(|_, _| panic!("retain-all drops no speech"));
    assert_eq!(reported.file().utterances().count(), originals.len());

    let mut restored = draft(&source);
    // Merge assembly preserves opening comments from both sources. Editing
    // must restore that assembled draft, not pretend merging is idempotent.
    let assembled_before = restored.file().unvalidated_text().into_unvalidated_string();
    restored
        .set_terminal_bullet(
            output(0),
            Bullet::new(
                talkbank_model::Location::Unlocated,
                originals[0].timing.start_ms,
                originals[0].timing.end_ms + 10,
            ),
            Chosen,
        )
        .expect("edit");
    restored
        .set_terminal_bullet(output(0), originals[0].clone(), Chosen)
        .expect("restore");
    assert_eq!(restored.bullet_edits().count(), 0);
    assert_eq!(
        restored.file().unvalidated_text().into_unvalidated_string(),
        assembled_before
    );
    assert_eq!(source.to_chat_string(), before, "source is never rewritten");
}

/// Guards: an attempted timing replacement on untimed speech preserves the draft and its origin receipts.
/// Kind: boundary
/// Not a type: the supplied output ordinal and the source's absent terminal bullet must be evaluated before a timing edit is admitted.
/// State: [talkbank-parser-tests-merge-timing-corpus-state]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn reference_merge_timing_refusal_preserves_untimed_speech() {
    let source = reference("corpus/reference/core/basic-conversation.cha");
    let timed = reference("corpus/reference/content/media-bullets.cha");
    let replacement = timed
        .utterances()
        .next()
        .expect("timed turn")
        .main
        .content
        .bullet
        .clone()
        .expect("recorded bullet")
        .into_parsed()
        .expect("valid reference timing");
    let mut edited = draft(&source);
    let assembled = edited.file().clone();
    let before = edited.file().unvalidated_text().into_unvalidated_string();
    let origins = edited.origins().collect::<Vec<_>>();
    assert_eq!(
        edited.set_terminal_bullet(output(0), replacement, Chosen),
        Err(BulletEditError::NoTerminalBullet { output: output(0) })
    );
    assert_eq!(
        edited.file().unvalidated_text().into_unvalidated_string(),
        before
    );
    assert_eq!(edited.origins().collect::<Vec<_>>(), origins);
    assert_eq!(edited.bullet_edits().count(), 0);
    let accepted = edited.validate().expect("refusal preserves validity");
    let reported = accepted.report(|_, _| panic!("no speech dropped"));
    assert!(reported.file().semantic_eq(&assembled));
}

/// Guards: withdrawing a final bullet (requested downstream for a bullet past
/// the measured media end) removes only the timing, keeps the line and its
/// words, records the assembled timing as `Withdrawn` through validation, and
/// refuses a second withdrawal or a later replacement of the absent bullet.
/// Kind: contract
/// Not a type: `TerminalBulletOutcome` makes the withdrawn state a named variant
///   and `MergeDraft` restricts edits to the terminal bullet, but which output
///   ordinal holds a bullet, and that the record keeps the first assembled
///   timing across a replacement then a withdrawal, are runtime facts of the
///   draft.
/// State: [talkbank-parser-tests-merge-timing-corpus-state]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn reference_merge_withdrawal_keeps_the_line_and_records_assembled_timing() {
    let source = reference("corpus/reference/content/media-bullets.cha");
    let mut edited = draft(&source);
    let origins = edited.origins().collect::<Vec<_>>();
    let last = output(edited.utterances_with_origin().count() - 1);
    let main_before = |draft: &MergeDraft<Chosen>| {
        let utterance = draft
            .file()
            .utterances()
            .nth(last.utterance().raw())
            .expect("final turn");
        (
            utterance.main.speaker.clone(),
            utterance.main.content.content.clone(),
            utterance.main.content.ending.terminator().cloned(),
        )
    };
    let words = main_before(&edited);
    let assembled = edited
        .file()
        .utterances()
        .nth(last.utterance().raw())
        .and_then(|u| u.main.content.bullet.clone())
        .expect("timed final turn")
        .into_parsed()
        .expect("valid reference timing")
        .timing;

    // Replace first, then withdraw: the record keeps the assembled timing.
    edited
        .set_terminal_bullet(
            last,
            Bullet::new(
                talkbank_model::Location::Unlocated,
                assembled.start_ms,
                assembled.end_ms + 10,
            ),
            Chosen,
        )
        .expect("replace");
    edited
        .withdraw_terminal_bullet(last, Chosen)
        .expect("withdraw");
    let final_turn = edited
        .file()
        .utterances()
        .nth(last.utterance().raw())
        .expect("final turn");
    assert!(final_turn.main.content.bullet.is_none());
    assert_eq!(main_before(&edited), words, "line and words stay");
    let records: Vec<(OutputIdx, BulletEdit<Chosen>)> = edited
        .bullet_edits()
        .map(|(output, edit)| (output, edit.clone()))
        .collect();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].0, last);
    assert_eq!(records[0].1.assembled(), assembled);
    assert_eq!(records[0].1.outcome(), TerminalBulletOutcome::Withdrawn);

    // The bullet is gone: neither edit can reach it again, and the refusal
    // leaves the record as it was.
    assert_eq!(
        edited.withdraw_terminal_bullet(last, Chosen),
        Err(BulletEditError::NoTerminalBullet { output: last })
    );
    assert_eq!(
        edited.set_terminal_bullet(
            last,
            Bullet::new(talkbank_model::Location::Unlocated, 0, 1),
            Chosen
        ),
        Err(BulletEditError::NoTerminalBullet { output: last })
    );
    assert_eq!(
        edited.withdraw_terminal_bullet(past_the_end(), Chosen),
        Err(BulletEditError::NoSuchUtterance {
            output: past_the_end()
        })
    );
    assert_eq!(
        edited
            .bullet_edits()
            .map(|(output, edit)| (output, edit.clone()))
            .collect::<Vec<_>>(),
        records
    );
    assert_eq!(edited.origins().collect::<Vec<_>>(), origins);

    let accepted = edited.validate().expect("an untimed final turn validates");
    assert_eq!(
        accepted
            .bullet_edits()
            .map(|(output, edit)| (output, edit.clone()))
            .collect::<Vec<_>>(),
        records
    );
    let reported = accepted.report(|_, _| panic!("retain-all drops no speech"));
    assert_eq!(reported.file().utterances().count(), origins.len());
}
