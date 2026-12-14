//! `%gra` tier-level parsing logic.
//!
//! Converts one `%gra` line into a `GraTier` by decoding each whitespace-
//! separated `index|head|relation` triple.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#Grammatical_Relations>
//! - <https://talkbank.org/0info/manuals/CHAT.html#GrammaticalRelations_Tier>

use super::relation::parse_gra_relation;
use crate::generated_views::{GraContentsNode, GraRelationNode, gra_contents};
use crate::parser::tier_parsers::located::HealthyTierEnvelope;
use crate::parser::typed_cst::{require_clean_view, required_view_member};
use talkbank_model::model::{GraLowering, GraTier};
use talkbank_model::{ErrorSink, ParseOutcome};
use tree_sitter::TreeCursor;

/// Lower a document graph whose whole source passed native recovery admission.
pub(in crate::parser) fn parse_healthy_gra_envelope<'tree, 'source>(
    selected: HealthyTierEnvelope<'tree, 'source, GraContentsNode<'tree>>,
    errors: &impl ErrorSink,
    cursor: &mut TreeCursor<'tree>,
) -> Result<ParseOutcome<GraTier>, crate::CstFailure> {
    selected.lower(|contents, _, span| {
        const RULE: &str = "gra_contents";
        let view = gra_contents::SourceView::of(contents, cursor)?;
        require_clean_view(view.walk(), RULE)?;
        let body = view.body();
        let mut relation = |slot| {
            let selected = required_view_member::<GraRelationNode>(slot, RULE, "gra_relation")?;
            parse_gra_relation(selected, errors, cursor)
        };
        let first = relation(body.gra_relation())?;
        // Each further relation has a separator. Extras can only increase
        // this initial capacity bound, which avoids counting the repeat again.
        let mut lowering = GraLowering::start(first, view.walk().children().len().div_ceil(2));
        for pair in body.part1().iter() {
            lowering.record(relation(pair.gra_relation())?);
        }
        Ok(lowering.finish(span))
    })
}
