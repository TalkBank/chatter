//! GEM headers retain source ownership through optional group projection.
//!
//! Each of `@Bg`, `@Eg` and `@G` is one [`GemKind`]; the model builds the
//! header from it. Displaced nodes at both group and header boundaries are
//! surfaced independently.

use crate::error::ErrorSink;
use crate::generated_views::{
    AsRawNode, BgHeaderNode, EgHeaderNode, FreeTextNode, GHeaderNode, SourceBound,
};
use crate::model::{GemKind, Header, PlainKind};
use crate::parser::tree_parsing::parser_helpers::{Body, ContentSlot, HeaderSite, read_view_body};
use crate::parser::typed_cst::report_admission;
use talkbank_model::ParseOutcome;

macro_rules! gem_header {
    ($name:ident, $node:ident, $view:ident, $kind:expr) => {
        pub(super) fn $name<'tree>(
            typed: SourceBound<'tree, '_, $node<'tree>>,
            errors: &impl ErrorSink,
            cursor: &mut tree_sitter::TreeCursor<'tree>,
        ) -> ParseOutcome<Header> {
            let view = crate::generated_views::$view::SourceView::of(typed, cursor)
                .map_err(crate::CstFailure::from);
            let Ok(view) = report_admission(view, typed.raw_node(), errors) else {
                return ParseOutcome::Rejected;
            };
            let site = HeaderSite::from_walk(view.walk());
            let words = ContentSlot {
                missing: concat!("Missing ", stringify!($view), " label"),
                suggested_fix: None,
            };
            let header = match view.body().part1() {
                None => match site.complete_body(()) {
                    Ok(_) => ParseOutcome::Parsed($kind.bare()),
                    Err(failure) => failure.into_outcome(&site, errors),
                },
                Some(group) => {
                    match read_view_body::<FreeTextNode>(
                        &site,
                        group.part1(),
                        &words,
                        errors,
                        cursor,
                    ) {
                        Ok(Body::Empty(separator)) => {
                            ParseOutcome::Parsed(PlainKind::Gem($kind).empty(separator))
                        }
                        Ok(Body::Written { text, .. }) => {
                            ParseOutcome::Parsed($kind.labelled(text))
                        }
                        Err(failure) => failure.into_outcome(&site, errors),
                    }
                }
            };
            site.surface_displaced(errors);
            header
        }
    };
}

gem_header!(bg, BgHeaderNode, bg_header, GemKind::Begin);
gem_header!(eg, EgHeaderNode, eg_header, GemKind::End);
gem_header!(g, GHeaderNode, g_header, GemKind::Lazy);
