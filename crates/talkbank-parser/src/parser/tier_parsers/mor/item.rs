//! Lower a morphology item and its post-clitics from their placed source.

use super::word::parse_mor_word;
use crate::generated_views::{MorContentNode, SourceBound};
use crate::node_types::{MOR_CONTENT, MOR_POST_CLITIC};
use crate::parser::typed_cst::{CstFailure, require_clean_view, required_view_member};
use talkbank_model::model::Mor;
use talkbank_model::{ErrorSink, ParseOutcome};
use tree_sitter::TreeCursor;

/// A model item requires its main word and every selected clitic to lower.
pub(super) fn parse_mor_content<'tree>(
    typed: SourceBound<'tree, '_, MorContentNode<'tree>>,
    errors: &impl ErrorSink,
    cursor: &mut TreeCursor<'tree>,
) -> Result<ParseOutcome<Mor>, CstFailure> {
    let view = crate::generated_views::mor_content::SourceView::of(typed, cursor)
        .map_err(crate::CstFailure::from)?;
    require_clean_view(view.walk(), MOR_CONTENT)?;
    let body = view.body();
    let main = required_view_member(body.main(), MOR_CONTENT, "main")?;
    let ParseOutcome::Parsed(main) = parse_mor_word(main, errors, cursor)? else {
        return Ok(ParseOutcome::Rejected);
    };

    let mut post_clitics = Vec::new();
    for member in body.post_clitics().iter() {
        let clitic = required_view_member::<crate::generated_views::MorPostCliticNode>(
            member,
            MOR_CONTENT,
            "post_clitics",
        )?;
        let view = crate::generated_views::mor_post_clitic::SourceView::of(clitic, cursor)
            .map_err(crate::CstFailure::from)?;
        require_clean_view(view.walk(), MOR_POST_CLITIC)?;
        let word = required_view_member(view.body().mor_word(), MOR_POST_CLITIC, "mor_word")?;
        let ParseOutcome::Parsed(word) = parse_mor_word(word, errors, cursor)? else {
            return Ok(ParseOutcome::Rejected);
        };
        post_clitics.push(word);
    }

    Ok(ParseOutcome::parsed(
        Mor::new(main).with_post_clitics(post_clitics),
    ))
}
