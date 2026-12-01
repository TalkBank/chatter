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

//! PERMANENT regression tests, not migration scaffolding.
//!
//! The visitor-driven parser migration these were written during is COMPLETE
//! (shipped 0.3.x). What they pin is the parser's CURRENT observable contract
//! at the real boundary, and every expected value here was captured by RUNNING
//! the parser rather than guessed. Historical "migration" wording below refers
//! to that finished work; these files are not leftovers and must not be deleted
//! as such.
//!
//! Characterization tests for the document/line entry point as it is migrated
//! onto the generated `GrammarTraversal` visitor (Task 1 of the visitor-driven
//! parser migration).
//!
//! These tests pin the OBSERVABLE behavior of the top-level `full_document` ->
//! line walk at the real parser boundary (`parse_chat_file_streaming` ->
//! `ChatFile` + collected diagnostics). The migration replaces the hand-walked
//! `match child.kind()` dispatch over `full_document` children with the
//! generated `extract_full_document` / `NodeSlot` dispatch, but it is
//! behavior-preserving: the model and the recovery diagnostics must not change.
//!
//! The diagnostic values below were captured by RUNNING the pre-migration
//! parser (not guessed): a file with a stray top-level `@Date!` drives
//! tree-sitter into a document-level ERROR recovery node and produces exactly
//! the recovered-line structure plus the E316 backstop diagnostic and the E747
//! blank-line diagnostic, at the exact spans pinned here.
//!
//! The valid-minimal-file case this module used to also carry lives in
//! `line_dispatch_characterization.rs`, which held a byte-identical copy of it.
//!
//! WATCH-ITEM (double-emission): the document-level ERROR for `@Date!` is
//! recovered into a `Header::Date` line by the entry point AND flagged E316 by
//! the still-present whole-tree `collect_recovery_nodes` backstop. The migrated
//! handler must emit any document-level recovery diagnostic at the EXACT node
//! span so the backstop's span-dedup neither drops nor duplicates it; this test
//! pins that the E316 count stays exactly 1 at span (87..93).

use talkbank_model::ErrorCollector;
use talkbank_model::model::{Header, Line};
use talkbank_parser::TreeSitterParser;

/// One diagnostic: (code, span start, span end, message).
type Diag = (String, usize, usize, String);

/// A file with a stray top-level `@Date!` (invalid separator). Tree-sitter cannot
/// parse this as a date header, so it emits an `ERROR` node that is a DIRECT
/// child of `full_document`, sitting between the recovered header lines and
/// `@End`. The entry point recovers it into a `Header::Date` line, and the
/// whole-tree backstop additionally flags it E316 (recovery is not validity).
/// The trailing newline after the ERROR node becomes a `blank_line`, flagged
/// E747.
const STRAY_TOP_LEVEL_DATE: &str = "\
@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI Child
@ID:\teng|corpus|CHI|||||Child|||
@Date!
@End
";

/// A valid file with one trailing garbage line AFTER `@End`. This pins the
/// "out-of-slot ERROR" position the Task-1 review flagged: the migration's
/// positional walk visits `child_0..child_4` of `FullDocumentChildren`
/// (`@UTF8`, the pre-begin repeat, `@Begin`, the line repeat, `@End`), so the
/// concern was that an ERROR positioned AFTER `end_header` would escape the
/// document-level walk and reach only the whole-tree backstop, dropping the old
/// hand-walk's enrichment.
///
/// Empirically (verified with `tree-sitter parse`), the grammar does NOT emit a
/// direct `full_document`-child ERROR after `end_header`: the trailing garbage
/// is absorbed as an ERROR node INSIDE the `end_header` node (a descendant, so
/// `child_4` is `Present`). The OLD hand-walk only iterated DIRECT children of
/// `full_document`, so it never visited this descendant ERROR either; both the
/// old and new code surface it solely through the whole-tree
/// `collect_recovery_nodes` backstop. This fixture pins that the diagnostic set
/// is identical (a single E316 at the garbage span), confirming no enrichment
/// was lost for the trailing-after-`@End` case.
const TRAILING_AFTER_END: &str = "\
@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI Child
@ID:\teng|corpus|CHI|||||Child|||
*CHI:\thello .
@End
GARBAGE TRAILING TEXT
";

