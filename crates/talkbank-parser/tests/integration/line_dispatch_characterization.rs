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
//! Characterization tests for `DocumentLowering::dispatch_line` migrated to
//! the generated `extract_line` typed visitor (Task 2a).
//!
//! These tests pin the OBSERVABLE behaviour of `dispatch_line` at the real
//! parser boundary (`parse_chat_file_streaming` -> `ChatFile` + collected
//! diagnostics). The migration replaces the hand-walked `line_child.kind()`
//! string-dispatch loop with exhaustive typed `NodeSlot<LineChoice>` matching,
//! but it is BEHAVIOUR-PRESERVING: the model and recovery diagnostics must not
//! change.
//!
//! All diagnostic values were captured by RUNNING the pre-migration parser
//! (not guessed). The test PASSES on the current code and MUST STAY GREEN
//! after the `dispatch_line` rewrite.
//!
//! # Coverage
//!
//! - Case (a): a valid CHAT file with header lines and utterance lines ->
//!   exact line structure, ZERO diagnostics.
//! - Case (b1): a file containing a blank line -> E747 `BlankLineNotAllowed`
//!   at the exact byte span, with the pinned message.
//! - Case (b2): a file containing an unsupported line -> E326
//!   `UnexpectedLineType` "Unsupported line skipped: ..." at the exact byte
//!   span.
//! - The `Error(error_node)` arm of `NodeSlot<LineChoice>` maps to the same
//!   `analyze_line_error(error_node, line_node, ...)` call as the old
//!   `is_error()` branch (identical arguments, identical path). That code
//!   path is structurally equivalent between old and new; divergence would
//!   surface in the gate tests (`roundtrip_reference_corpus`,
//!   `chatter_matches_check`) which run against the full error corpus.
//! - The `Missing(_)` and `Absent` arms map to the old `is_missing() ->
//!   continue` path (no diagnostic), which is also covered by the gate tests.

use talkbank_model::ErrorCollector;
use talkbank_model::model::{Header, Line};
use talkbank_parser::TreeSitterParser;

/// One diagnostic: (code, span start, span end, message).
type Diag = (String, usize, usize, String);

// ---------------------------------------------------------------------------
// Inline CHAT sources (exact byte positions annotated for span assertions)
// ---------------------------------------------------------------------------

/// A minimal valid CHAT file. Every header and utterance line exercises the
/// `Present(Header(_))` and `Present(Utterance(_))` arms. Zero diagnostics
/// expected.
///
/// Byte layout (for documentation; not needed for this case's assertions):
/// ```
/// [0..6)   @UTF8\n
/// [6..13)  @Begin\n
/// [13..29) @Languages:\teng\n
/// [29..54) @Participants:\tCHI Child\n
/// [54..87) @ID:\teng|corpus|CHI|||||Child|||\n
/// [87..101) @Comment:\tMinimal\n    (17 bytes: @Comment:\tMinimal\n)
/// ...
/// ```
const VALID_MINIMAL: &str = "\
@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI Child
@ID:\teng|corpus|CHI|||||Child|||
@Comment:\tMinimal valid file
*CHI:\thello .
@End
";

/// A file with a blank line between two utterances. The blank line is an empty
/// `\n` that tree-sitter classifies as `blank_line` (grammar rule
/// `blank_line: $ => $.newline`). `dispatch_line` routes the `line(blank_line)`
/// node to the `BlankLineNotAllowed` diagnostic (E747) at the blank_line
/// node's span.
///
/// Byte layout:
/// ```
/// [0..6)   @UTF8\n
/// [6..13)  @Begin\n
/// [13..29) @Languages:\teng\n
/// [29..54) @Participants:\tCHI Child\n
/// [54..87) @ID:\teng|corpus|CHI|||||Child|||\n
/// [87..98) *CHI:\thi .\n
/// [98..99) \n  <- blank_line node, E747 expected here
/// [99..111) *CHI:\tbye .\n
/// [111..116) @End\n
/// ```
const WITH_BLANK_LINE: &str = "\
@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI Child
@ID:\teng|corpus|CHI|||||Child|||
*CHI:\thi .
\n*CHI:\tbye .
@End
";

/// A file with an unsupported line (content not starting with `@`, `*`, or
/// `%`). The grammar's `unsupported_line` rule matches it as a catch-all.
/// `dispatch_line` routes the `line(unsupported_line)` node to E326
/// `UnexpectedLineType` "Unsupported line skipped: ...".
///
/// Byte layout:
/// ```
/// [0..6)   @UTF8\n
/// [6..13)  @Begin\n
/// [13..29) @Languages:\teng\n
/// [29..54) @Participants:\tCHI Child\n
/// [54..87) @ID:\teng|corpus|CHI|||||Child|||\n
/// [87..101) *CHI:\thello .\n
/// [101..116) junk line here\n  <- unsupported_line node, E326 expected here
/// [116..121) @End\n
/// ```
const WITH_UNSUPPORTED_LINE: &str = "\
@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI Child
@ID:\teng|corpus|CHI|||||Child|||
*CHI:\thello .
junk line here
@End
";

// ---------------------------------------------------------------------------
// Test helpers
// ---------------------------------------------------------------------------

/// A stable tag for each `Header` variant, used to assert line structure
/// without depending on header-payload internals.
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

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

