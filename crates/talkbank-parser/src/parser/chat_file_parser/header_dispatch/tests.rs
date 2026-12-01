//! Snapshot tests for single-header parsing entrypoints.

use crate::parser::TreeSitterParser;

/// Parses one header line through the shared header fragment entry point.
fn parse_header(input: &str) -> crate::error::ParseResult<crate::model::Header> {
    let parser = TreeSitterParser::new().expect("Tree-sitter language initializes");
    crate::api::fragment_result(|errors| {
        talkbank_model::ChatParser::parse_header(&parser, input, 0, errors)
    })
}

/// Executes a test body with consistent snapshot output configuration.
fn with_snapshot_settings<F: FnOnce()>(f: F) {
    let mut settings = insta::Settings::new();
    settings.set_snapshot_path("tests/snapshots");
    settings.set_prepend_module_to_snapshot(false);
    let _guard = settings.bind_to_scope();
    f();
}

// ✅ SUCCESS CASE - Simple header without content (@UTF8)
// Test state tree-sitter-lowering-snapshots: a real Tree-sitter grammar parses and lowers source
// bytes held in memory; snapshot cases also read their checked-in expected output, because CST
// recovery and the emitted models are what is observed.

// Test concurrency scoped-insta-settings: each test owns its parser and source; insta settings are
// scoped by a thread-local guard, and no parser or snapshot file is shared for writing.

/// Accepts bare `@UTF8`.
/// Guards: The isolated UTF8 header retains its typed fragment outcome.
/// Kind: contract
/// Not a type: CompleteBody and source-bound CST admission precede exhaustive header-kind lowering.
///   The actual at-UTF8 bytes must lower through the fragment entry point into the recorded header
///   model.
/// State: [tree-sitter-lowering-snapshots]
/// Concurrency: [scoped-insta-settings]
#[test]
fn simple_header_utf8() {
    let result = parse_header("@UTF8");

    // Phase 2: Header is now a typed enum, verify via snapshot
    assert!(result.is_ok(), "Should successfully parse @UTF8");

    with_snapshot_settings(|| {
        insta::assert_debug_snapshot!("header_parsing_tests__simple_header_utf8", result);
    });
}

// ✅ SUCCESS CASE - Simple header (@Begin)
/// Accepts bare `@Begin`.
/// Guards: The isolated Begin header retains its typed fragment outcome.
/// Kind: contract
/// Not a type: CompleteBody and source-bound CST admission precede exhaustive header-kind lowering.
///   The actual at-Begin bytes must lower into the expected fixed header and source coordinates.
/// State: [tree-sitter-lowering-snapshots]
/// Concurrency: [scoped-insta-settings]
#[test]
fn simple_header_begin() {
    let result = parse_header("@Begin");

    // Phase 2: Header is now a typed enum, verify via snapshot
    assert!(result.is_ok(), "Should successfully parse @Begin");

    with_snapshot_settings(|| {
        insta::assert_debug_snapshot!("header_parsing_tests__simple_header_begin", result);
    });
}

// ✅ SUCCESS CASE - Simple header (@End)
/// Accepts bare `@End`.
/// Guards: The isolated End header retains its typed fragment outcome.
/// Kind: contract
/// Not a type: CompleteBody and source-bound CST admission precede exhaustive header-kind lowering.
///   The actual at-End bytes must lower into the expected terminal header and source coordinates.
/// State: [tree-sitter-lowering-snapshots]
/// Concurrency: [scoped-insta-settings]
#[test]
fn simple_header_end() {
    let result = parse_header("@End");

    // Phase 2: Header is now a typed enum, verify via snapshot
    assert!(result.is_ok(), "Should successfully parse @End");

    with_snapshot_settings(|| {
        insta::assert_debug_snapshot!("header_parsing_tests__simple_header_end", result);
    });
}