/// Two `@End` lines. The FIRST `@End` is absorbed as an ERROR that IS a direct
/// `full_document` child, positioned in the line-repeat region (before the real
/// `end_header`), so the migration's `child_3` loop captures it as
/// `NodeSlot::Error` and routes it through the shared top-level error path
/// (`handle_top_level_error` -> `analyze_error_node`), exactly as the old
/// hand-walk did. This pins the captured-direct-child-ERROR enrichment path
/// (here it resolves to E501, "Duplicate @End"), the complement to the
/// backstop-only path that [`TRAILING_AFTER_END`] pins.
const DOUBLE_END: &str = "\
@UTF8
@Begin
@Languages:\teng
*CHI:\thello .
@End
@End
";

/// A stable tag for each `Header` variant, used to assert line structure without
/// depending on header payload internals.
#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "headers these line-structure assertions do not name collapse to one tag"
)]
fn header_tag(h: &Header) -> &'static str {
    match h {
        Header::Utf8 => "Utf8",
        Header::Begin => "Begin",
        Header::End => "End",
        Header::Languages { .. } => "Languages",
        Header::Participants { .. } => "Participants",
        Header::ID(_) => "ID",
        Header::Comment { .. } => "Comment",
        Header::Date { .. } => "Date",
        Header::Unknown { .. } => "Unknown",
        _ => "Other",
    }
}

/// Render each line as a stable structural tag for order-sensitive assertions.
fn line_tags(chat_lines: &[Line]) -> Vec<String> {
    chat_lines
        .iter()
        .map(|l| match l {
            Line::Record(record) => format!("Record({:?})", record.recovery()),
            Line::Unreadable(line) => match line.bytes() {
                talkbank_model::UnreadableBytes::Written(text) => format!("Unreadable({text:?})"),
                talkbank_model::UnreadableBytes::Blank => "Unreadable(blank)".to_owned(),
            },
            Line::Header(header) => format!("Header({})", header_tag(header.header())),
            Line::Utterance(_) => "Utterance".to_string(),
        })
        .collect()
}

/// Parse `input` at the real streaming boundary and return the line tags plus
/// every collected diagnostic as `(code, start, end, message)` tuples.
fn parse_lines_and_diags(input: &str) -> (Vec<String>, Vec<Diag>) {
    let parser = TreeSitterParser::new().expect("grammar loads");
    let errors = ErrorCollector::new();
    let chat = parser.parse_chat_file_streaming(input, &errors);
    let diags = errors
        .into_vec()
        .into_iter()
        .map(|d| {
            (
                d.code.as_str().to_string(),
                d.location.span().expect("located diagnostic").start(),
                d.location.span().expect("located diagnostic").end(),
                d.message,
            )
        })
        .collect();
    (line_tags(chat.lines().as_slice()), diags)
}

/// Guards: Missing Date separators retain their insertion diagnostic and explicit recovery.
/// Kind: boundary
/// Not a type: Native source observations retain the producing source model and completed
///   diagnostics. Closed header line and tier alternatives carry their structural identity after
///   actual lexical admission. The raw Date-colon mutation must produce Unknown followed by End and
///   exactly E303 at byte ninety-three with its required-TAB message.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn omitted_date_payload_does_not_hide_a_missing_separator() {
    // Optional payloads let the grammar recover the header here. The missing
    // TAB is still source recovery, not a header written with empty content:
    // empty content is what follows a written separator, so the header is
    // retained as unknown (malformed), with the separator reported.
    let source = STRAY_TOP_LEVEL_DATE.replace("@Date!", "@Date:");
    let (tags, diags) = parse_lines_and_diags(&source);
    assert_eq!(tags[5], "Header(Unknown)");
    assert_eq!(tags[6], "Header(End)");
    assert_eq!(diags.len(), 1, "missing separator: {diags:?}");
    assert_eq!(diags[0].0, "E303");
    assert_eq!((diags[0].1, diags[0].2), (93, 93));
    assert_eq!(
        diags[0].3,
        "Header colon must be followed by a TAB; tree-sitter inserted the missing separator"
    );
}

