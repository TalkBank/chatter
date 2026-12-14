//! Lowers generated bullet-text choices in source order, retaining recovery.
use crate::error::ErrorSink;
use crate::generated_views::{
    AsRawNode, BulletNode, ContinuationNode, InlinePicNode, Placement, Recovery, SourceBound,
    SourceWalk, SpaceNode, TextSegmentNode, TextWithBulletsNode,
};
use crate::parser::tree_parsing::helpers::unexpected_node_error;
use crate::parser::tree_parsing::parser_helpers::{check_not_missing, surface_displaced_node};

use smallvec::SmallVec;
use talkbank_model::ParseOutcome;
use talkbank_model::model::{BulletContent, BulletContentSegment, BulletTextSlice};
use tree_sitter::Node;

use super::{BulletTextNode, inline_bullet::parse_inline_bullet, inline_pic::parse_inline_pic};

/// Parse only one of the grammar's two bullet-text carriers.
///
/// The generated choices own text/bullet/picture dispatch and each nested
/// group's trailing spaces. Recovery slots and displaced sinks remain visible;
/// a typed carrier does not certify that its children are free of recovery.
pub fn parse_bullet_content<'tree>(
    typed: BulletTextNode<'tree, '_>,
    errors: &impl ErrorSink,
    cursor: &mut tree_sitter::TreeCursor<'tree>,
) -> Result<ParseOutcome<BulletContent>, crate::CstFailure> {
    let mut sink = SegmentSink {
        errors,
        segments: ParseOutcome::Parsed(SmallVec::new()),
    };
    match typed {
        BulletTextNode::Text(node) => sink.visit_text(node, cursor)?,
        BulletTextNode::Pictures(node) => {
            const RULE: &str = "text_with_bullets_and_pics";
            let view =
                crate::generated_views::text_with_bullets_and_pics::SourceView::of(node, cursor)
                    .map_err(crate::CstFailure::from)?;
            sink.visit(view.walk(), RULE, cursor)?;
        }
    }
    Ok(sink
        .segments
        .map(|segments| BulletContent::new(segments.into_vec())))
}

/// Check media syntax in a user-defined body that retains its own source text.
pub(crate) fn inspect_bullet_text<'tree>(
    typed: SourceBound<'tree, '_, TextWithBulletsNode<'tree>>,
    errors: &impl ErrorSink,
    cursor: &mut tree_sitter::TreeCursor<'tree>,
) -> Result<(), crate::CstFailure> {
    SegmentSink {
        errors,
        segments: InspectSegments,
    }
    .visit_text(typed, cursor)
}

trait Segments {
    fn keep(&mut self, materialize: impl FnOnce() -> BulletContentSegment);

    /// Discard a failed assembly while the visitor continues to report findings.
    fn reject(&mut self);
}

impl Segments for ParseOutcome<SmallVec<[BulletContentSegment; 4]>> {
    fn keep(&mut self, materialize: impl FnOnce() -> BulletContentSegment) {
        if let Self::Parsed(segments) = self {
            segments.push(materialize());
        }
    }

    fn reject(&mut self) {
        *self = Self::Rejected;
    }
}

struct InspectSegments;

impl Segments for InspectSegments {
    fn keep(&mut self, _materialize: impl FnOnce() -> BulletContentSegment) {}
    fn reject(&mut self) {}
}

/// Visit admitted source for either inspection or structured materialization.
struct SegmentSink<'errors, E, S> {
    errors: &'errors E,
    segments: S,
}

impl<E: ErrorSink, S: Segments> SegmentSink<'_, E, S> {
    fn visit_text<'tree>(
        &mut self,
        node: SourceBound<'tree, '_, TextWithBulletsNode<'tree>>,
        cursor: &mut tree_sitter::TreeCursor<'tree>,
    ) -> Result<(), crate::CstFailure> {
        const RULE: &str = "text_with_bullets";
        let view = crate::generated_views::text_with_bullets::SourceView::of(node, cursor)
            .map_err(crate::CstFailure::from)?;
        self.visit(view.walk(), RULE, cursor)
    }

    fn visit<'tree, R>(
        &mut self,
        walk: &SourceWalk<'tree, '_, R>,
        rule: &'static str,
        cursor: &mut tree_sitter::TreeCursor<'tree>,
    ) -> Result<(), crate::CstFailure> {
        for &(child, placement) in walk.children() {
            match placement {
                Placement::Placed { .. } => {
                    if child.typed::<SpaceNode>().is_some() {
                        continue;
                    }
                    if child.raw_node().is_missing() {
                        self.missing(child.raw_node());
                    } else if let Some(text) = child.typed::<TextSegmentNode>() {
                        self.text(text);
                    } else if let Some(bullet) = child.typed::<BulletNode>() {
                        self.bullet(bullet, cursor)?;
                    } else if let Some(picture) = child.typed::<InlinePicNode>() {
                        self.picture(picture);
                    } else if child.typed::<ContinuationNode>().is_some() {
                        self.segments.keep(BulletContentSegment::continuation);
                    } else {
                        return Err(crate::CstFailure::DeterministicRuleMismatch { rule });
                    }
                }
                Placement::Listed(Recovery::Error) => {
                    self.errors.report(unexpected_node_error(
                        child.raw_node(),
                        child.source(),
                        "bullet_content",
                    ));
                }
                Placement::Listed(Recovery::Unexpected) => {
                    surface_displaced_node(
                        child.language_node(),
                        child.source(),
                        rule,
                        self.errors,
                    );
                }
                Placement::Extra => {}
            }
        }
        Ok(())
    }

    fn missing(&mut self, node: Node<'_>) {
        check_not_missing(node, self.errors, "bullet_content");
        self.segments.reject();
    }

    fn text<'tree>(&mut self, typed: SourceBound<'tree, '_, TextSegmentNode<'tree>>) {
        match BulletTextSlice::new(typed.text()) {
            Ok(text) => self
                .segments
                .keep(|| BulletContentSegment::Text(text.into_owned())),
            Err(error) => {
                self.errors.report(talkbank_model::ParseError::at_location(
                    talkbank_model::ErrorCode::UnparsableContent,
                    crate::parser::node_span::span_of(typed.raw_node()),
                    error.to_string(),
                ));
                self.segments.reject();
            }
        }
    }

    fn bullet<'tree>(
        &mut self,
        typed: SourceBound<'tree, '_, BulletNode<'tree>>,
        cursor: &mut tree_sitter::TreeCursor<'tree>,
    ) -> Result<(), crate::CstFailure> {
        let bullet = parse_inline_bullet(typed, self.errors, cursor)?;
        self.segments.keep(|| match bullet {
            ParseOutcome::Parsed((start, end)) => BulletContentSegment::bullet(start, end),
            ParseOutcome::Rejected => {
                BulletContentSegment::UnparsedBullet(talkbank_model::UnparsedBullet::new(
                    crate::parser::node_span::span_of(typed.raw_node()),
                    typed.text(),
                ))
            }
        });
        Ok(())
    }

    fn picture<'tree>(&mut self, typed: SourceBound<'tree, '_, InlinePicNode<'tree>>) {
        match parse_inline_pic(typed, self.errors) {
            ParseOutcome::Parsed(filename) => self.segments.keep(|| filename.into_segment()),
            ParseOutcome::Rejected => self.segments.reject(),
        }
    }
}
