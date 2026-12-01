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

//! The two header-dispatch arms no valid reference transcript reaches: an
//! unrecognized `@`-prefixed header, which the Tree-sitter parser keeps as
//! `Header::Unknown` with its source text, and `@Thumbnail`, which the grammar
//! recognizes but the model has no variant for, so the line is refused with
//! E525 and kept as an unreadable line holding its bytes.
//!
//! The valid header fixtures that used to be pinned here as whole-model
//! `Debug` text are covered by the reference snapshots
//! (`headers-time-and-types`, `headers-media`), which pin every field's wire
//! value after a clean parse, and by the clock unit tests in
//! `talkbank-model`. A `Debug` pin broke on every unrelated model change.

use talkbank_model::ErrorCollector;
use talkbank_model::model::Line;
use talkbank_parser::TreeSitterParser;

/// One diagnostic: (code, span start, span end, message).
type Diag = (String, usize, usize, String);

/// Render one line as a stable structural string: the full `{:?}` of the
/// `Header` payload for a header line (captures every field, so this pins the
/// COMPLETE model output, not just a tag), or `"Utterance"` for an utterance
/// line (utterance content is out of scope for this cluster).
fn line_repr(line: &Line) -> String {
    match line {
        Line::Record(record) => format!("Record({:?})", record.recovery()),
        Line::Unreadable(line) => match line.bytes() {
            talkbank_model::UnreadableBytes::Written(text) => format!("Unreadable({text:?})"),
            talkbank_model::UnreadableBytes::Blank => "Unreadable(blank)".to_owned(),
        },
        Line::Header(header) => format!("{:?}", header.header()),
        Line::Utterance(_) => "Utterance".to_string(),
    }
}

fn line_reprs(lines: &[Line]) -> Vec<String> {
    lines.iter().map(line_repr).collect()
}

/// Parse `input` at the real streaming boundary and return the line
/// representations plus every collected diagnostic as `(code, start, end,
/// message)` tuples.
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
    (line_reprs(chat.lines().as_slice()), diags)
}

/// A stray inline header (`@Foo:`) that the grammar matches structurally as
/// `unsupported_header` (the catch-all for an unrecognized `@`-prefixed
/// header keyword), immediately followed by a valid `@Thumbnail:` header (the
/// ONE `header` subtype with no `Header` model variant: the `thumbnail`
/// gap-handler function). Both are syntactically VALID CHAT (the grammar
/// accepts them), but the Rust model has no representation for either. This
/// exercises the two dispatch arms the valid corpus fixtures cannot reach
/// (there is no "valid happy path" for a gap/catch-all).
const UNSUPPORTED_AND_THUMBNAIL: &str = "\
@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI Child
@ID:\teng|corpus|CHI|||||Child|||
@Foo:\tunexpected header text
@Thumbnail:\tsome thumbnail description
*CHI:\thello .
@End
";

// Test concurrency header-parser-owned: each test owns its parser model and findings. Reference
// source bytes are immutable.

/// Guards: Unsupported header source preserves explicit recovery, and a refused thumbnail
///   line keeps its bytes as an unreadable line (until 2026-11-27 it was dropped, so a lenient
///   parse lost the line and its JSON did not show the refusal).
/// Kind: boundary
/// Not a type: Native source admission and closed header variants retain field identity and
///   explicit absence or recovery. Which authored header names reach the Unknown recovery and
///   which the grammar names but the model refuses is a property of the grammar's header
///   alternatives, observed only by parsing. The raw Foo header must retain Unknown text while
///   Thumbnail emits exactly E525 at bytes one-hundred-sixteen through one-hundred-fifty-five.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [header-parser-owned]
#[test]
fn unsupported_header_recovers_silently_and_thumbnail_gap_rejects_with_e525() {
    let (reprs, diags) = parse_lines_and_diags(UNSUPPORTED_AND_THUMBNAIL);

    // The unsupported header is retained as recovery with its whole source
    // text and no parse diagnostic; the thumbnail line is refused, reported
    // once as E525, and kept as an unreadable line with its bytes.
    let unknown: Vec<&String> = reprs
        .iter()
        .filter(|line| line.starts_with("Unknown"))
        .collect();
    assert_eq!(
        unknown,
        [
            "Unknown { text: NonEmpty(NonEmptyString(\"@Foo:\\tunexpected header text\")), parse_reason: Some(\"Unsupported header type\"), suggested_fix: None }"
        ],
        "the unsupported header must be kept once, with its source text"
    );
    let unreadable: Vec<&String> = reprs
        .iter()
        .filter(|line| line.starts_with("Unreadable"))
        .collect();
    assert_eq!(
        unreadable,
        ["Unreadable(\"@Thumbnail:\\tsome thumbnail description\")"],
        "the refused thumbnail line is kept once, as written: {reprs:?}"
    );

    assert_eq!(
        diags,
        vec![(
            "E525".to_string(),
            116,
            155,
            "Unsupported @Thumbnail header".to_string(),
        )],
        "expected exactly one E525 for the thumbnail_header gap (unsupported_header emits none), got: {diags:?}"
    );
}