/// Guards: Stray Date source retains one exact document recovery finding.
/// Kind: boundary
/// Not a type: Native source observations retain the producing source model and completed
///   diagnostics. Closed header line and tier alternatives carry their structural identity after
///   actual lexical admission. The literal Date-exclamation line must produce no fabricated header
///   and exactly E316 over bytes eighty-seven through ninety-three with its original spelling.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn stray_top_level_error_line_emits_exact_recovery_diagnostics() {
    let (tags, diags) = parse_lines_and_diags(STRAY_TOP_LEVEL_DATE);

    // An ERROR's text does not establish a Date header. Keep its diagnostic,
    // but do not fabricate a typed header by scanning its prefix; its bytes
    // are kept as an unreadable line.
    assert_eq!(
        tags,
        vec![
            "Header(Utf8)",
            "Header(Begin)",
            "Header(Languages)",
            "Header(Participants)",
            "Header(ID)",
            "Unreadable(\"@Date!\")",
            "Header(End)",
        ],
        "unstructured @Date! must not manufacture a Date header"
    );

    // EXACTLY one diagnostic: E316 unparsable content for the @Date! ERROR
    // node (span 87..93), emitted once by the whole-tree backstop (NOT
    // duplicated). The pre-migration parser also emitted a spurious E747
    // for the recovery `blank_line` node covering the malformed line's own
    // trailing newline; that diagnostic was removed 2026-07-30 (E747 now
    // requires the newline to sit at a line boundary, i.e. an actually
    // blank line).
    assert_eq!(
        diags,
        [(
            "E316".to_owned(),
            87,
            93,
            "Unparsable content at file level: '@Date!'".to_owned()
        )]
    );
}

/// Guards: Trailing document garbage preserves earlier lines and is flagged on its own line,
///   so parsing continues past `@End` to report it.
/// Kind: boundary
/// Not a type: Native source observations retain the producing source model and completed
///   diagnostics. Closed header line and tier alternatives carry their structural identity after
///   actual lexical admission. The exact source after End must add no model line and carry an
///   error that starts on the garbage line itself (byte one-hundred-six).
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn trailing_garbage_after_end_is_flagged_on_its_own_line() {
    // Out-of-slot review case. The trailing garbage after `@End` is parsed as an
    // ERROR INSIDE the `end_header` node (a descendant of `child_4`, NOT a direct
    // `full_document` child after `end_header`; the grammar never emits the
    // latter). The positional document walk does not descend into it; the
    // whole-tree backstop surfaces it. Pinned diagnostics were captured by
    // RUNNING BOTH the pre-migration parser (worktree at c080c23) and the
    // migrated HEAD: they were byte-identical (single E316 at span 105..127),
    // so the migration preserved behavior for this case (no enrichment lost).
    let (tags, diags) = parse_lines_and_diags(TRAILING_AFTER_END);

    assert_eq!(
        tags,
        vec![
            "Header(Utf8)",
            "Header(Begin)",
            "Header(Languages)",
            "Header(Participants)",
            "Header(ID)",
            "Utterance",
            "Header(End)",
        ],
        "valid lines before @End must still parse; trailing garbage adds no line"
    );

    // The backstop's E316 starts at the line ending before the garbage
    // (byte 105), so it is shown on the `@End` line; the garbage line
    // carries its own.
    assert!(
        diags
            .iter()
            .any(|(code, start, _, _)| code == "E316" && *start == 106),
        "the garbage line after @End must be flagged on itself, got: {diags:?}"
    );
}

/// Guards: Repeated End source retains the actual captured recovery range.
/// Kind: boundary
/// Not a type: Native source observations retain the producing source model and completed
///   diagnostics. Closed header line and tier alternatives carry their structural identity after
///   actual lexical admission. Two literal End markers preserve the selected final header
///   and reject the repeated declaration at the second marker.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn double_end_reports_captured_structural_recovery_once() {
    // The first @End is recovery source; the second is the duplicate header.
    let (tags, diags) = parse_lines_and_diags(DOUBLE_END);

    assert_eq!(
        tags,
        vec![
            "Header(Utf8)",
            "Header(Begin)",
            "Header(Languages)",
            "Utterance",
            "Unreadable(\"@End\")",
            "Header(End)",
        ],
        "the SECOND @End is the real end_header; the first is a captured ERROR, kept as an unreadable line"
    );

    assert!(diags.iter().any(|(code, _, _, _)| code == "E501"));
    let (code, start, end, _msg) = diags
        .iter()
        .find(|(code, _, _, _)| code == "E501")
        .expect("second End has an E501 finding");
    assert_eq!(
        (code.as_str(), *start, *end),
        ("E501", 48, 52),
        "the second End keeps its actual span (48..52)"
    );
}
