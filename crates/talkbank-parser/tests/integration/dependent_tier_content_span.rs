// Test code: the panic-family clippy lints are relaxed by policy.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::todo,
    clippy::unimplemented
)]

//! `DependentTierEntry::content_span` must agree with the source it describes.
//!
//! The parser records the body from its selected source boundaries. These
//! runtime-byte contracts survive that representation change: geometry is
//! separate from syntax validity, wire trust and semantic model equality.

use talkbank_parser::TreeSitterParser;

const HEAD: &str = "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Target_Child\n\
@ID:\teng|test|CHI||female|||Target_Child|||\n";

/// Every dependent tier's `content_span` slices to exactly its content text.
fn assert_content_spans(source: &str, expected: &[(&str, &str)]) {
    let parser = TreeSitterParser::new().expect("parser");
    let observed = crate::common::SourceObservation::observe(&parser, source);
    let mut seen = Vec::new();
    for utterance in observed.model().utterances() {
        for entry in &utterance.dependent_tiers {
            let span = entry.content_span().expect("a real span");
            let text = observed
                .source()
                .get(span.to_range())
                .expect("the native content range reads its own source");
            seen.push((entry.kind(), text));
        }
    }
    assert_eq!(seen.as_slice(), expected);
}

/// Surviving category: behaviour a signature cannot describe. `-> Option<Span>`
/// cannot say the span lands on the content and not on the label.
/// Guards: Dependent content ranges exclude label and final newline bytes.
/// Kind: boundary
/// Not a type: Native source observations retain the producing source model and completed
///   diagnostics. Closed header line and tier alternatives carry their structural identity after
///   actual lexical admission. The actual co-hello MOR tier must select exactly its body spelling
///   from the same captured source.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn content_span_excludes_the_label_and_the_newline() {
    assert_content_spans(
        &format!("{HEAD}*CHI:\thello .\n%mor:\tco|hello .\n@End\n"),
        &[("mor", "co|hello .")],
    );
}

/// A label of a different length, so the arithmetic cannot be coincidence.
/// Guards: Dependent content ranges preserve label-length-independent body selection.
/// Kind: boundary
/// Not a type: Native source observations retain the producing source model and completed
///   diagnostics. Closed header line and tier alternatives carry their structural identity after
///   actual lexical admission. Actual com and xfoo source labels must select their distinct
///   original body text without including either prefix.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn content_span_is_right_for_labels_of_other_lengths() {
    assert_content_spans(
        &format!("{HEAD}*CHI:\thello .\n%com:\ta remark\n%xfoo:\tcustom text\n@End\n"),
        &[("com", "a remark"), ("xfoo", "custom text")],
    );
}

/// The separator carries illegal trailing whitespace, so the content starts
/// after it rather than one byte past the colon.
/// Guards: Dependent content ranges start after retained separator whitespace.
/// Kind: boundary
/// Not a type: Native source observations retain the producing source model and completed
///   diagnostics. Closed header line and tier alternatives carry their structural identity after
///   actual lexical admission. The raw com line with two illegal separator spaces must select
///   exactly spaced-remark body text.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn content_span_starts_after_an_illegal_trailing_space() {
    assert_content_spans(
        &format!("{HEAD}*CHI:\thello .\n%com:\t  spaced remark\n@End\n"),
        &[("com", "spaced remark")],
    );
}

/// The last tier before `@End`, in case the whole-line span ends differently.
/// Guards: Final dependent content ranges stop before the document ending.
/// Kind: boundary
/// Not a type: Native source observations retain the producing source model and completed
///   diagnostics. Closed header line and tier alternatives carry their structural identity after
///   actual lexical admission. The actual one-root grammar relation before End must select exactly
///   its complete relation body.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn content_span_is_right_for_the_final_tier_of_a_file() {
    assert_content_spans(
        &format!("{HEAD}*CHI:\thi .\n%gra:\t1|0|INCROOT\n@End\n"),
        &[("gra", "1|0|INCROOT")],
    );
}