/// Case (a): A valid file with headers and utterances should produce the exact
/// expected line order and ZERO diagnostics. This pins the
/// `Present(Header(_))` and `Present(Utterance(_))` arms of the new dispatch.
///
/// It also covers the document ENTRYPOINT: both go through
/// `parse_chat_file_streaming`, so a separate entry-point copy of this case
/// could not fail without this one failing too.
/// Guards: Valid document source retains exact header and utterance ordering.
/// Kind: boundary
/// Not a type: Native source observations retain the producing source model and completed
///   diagnostics. Closed header line and tier alternatives carry their structural identity after
///   actual lexical admission. The declared minimal comment-bearing document must produce its eight
///   expected line kinds without native findings.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn valid_file_parses_to_expected_line_structure_and_zero_diagnostics() {
    let (tags, diags) = parse_lines_and_diags(VALID_MINIMAL);

    assert_eq!(
        tags,
        vec![
            "Header(Utf8)",
            "Header(Begin)",
            "Header(Languages)",
            "Header(Participants)",
            "Header(ID)",
            "Header(Comment)",
            "Utterance",
            "Header(End)",
        ],
        "valid minimal file must parse to the exact header/utterance line order"
    );
    assert!(
        diags.is_empty(),
        "valid minimal file must produce zero diagnostics, got: {diags:?}"
    );
}

/// Case (b1): A blank line between utterances must produce E747
/// `BlankLineNotAllowed` at the exact blank_line node span (98..99), with
/// the pinned message. This pins the `Present(BlankLine(_))` arm.
///
/// Diagnostic captured by running the pre-migration parser on `WITH_BLANK_LINE`.
/// Guards: A genuine blank source line reports its exact native extent.
/// Kind: boundary
/// Not a type: Native source observations retain the producing source model and completed
///   diagnostics. Closed header line and tier alternatives carry their structural identity after
///   actual lexical admission. The authored empty line must be one blank unreadable line, preserve both
///   utterances and emit exactly one E747 over bytes ninety-eight through ninety-nine. A blank
///   line the model dropped would let its JSON import as valid CHAT.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn blank_line_between_utterances_produces_e747() {
    let (tags, diags) = parse_lines_and_diags(WITH_BLANK_LINE);

    // The blank line is kept as the blank unreadable node, between
    // the two utterances, so the writer writes it back and JSON import
    // refuses the lenient parse.
    assert_eq!(
        tags,
        vec![
            "Header(Utf8)",
            "Header(Begin)",
            "Header(Languages)",
            "Header(Participants)",
            "Header(ID)",
            "Utterance",
            "Unreadable(blank)",
            "Utterance",
            "Header(End)",
        ],
        "the blank line is one blank unreadable line; both utterances must appear"
    );

    let e747: Vec<&(String, usize, usize, String)> =
        diags.iter().filter(|(c, _, _, _)| c == "E747").collect();
    assert_eq!(
        e747.len(),
        1,
        "exactly one E747 expected for a single blank line, got: {diags:?}"
    );
    let (_code, start, end, msg) = e747[0];
    assert_eq!(
        (*start, *end),
        (98, 99),
        "E747 blank-line span must be (98..99): one byte for the lone newline"
    );
    assert_eq!(
        msg.as_str(),
        "Blank lines are not allowed",
        "E747 message must be exactly 'Blank lines are not allowed'"
    );
}

/// Case (b2): An unsupported line (not starting with `@`, `*`, or `%`) must
/// produce E326 `UnexpectedLineType` "Unsupported line skipped: ..." at the
/// exact unsupported_line node span (101..116), including the trailing newline.
/// This pins the `Present(UnsupportedLine(_))` arm.
///
/// Diagnostic captured by running the pre-migration parser on
/// `WITH_UNSUPPORTED_LINE`.
/// Guards: Unsupported source lines retain their exact skip diagnostic.
/// Kind: boundary
/// Not a type: Native source observations retain the producing source model and completed
///   diagnostics. Closed header line and tier alternatives carry their structural identity after
///   actual lexical admission. The raw junk-line-here source must be kept as one unreadable line and emit one
///   E326 over bytes one-hundred-one through one-hundred-sixteen with its trimmed text.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn unsupported_line_produces_e326() {
    let (tags, diags) = parse_lines_and_diags(WITH_UNSUPPORTED_LINE);

    // The unsupported line is kept as written, as an unreadable line, so
    // a lenient parse keeps its bytes.
    assert_eq!(
        tags,
        vec![
            "Header(Utf8)",
            "Header(Begin)",
            "Header(Languages)",
            "Header(Participants)",
            "Header(ID)",
            "Utterance",
            "Unreadable(\"junk line here\")",
            "Header(End)",
        ],
        "an unsupported line is kept as an unreadable line"
    );

    let e326: Vec<&(String, usize, usize, String)> =
        diags.iter().filter(|(c, _, _, _)| c == "E326").collect();
    assert_eq!(
        e326.len(),
        1,
        "exactly one E326 expected for a single unsupported line, got: {diags:?}"
    );
    let (_code, start, end, msg) = e326[0];
    assert_eq!(
        (*start, *end),
        (101, 116),
        "E326 span must be (101..116): the full unsupported_line node including newline"
    );
    assert_eq!(
        msg.as_str(),
        "Unsupported line skipped: junk line here",
        "E326 message must include the trimmed line text"
    );
}