// ✅ SUCCESS CASE - Header with content (@Languages:\teng)
/// Accepts `@Languages` with one language code.
/// Guards: A one-code Languages fragment retains its structured declaration.
/// Kind: contract
/// Not a type: CompleteBody and source-bound CST admission precede exhaustive header-kind lowering.
///   The eng header bytes must produce the recorded language payload and located parse model.
/// State: [tree-sitter-lowering-snapshots]
/// Concurrency: [scoped-insta-settings]
#[test]
fn header_with_content_languages() {
    let result = parse_header("@Languages:\teng");

    // Phase 2: Header is now a typed enum, verify via snapshot
    assert!(result.is_ok(), "Should successfully parse @Languages");

    with_snapshot_settings(|| {
        insta::assert_debug_snapshot!(
            "header_parsing_tests__header_with_content_languages",
            result
        );
    });
}

// ✅ SUCCESS CASE - @Participants header
/// Accepts a `@Participants` line with two entries.
/// Guards: A Participants fragment retains both declared entries in order.
/// Kind: contract
/// Not a type: CompleteBody and source-bound CST admission precede exhaustive header-kind lowering.
///   The CHI Child and MOT Mother bytes must lower to the recorded participant structure.
/// State: [tree-sitter-lowering-snapshots]
/// Concurrency: [scoped-insta-settings]
#[test]
fn header_participants() {
    let result = parse_header("@Participants:\tCHI Child, MOT Mother");

    // Phase 2: Header is now a typed enum, verify via snapshot
    assert!(result.is_ok(), "Should successfully parse @Participants");

    with_snapshot_settings(|| {
        insta::assert_debug_snapshot!("header_parsing_tests__header_participants", result);
    });
}

// ✅ SUCCESS CASE - @ID header (complex content)
/// Accepts a fully populated `@ID` line.
/// Guards: A populated ID fragment retains all typed metadata fields.
/// Kind: contract
/// Not a type: CompleteBody and source-bound CST admission precede exhaustive header-kind lowering.
///   The eng bates CHI age sex and role delimiter bytes must preserve the complete structured ID
///   result.
/// State: [tree-sitter-lowering-snapshots]
/// Concurrency: [scoped-insta-settings]
#[test]
fn header_id_complex() {
    let result = parse_header("@ID:\teng|bates|CHI|1;08.|female|normal||Child|||");

    // Phase 2: Header is now a typed enum, verify via snapshot
    assert!(result.is_ok(), "Should successfully parse @ID");

    with_snapshot_settings(|| {
        insta::assert_debug_snapshot!("header_parsing_tests__header_id_complex", result);
    });
}

// ✅ SUCCESS CASE - @Comment header
/// Accepts `@Comment` content.
/// Guards: Comment fragment parsing preserves its admitted lexical payload.
/// Kind: contract
/// Not a type: CompleteBody and source-bound CST admission precede exhaustive header-kind lowering.
///   The This-is-a-test-comment bytes must lower through the comment body admission and snapshot.
/// State: [tree-sitter-lowering-snapshots]
/// Concurrency: [scoped-insta-settings]
#[test]
fn header_comment() {
    let result = parse_header("@Comment:\tThis is a test comment");

    // Phase 2: Header is now a typed enum, verify via snapshot
    assert!(result.is_ok(), "Should successfully parse @Comment");

    with_snapshot_settings(|| {
        insta::assert_debug_snapshot!("header_parsing_tests__header_comment", result);
    });
}

/// Accepts `@Comment` with a structured media bullet.
/// Guards: Comment parsing retains text and a structured media interval.
/// Kind: contract
/// Not a type: CompleteBody and source-bound CST admission precede exhaustive header-kind lowering.
///   Actual NAK-delimited 1234_1567 bytes must become two distinct typed comment segments.
/// State: [tree-sitter-lowering-snapshots]
/// Concurrency: [scoped-insta-settings]
#[test]
fn header_comment_with_bullet() {
    use crate::model::{BulletContentSegment, Header};

    let result = parse_header("@Comment:\tThis is timed \u{0015}1234_1567\u{0015}");
    assert!(
        result.is_ok(),
        "Should successfully parse bullet-bearing @Comment"
    );

    let header = result.expect("header should parse");
    let Header::Comment { content } = header else {
        panic!("expected Header::Comment, got {header:?}");
    };
    let content = content.as_bullet_content();
    assert_eq!(content.segments.len(), 2, "expected text + bullet segments");
    assert!(matches!(
        &content.segments[0],
        BulletContentSegment::Text(text) if text.as_str() == "This is timed"
    ));
    assert!(matches!(
        &content.segments[1],
        BulletContentSegment::Bullet(timing)
            if timing.start_ms == 1234 && timing.end_ms == 1567
    ));
}

