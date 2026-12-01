//! Media/timing reconciliation at the transform boundary.
//!
//! A successful timing transform must not serialize a document that still
//! claims its media is `unlinked`. The fixture is the committed CLAN CHECK 124
//! parity case, so this test exercises the same parsed structure that E552
//! rejects rather than assembling a parallel model by hand.

use talkbank_parser_tests::test_error::ParseProductTestExt;

use std::path::Path;
use talkbank_model::model::TranscriptName;
use talkbank_model::{NullErrorSink, RuleSelection, WriteChat};
use talkbank_transform::media_timing::{
    MediaTimingError, MediaTimingState, reconcile_media_timing,
};
use talkbank_transform::parse::TreeSitterParser;

/// Guards: Timing reconciliation removes the supplied unlinked contradiction before serialization.
/// Kind: journey
/// Not a type: MediaTimingState closes untimed/timed outcomes, and reconciliation consumes the
///   edit of an admitted model and completes it. The actual timing/linkage contradiction must
///   still be judged at the source-policy boundary. The embedded main-bullet parity specimen must
///   become Timed, validate, and retain the exact media declaration without unlinked.
/// State: none
/// Concurrency: none
#[test]
fn timed_unlinked_document_becomes_linked_before_serialization() {
    let source = include_str!(
        "../../../talkbank-parser-tests/tests/check_parity/fixtures/CHECK_124_media_unlinked_with_bullet.cha"
    );
    let parser = TreeSitterParser::new().expect("tree-sitter parser");
    let chat = parser.parse_chat_file(source).expect_error_free();

    let reconciled =
        reconcile_media_timing(chat.into_editable()).expect("timed file has one usable @Media");
    assert!(matches!(reconciled, MediaTimingState::Timed(_)));
    // The committed parity fixture has only the E552 contradiction, so the
    // reconciled document validates; validation is the route to the writer.
    let output = reconciled
        .validate(
            RuleSelection::new(),
            &NullErrorSink,
            TranscriptName::for_path(Path::new("CHECK_124_media_unlinked_with_bullet.cha")),
        )
        .expect("the reconciled parity fixture validates")
        .to_chat_string();
    assert!(
        output.contains("@Media:\tCHECK_124_media_unlinked_with_bullet, audio\n"),
        "the linked output must retain the declaration and remove only `unlinked`: {output}"
    );
}

/// Guards: an edit that holds a line that did not parse is refused by timing reconciliation
///   with the recovery site, never completed into a timed, linked state.
/// Kind: boundary
/// Not a type: an edit lends `&mut ChatFile`, and a line copied out of a recovered parse has the
///   same type as an authored one (the residual the model documents), so no type keeps it out of
///   an edit; only the edit's own admission scan finds it. The transition must surface that
///   refusal after it has already rewritten the declaration.
/// State: none
/// Concurrency: none
#[test]
fn edit_holding_unparsed_lines_is_refused_with_its_recovery_site() {
    let timed = include_str!(
        "../../../talkbank-parser-tests/tests/check_parity/fixtures/CHECK_124_media_unlinked_with_bullet.cha"
    );
    let unreadable =
        include_str!("../../../../spec/rules/E316/a-blank-freecode-on-a-main-tier.cha");
    let parser = TreeSitterParser::new().expect("tree-sitter parser");
    let mut edit = parser
        .parse_chat_file(timed)
        .expect_error_free()
        .into_editable();
    // Every line of a recovered parse, copied: the copy carries the parse's
    // records wherever the parser put them.
    let recovered = parser.parse_chat_file(unreadable).expect_built();
    edit.edit_lines(|mut lines| {
        lines.extend(recovered.lines().iter().cloned());
        lines
    });

    let refusal = reconcile_media_timing(edit).expect_err("an edit holding recovery is refused");
    let MediaTimingError::UnreadableContent(site) = &refusal else {
        panic!("recovery must be the refusal, not a media finding: {refusal:?}");
    };
    // The site is the transcript's own fault, and the refusal shows it.
    assert_eq!(
        site.fault(),
        talkbank_model::model::RecoveryFault::Transcript
    );
    assert_eq!(
        refusal.to_string(),
        format!("the edited CHAT holds content that did not parse: {site}")
    );
}
