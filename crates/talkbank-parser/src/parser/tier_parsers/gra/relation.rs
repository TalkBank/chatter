//! Field-level parser for `%gra` relation tuples.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#Grammatical_Relations>
//! - <https://talkbank.org/0info/manuals/CHAT.html#GrammaticalRelations_Tier>

use crate::generated_views::{AsRawNode, GraRelationNode, SourceBound, gra_relation};
use crate::parser::node_span::span_of;
use crate::parser::typed_cst::{require_clean_view, required_view_slice};
use talkbank_model::ParseOutcome;
use talkbank_model::model::{GraNumberFields, GrammaticalRelation, GrammaticalRelationType};
use talkbank_model::{DiagnosticLocation, ErrorCode, ErrorSink, ParseError};
use tree_sitter::TreeCursor;

/// Admit the three named fields of a source-owned relation before modeling
/// its numbers and label. The surrounding tier records each refusal and
/// continues with the remaining relations.
pub(super) fn parse_gra_relation<'tree>(
    source_node: SourceBound<'tree, '_, GraRelationNode<'tree>>,
    errors: &impl ErrorSink,
    cursor: &mut TreeCursor<'tree>,
) -> Result<ParseOutcome<GrammaticalRelation>, crate::CstFailure> {
    const RULE: &str = "gra_relation";
    let relation_span = span_of(source_node.raw_node());
    let view = gra_relation::SourceView::of(source_node, cursor)?;
    require_clean_view(view.walk(), RULE)?;
    let body = view.body();
    let index_text = required_view_slice(body.index(), RULE, "index")?.text();
    let head_text = required_view_slice(body.head(), RULE, "head")?.text();
    let relation_text = required_view_slice(body.relation(), RULE, "relation")?.text();
    let numbers = match GraNumberFields::admit(index_text, head_text) {
        Ok(numbers) => numbers,
        Err(rejection) => {
            let text = rejection.field_text(index_text, head_text);
            let error = ParseError::new(
                rejection.code(),
                DiagnosticLocation::new(relation_span),
                rejection.message(text),
            )
            .with_suggestion(rejection.suggestion());
            errors.report(error);
            return Ok(ParseOutcome::rejected());
        }
    };

    let relation = match GrammaticalRelationType::new(relation_text) {
        Ok(relation) => relation,
        Err(error) => {
            errors.report(ParseError::new(
                ErrorCode::MalformedGrammarRelation,
                DiagnosticLocation::new(relation_span),
                error.to_string(),
            ));
            return Ok(ParseOutcome::rejected());
        }
    };

    Ok(ParseOutcome::parsed(numbers.with_relation(relation)))
}