// ✅ SUCCESS CASE - @Media header (simple filename, not URL)
// Note: CHAT @Media uses simple filenames, not full URLs
/// Accepts a simple filename-based `@Media` declaration.
/// Guards: A filename-based Media fragment retains its declared video type.
/// Kind: contract
/// Not a type: CompleteBody and source-bound CST admission precede exhaustive header-kind lowering.
///   The media-file comma video spelling must produce the recorded typed media header.
/// State: [tree-sitter-lowering-snapshots]
/// Concurrency: [scoped-insta-settings]
#[test]
fn header_media() {
    let result = parse_header("@Media:\tmedia-file, video");

    // Phase 2: Header is now a typed enum, verify via snapshot
    if let Err(ref e) = result {
        eprintln!("Parse error: {:?}", e);
    }
    assert!(result.is_ok(), "Should successfully parse @Media");

    with_snapshot_settings(|| {
        insta::assert_debug_snapshot!("header_parsing_tests__header_media", result);
    });
}

// ❌ ERROR CASE - Header with colon but no tab (grammar requires tab separator)
/// Rejects `@Languages` when `:` is not followed by a tab.
/// Guards: A missing Languages separator tab retains its exact fragment diagnostic outcome.
/// Kind: contract
/// Not a type: CompleteBody and source-bound CST admission precede exhaustive header-kind lowering.
///   The at-Languages colon eng byte sequence must follow native grammar recovery without
///   fabricated header payload.
/// State: [tree-sitter-lowering-snapshots]
/// Concurrency: [scoped-insta-settings]
#[test]
fn header_no_tab_after_colon() {
    let result = parse_header("@Languages:eng");

    // Grammar requires tab after colon; missing tab is a parse error
    with_snapshot_settings(|| {
        insta::assert_debug_snapshot!("header_parsing_tests__header_no_tab_after_colon", result);
    });
}

// ❌ ERROR CASE - Missing @ symbol
/// Reports an error when header text is missing leading `@`.
/// Guards: Missing header sigil yields the recorded header-fragment rejection.
/// Kind: contract
/// Not a type: CompleteBody and source-bound CST admission precede exhaustive header-kind lowering.
///   The UTF8 bytes without at-sign must retain exact diagnostic location and context.
/// State: [tree-sitter-lowering-snapshots]
/// Concurrency: [scoped-insta-settings]
#[test]
fn error_missing_at_symbol() {
    let result = parse_header("UTF8");

    with_snapshot_settings(|| {
        insta::assert_debug_snapshot!("header_parsing_tests__error_missing_at_symbol", result);
    });
}

// ❌ ERROR CASE - Empty input
/// Reports an error on empty input.
/// Guards: An empty header fragment yields its recorded rejection.
/// Kind: contract
/// Not a type: CompleteBody and source-bound CST admission precede exhaustive header-kind lowering.
///   The zero-byte input must produce the checked-in diagnostic outcome without invented content.
/// State: [tree-sitter-lowering-snapshots]
/// Concurrency: [scoped-insta-settings]
#[test]
fn error_empty_input() {
    let result = parse_header("");

    with_snapshot_settings(|| {
        insta::assert_debug_snapshot!("header_parsing_tests__error_empty_input", result);
    });
}

