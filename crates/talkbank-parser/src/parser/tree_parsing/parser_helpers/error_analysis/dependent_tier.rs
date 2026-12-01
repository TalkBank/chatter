//! Error analysis specialized for dependent-tier failures.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Morphological_Tier>
//! - <https://talkbank.org/0info/manuals/CHAT.html#GrammaticalRelations_Tier>

use crate::error::{DiagnosticLocation, ErrorCode, ErrorContext, ParseError};
use crate::parser::tree_parsing::helpers::ReadableRecovery;
use talkbank_model::generated::dependent_tier_labels::StandardDependentTierKind;
use tree_sitter::Node;

/// Classifies one dependent-tier error node with optional tier context: the
/// standard tier the node lies in, when the caller's typed node says so.
pub(crate) fn analyze_dependent_tier_error_with_context(
    error_node: Node,
    source: &str,
    tier: Option<StandardDependentTierKind>,
) -> ParseError {
    let recovery = match ReadableRecovery::admit(error_node, source) {
        Some(recovery) => recovery,
        None => {
            return crate::parser::typed_cst::cst_failure_diagnostic(
                error_node,
                source,
                crate::generated_views::SourceBindingError::InvalidRange,
            );
        }
    };
    analyze_readable_dependent_error(recovery, tier)
}

/// Text and coordinates come from the same checked admission. The classifier
/// cannot receive independent text or an out-of-range source span.
pub(crate) fn analyze_readable_dependent_error(
    recovery: ReadableRecovery<'_, '_>,
    tier: Option<StandardDependentTierKind>,
) -> ParseError {
    let node = recovery.node();
    let start = node.start_byte();
    let end = node.end_byte();
    let source = recovery.source();
    let error_text = recovery.text();

    // There is no `%gra:` branch here. One fired on that substring anywhere
    // in the ERROR's text until 2026-09-08 and called it E710, "non-numeric
    // index", on an `%eng` body that mentioned `%gra:` and on junk after a
    // well-formed relation alike; this parser's one producer of E710 is the
    // typed relation parser (`tier_parsers/gra/relation.rs`), which knows a
    // head field when it has one (the re2c backend has its own). A `%gra`
    // recovery node is the generic E316 below.

    // E702: a recovery ERROR carrying content inside a `%mor` tier is an
    // item the grammar could not lex. The diagnostic is the model's one
    // unlexed-item E702 (`unlexed_mor_item`), which the re2c backend reports
    // for the same items, so the code and wording are one decision.
    //
    // The recovery stretch is wherever the grammar gave up, often inside the
    // item (`óun` of `nóun|dog`), so the diagnostic names the whole item
    // holding the stretch's first character, as re2c does: both parsers then
    // point at the same bytes and quote the same item. The message states
    // only the shape the text lacks; an earlier one here named a missing
    // pipe, and `%mor:\tco| .` was told so with its pipe present.
    if matches!(tier, Some(StandardDependentTierKind::Mor)) && !error_text.is_empty() {
        let item = enclosing_mor_item(source, start, end);
        return talkbank_model::unlexed_mor_item(item, &source[item.to_range()]);
    }

    // Recovery text does not establish typed main-tier separator items.
    // E258 belongs to the main-tier spacing check (`check_spacing`);
    // dependent-tier punctuation must not bypass that semantic admission.
    // Unrecognized dependent content remains invalid through this fallback.
    ParseError::new(
        ErrorCode::UnparsableContent,
        DiagnosticLocation::from_offsets(start, end),
        ErrorContext::new(source, talkbank_model::Span::new(start, end), error_text),
        format!(
            "Unparsable content on dependent tier: '{}'",
            match error_text.lines().next() {
                Some(line) => line,
                None => error_text,
            }
        ),
    )
    .with_suggestion("Check dependent tier format, each entry must follow the tier-specific syntax")
}

/// Whether `byte` separates `%mor` items: the grammar's whitespace (a space,
/// or a tab or line ending of a continuation). Any other character, a
/// no-break space included, belongs to its item, as in the re2c lexer.
const fn separates_mor_items(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\r' | b'\n')
}

/// The whitespace-delimited `%mor` item holding the first non-separator byte
/// of the recovery stretch `start..end`, or the stretch itself when it is
/// only separators. The separators are ASCII, so every bound found is a
/// character boundary of `source`.
fn enclosing_mor_item(source: &str, start: usize, end: usize) -> talkbank_model::Span {
    let bytes = source.as_bytes();
    let Some(first) = (start..end).find(|&index| !separates_mor_items(bytes[index])) else {
        return talkbank_model::Span::new(start, end);
    };
    let item_start = bytes[..first]
        .iter()
        .rposition(|&byte| separates_mor_items(byte))
        .map_or(0, |separator| separator + 1);
    let item_end = bytes[first..]
        .iter()
        .position(|&byte| separates_mor_items(byte))
        .map_or(bytes.len(), |offset| first + offset);
    talkbank_model::Span::new(item_start, item_end)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TreeSitterParser;

    /// Guards: Morphology recovery classification follows readable source admission.
    /// Kind: boundary
    /// Not a type: SourceBound and selected range admission retain the exact native tree, readable
    ///   slices and structured choices through lowering. The empty-POS native ERROR must classify with
    ///   MOR context while incompatible empty and split UTF8 sources report intrinsic faults.
    /// State: [native-parser-embedded-bytes]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn real_morphology_recovery_requires_a_readable_source_range() {
        let source = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../spec/rules/E702/first-item-without-pos.cha"
        ));
        let parser = TreeSitterParser::new().expect("grammar");
        let parsed = parser.parse_source(source).expect("parse");
        let mut pending = vec![parsed.root_node().node()];
        let mut witnessed = 0;
        while let Some(node) = pending.pop() {
            let mut cursor = node.walk();
            pending.extend(node.children(&mut cursor));
            if !node.is_error() || node.start_byte() == node.end_byte() {
                continue;
            }
            let original = analyze_dependent_tier_error_with_context(
                node,
                source,
                Some(StandardDependentTierKind::Mor),
            );
            if original.code != ErrorCode::InvalidMorphologyFormat {
                continue;
            }
            witnessed += 1;
            // Make the range end inside a multibyte character, independently
            // of the actual token's length and offset. This is boundary input,
            // not a synthetic CHAT fixture or a fabricated CST node.
            let split_utf8 = format!("{}é", "x".repeat(node.end_byte() - 1));
            for incompatible in ["", split_utf8.as_str()] {
                assert!(ReadableRecovery::admit(node, incompatible).is_none());
                assert_eq!(
                    analyze_dependent_tier_error_with_context(
                        node,
                        incompatible,
                        Some(StandardDependentTierKind::Mor)
                    )
                    .code,
                    ErrorCode::InternalError,
                );
            }
        }
        assert!(
            witnessed > 0,
            "retained empty-POS fixture must supply real morphology recovery"
        );
    }
}
