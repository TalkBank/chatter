//! Parser for structured `bullet` nodes in tier text.

use crate::error::{DiagnosticLocation, ErrorCode, ErrorSink, ParseError};
use crate::generated_views::{AsRawNode, BulletNode, SourceBound};
use crate::parser::node_span::span_of;
use crate::parser::tree_parsing::media_bullet::parse_bullet_node;
use talkbank_model::ParseOutcome;
use tree_sitter::TreeCursor;

/// Inline-tier policy excludes the all-zero pair, independently of time ordering.
struct InlineBulletTimes((u64, u64));

impl InlineBulletTimes {
    fn admit(times: (u64, u64)) -> Option<Self> {
        if times == (0, 0) {
            None
        } else {
            Some(Self(times))
        }
    }

    fn into_pair(self) -> (u64, u64) {
        self.0
    }
}

/// Converts one structured `bullet` node to `(start_ms, end_ms)`.
pub(super) fn parse_inline_bullet<'tree>(
    typed: SourceBound<'tree, '_, BulletNode<'tree>>,
    errors: &impl ErrorSink,
    cursor: &mut TreeCursor<'tree>,
) -> Result<ParseOutcome<(u64, u64)>, crate::CstFailure> {
    let node = typed.raw_node();
    // Text-tier bullet content keeps only the times; its own span is the
    // enclosing segment's.
    let (start_ms, end_ms) = match parse_bullet_node(typed, errors, cursor) {
        Ok(bullet) => (bullet.timing.start_ms, bullet.timing.end_ms),
        Err(crate::parser::tree_parsing::media_bullet::BulletRejection::Producer(fault)) => {
            return Err(fault);
        }
        // "could not extract timestamps" said nothing a reader could act on,
        // and its context carried an empty string where the bullet text
        // belongs. The rejection knows which of the four routes it took.
        Err(why) => {
            crate::parser::tree_parsing::media_bullet::report_bullet_rejection(node, &why, errors);
            return Ok(ParseOutcome::rejected());
        }
    };

    let Some(times) = InlineBulletTimes::admit((start_ms, end_ms)) else {
        errors.report(ParseError::new(
            ErrorCode::InvalidMediaBullet,
            DiagnosticLocation::new(span_of(node)),
            "Invalid bullet: both start and end timestamps are 0",
        ));
        return Ok(ParseOutcome::rejected());
    };

    Ok(ParseOutcome::parsed(times.into_pair()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TreeSitterParser;
    use crate::error::ErrorCollector;

    /// Guards: Only a zero-zero inline interval receives invalid-bullet rejection at this boundary.
    /// Kind: contract
    /// Not a type: SourceBound and ReadableRecovery retain the exact producing tree and admitted
    ///   source ranges before model lowering. Four source mutations of the authored E360 specimen
    ///   distinguish zero-pair policy from reversed or positive intervals.
    /// State: [native-tree-identity]
    /// Concurrency: [native-tree-isolation]
    #[test]
    fn real_inline_bullets_preserve_the_zero_pair_policy() {
        let parser = TreeSitterParser::new().expect("grammar");
        for times in [(0, 0), (0, 1), (1, 0), (1, 2)] {
            // Each case is parsed from its own source: no substitution of the
            // timestamp text underneath an already-produced tree.
            let fixture = include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../spec/rules/E360/an-inline-dependent-tier-bullet-rejects-the-all-zero-pair.cha"
            ));
            let source = fixture.replace(
                "\u{15}0_0\u{15}",
                &format!("\u{15}{}_{}\u{15}", times.0, times.1),
            );
            let parsed = parser.parse_source(&source).expect("parse");
            assert!(!parsed.root_node().node().has_error());
            let mut witnessed = 0;
            for region in parsed.root().expect("root").descendants() {
                let region = region.expect("readable descendant");
                let Some(bullet) = region.typed::<BulletNode>() else {
                    continue;
                };
                let errors = ErrorCollector::new();
                let mut cursor = region.raw_node().walk();
                let result = parse_inline_bullet(bullet, &errors, &mut cursor)
                    .expect("source-bound bullet producer")
                    .into_option();
                let diagnostics = errors.into_vec();
                if times == (0, 0) {
                    assert!(result.is_none());
                    assert_eq!(diagnostics.len(), 1);
                    assert_eq!(diagnostics[0].code, ErrorCode::InvalidMediaBullet);
                } else {
                    assert_eq!(result, Some(times));
                    assert!(diagnostics.is_empty());
                }
                // No independent source argument exists at this leaf boundary.
                witnessed += 1;
            }
            assert_eq!(witnessed, 1);
        }
    }
}
