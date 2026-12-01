//! A temporal violation does not reset either timing sequence.

use talkbank_model::SourceIndex;
use talkbank_parser_tests::from_source::{Rules, reviewed_fixture};
use talkbank_parser_tests::repo_paths::spec_example;
use talkbank_parser_tests::test_error::TestError;

/// Guards: After the second written interval goes backward, the next timed turn is
///   compared with it even though an untimed turn intervenes.
/// Kind: transcript
/// Not a type: Timed turns carry their source selection and advance both applicable timelines.
///   Only written intervals can distinguish the immediate predecessor from an earlier interval
///   with a greater end. Comparing reported lines picks up spillover onto the final turn.
/// State: The checked-in E701 example is immutable. Parsing and validation consult no media,
///   clock or cache.
/// Concurrency: The fixture's source and completed review belong to this invocation.
#[test]
fn a_reported_interval_still_becomes_the_predecessor() -> Result<(), TestError> {
    let source = spec_example("rules/E701/reported-interval-still-becomes-the-predecessor.cha");
    let reviewed = reviewed_fixture(&source, Rules::Default)?;
    let index = SourceIndex::new(reviewed.source());
    let mut lines = reviewed
        .diagnostics()
        .map(|finding| {
            finding
                .location
                .span()
                .map(|span| index.line_col_of(span.start()).0 + 1)
        })
        .collect::<Vec<_>>();
    lines.sort_unstable();
    lines.dedup();
    if lines == [Some(8)] {
        Ok(())
    } else {
        Err(TestError::Failure(format!(
            "expected the second timed turn alone to be flagged, found lines {lines:?}"
        )))
    }
}
