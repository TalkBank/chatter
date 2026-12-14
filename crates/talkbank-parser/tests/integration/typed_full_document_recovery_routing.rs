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

//! Real Tree-sitter ERROR nodes do not invalidate the following document anchors.

use talkbank_parser::generated_views::{AsRawNode, Placement, Recovery, SourceMember};
use talkbank_parser::{DocumentRoot, TreeSitterParser};

/// Guards: A native ERROR inside a document keeps its source and leaves the real end selected.
/// Kind: boundary
/// Not a type: The view's ordered walk retains every node and classifies its placement.
///   The native parser can place a malformed header inside a real document. This input observes
///   that the generated walk lists the corresponding ERROR and retains the written end header.
/// State: Embedded author-created CHAT is parsed with the linked Tree-sitter grammar.
/// Concurrency: The parser and source owner are local. Grammar tables are immutable.
#[test]
fn native_document_error_keeps_the_written_end_selected() {
    const SOURCE: &str = "@UTF8\n@Begin\n@Languages:\teng\n\
        @Participants:\tCHI Child\n@ID:\teng|corpus|CHI|||||Child|||\n@Date!\n@End\n";
    let parser = TreeSitterParser::new().expect("grammar loads");
    let parsed = parser.parse_source(SOURCE).expect("native source");
    let mut cursor = parsed.root_node().raw_node().walk();
    let document = DocumentRoot::classify(&parsed, &mut cursor).expect("document owner");
    let actual = document.full_document().expect("native full_document");
    let view = talkbank_parser::generated_views::full_document::SourceView::of(actual, &mut cursor)
        .expect("native rule view");
    let SourceMember::Present(end) = view.body().end_header() else {
        panic!("written end must be placed");
    };
    assert_eq!(end.text().trim_end(), "@End");
    assert!(view.walk().children().iter().any(|(child, placement)| {
        child.text() == "@Date!" && *placement == Placement::Listed(Recovery::Error)
    }));
}

/// An ERROR at the `tier_body` slot DISPLACES the body; the terminator is still
/// found, and the body is not also surfaced as an unexplained leftover.
///
/// `*CHI:\t[: closed] .` opens with an annotation, which puts an ERROR at the
/// `tier_body` slot position and the real `tier_body`, holding the terminator,
/// into the carrier's `unexpected` sink. Chatter once discarded that node and
/// then reported the terminator missing, telling users an utterance had none on
/// a line ending in " .". Real CLAN CHECK reports one thing for that input.
///
/// Until 2026-08-26 this was pinned by a COMMENT and nothing else, through a
/// restructure of the exact code that handles it.
///
/// WHAT THIS DOES AND DOES NOT PIN, because the distinction cost an hour to
/// establish. It pins the OUTCOME: this input keeps its terminator. It does NOT
/// exercise the sink-recovery path, and saying so is the point. Disabling that
/// path leaves this test green, because the reconstruction's tail-aware
/// splitting now places `tier_body` at its own slot even with an ERROR before
/// it. The path was measured unreached across 2,606 files and eight constructed
/// adversarial tiers; it is kept as recovery, not as live machinery.
/// Guards: Displaced tier-body recovery reports once and retains its terminator.
/// Kind: boundary
/// Not a type: Source-bound extraction retains tree identity and lexical ranges before closed model
///   variants represent the decoded alternatives. The raw annotation-first utterance must emit
///   exactly one E759 (a replacement with no host) while suppressing a false
///   missing-terminator E305.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [parser-findings-owned]
#[test]
fn an_error_at_the_tier_body_slot_does_not_lose_the_terminator() {
    const ANNOTATION_FIRST: &str = "@UTF8\n@Begin\n@Languages:\teng\n\
        @Participants:\tCHI Target_Child\n@ID:\teng|c|CHI|||||Target_Child|||\n\
        *CHI:\t[: closed] .\n@End\n";

    let observed = crate::common::SourceObservation::capture(ANNOTATION_FIRST);
    let diags = observed.parse_diagnostics();
    assert!(
        !diags.iter().any(|error| error.code.as_str() == "E305"),
        "the terminator is in the displaced tier_body, so it must not be reported \
         missing; got {diags:#?}"
    );
    assert_eq!(
        diags
            .iter()
            .filter(|error| error.code.as_str() == "E759")
            .count(),
        1,
        "the hostless replacement reports once: {diags:#?}"
    );
}