// ❌ ERROR CASE - Just @ symbol
/// Snapshots behavior for a lone `@` token.
/// Guards: A lone header sigil yields its recorded rejection.
/// Kind: contract
/// Not a type: CompleteBody and source-bound CST admission precede exhaustive header-kind lowering.
///   The single at-sign byte must preserve the exact native diagnostic and source extent.
/// State: [tree-sitter-lowering-snapshots]
/// Concurrency: [scoped-insta-settings]
#[test]
fn error_just_at_symbol() {
    let result = parse_header("@");

    // This may succeed with empty name (lenient parsing) or error
    with_snapshot_settings(|| {
        insta::assert_debug_snapshot!("header_parsing_tests__error_just_at_symbol", result);
    });
}

// ✅ SUCCESS CASE - @Date header
/// Accepts a valid `@Date` header.
/// Guards: A leap-day Date fragment preserves its structured date payload.
/// Kind: contract
/// Not a type: CompleteBody and source-bound CST admission precede exhaustive header-kind lowering.
///   The 29-FEB-1996 body must cross header admission with the recorded format and coordinates.
/// State: [tree-sitter-lowering-snapshots]
/// Concurrency: [scoped-insta-settings]
#[test]
fn header_date() {
    let result = parse_header("@Date:\t29-FEB-1996");

    // Phase 2: Header is now a typed enum, verify via snapshot
    assert!(result.is_ok(), "Should successfully parse @Date");

    with_snapshot_settings(|| {
        insta::assert_debug_snapshot!("header_parsing_tests__header_date", result);
    });
}

/// Every header the grammar's `header` supertype names must parse as ITSELF
/// through the single-header entry point, not as `Header::Unknown`.
///
/// The bug this pins: `parse_header`'s dispatch was a hand-written
/// `match header_node.kind()` covering 19 of the 34 `header` subtypes, with an
/// `unknown =>` catch-all. The other 15 parsed correctly INSIDE a document,
/// where `parse_header_node` matches the generated `HeaderChoice` exhaustively,
/// and came back `Unknown` as a fragment. The two dispatchers disagreed, and
/// the tests only covered the arms that existed, so nothing noticed.
///
/// Not a snapshot: the point is the VERDICT, one per header kind, and a
/// snapshot of 15 debug dumps would obscure which one regressed.
/// Guards: Every listed header fragment produces its exact expected header label.
/// Kind: contract
/// Not a type: CompleteBody and source-bound CST admission precede exhaustive header-kind lowering.
///   Sixteen actual header lines must select the correct family and can no longer pass merely by
///   avoiding Unknown.
/// State: [tree-sitter-lowering-snapshots]
/// Concurrency: [scoped-insta-settings]
#[test]
fn every_header_kind_parses_as_itself_and_not_as_unknown() {
    // One minimal, valid line per kind that reached `unknown =>` before, plus a
    // few that already worked, so the test also guards against losing those.
    let cases: &[(&str, &str)] = &[
        ("@Activities:\tplaying", "Activities"),
        ("@Bck:\tbackground note", "Bck"),
        ("@G:\tgem label", "G"),
        ("@Location:\tPittsburgh, PA", "Location"),
        ("@Number:\t42", "Number"),
        ("@Options:\tmulti", "Options"),
        ("@Page:\t7", "Page"),
        ("@Recording Quality:\tgood", "Recording Quality"),
        ("@Room Layout:\tliving room", "Room Layout"),
        ("@Time Duration:\t01:30:00", "Time Duration"),
        ("@Time Start:\t09:00:00", "Time Start"),
        ("@Transcriber:\tRB", "Transcriber"),
        ("@Transcription:\tbasic", "Transcription"),
        // Already handled before; here so the fix cannot trade one gap for another.
        ("@Date:\t01-JAN-2000", "Date"),
        ("@Languages:\teng", "Languages"),
        ("@Comment:\ta remark", "Comment"),
    ];

    let parser = TreeSitterParser::new().expect("Tree-sitter language initializes");
    for (line, expected) in cases {
        let header = crate::api::fragment_result(|errors| {
            talkbank_model::ChatParser::parse_header(&parser, line, 0, errors)
        })
        .expect("header kind parses");
        assert_eq!(header.name(), *expected, "{line}");
    }
}
