//! Lower morphology words from source-owned, deterministic positions.
//!
//! Lexical classes and the ordering of feature values are shared model
//! invariants. A walked CST fixes each token's source, including the feature
//! value after its hyphen, before those model admissions run.

use crate::generated_views::{
    AsRawNode, MorFeatureNode, MorFeatureValueNode, MorLemmaNode, MorPosNode, MorWordNode,
    SourceBound,
};
use crate::node_types::{MOR_FEATURE, MOR_WORD};
use crate::parser::node_span::span_of;
use crate::parser::typed_cst::{CstFailure, require_clean_view, required_view_member};
use talkbank_model::model::dependent_tier::{
    MorFeatures, MorStem, MorWord, PosCategory, admit_lexed,
};
use talkbank_model::{ErrorSink, ParseOutcome};
use tree_sitter::TreeCursor;

/// Establish the word and its readable feature values before model admission.
pub(super) fn parse_mor_word<'tree>(
    typed: SourceBound<'tree, '_, MorWordNode<'tree>>,
    errors: &impl ErrorSink,
    cursor: &mut TreeCursor<'tree>,
) -> Result<ParseOutcome<MorWord>, CstFailure> {
    let view = crate::generated_views::mor_word::SourceView::of(typed, cursor)
        .map_err(crate::CstFailure::from)?;
    require_clean_view(view.walk(), MOR_WORD)?;
    let body = view.body();
    let pos = required_view_member::<MorPosNode>(body.mor_pos(), MOR_WORD, "mor_pos")?;
    let lemma = required_view_member::<MorLemmaNode>(body.mor_lemma(), MOR_WORD, "mor_lemma")?;
    let mut features: smallvec::SmallVec<[&str; 4]> = smallvec::SmallVec::new();
    for member in body.part3().iter() {
        let feature = required_view_member::<MorFeatureNode>(member, MOR_WORD, "mor_feature")?;
        let view = crate::generated_views::mor_feature::SourceView::of(feature, cursor)
            .map_err(crate::CstFailure::from)?;
        require_clean_view(view.walk(), MOR_FEATURE)?;
        let value = required_view_member::<MorFeatureValueNode>(
            view.body().mor_feature_value(),
            MOR_FEATURE,
            "mor_feature_value",
        )?;
        features.push(value.text());
    }

    // Each part is admitted by the model, which classifies a refusal once
    // (`LexedMorRefusal`): a class the grammar shares with it refused is a
    // parser fault, a structure refused (a colon or comma with an empty side,
    // a feature's shape or order) is the transcript's unreadable item. The
    // first refused part rejects the word.
    let word = span_of(typed.raw_node());
    let ParseOutcome::Parsed(pos) = admit_lexed(PosCategory::new(pos.text()), word, errors) else {
        return Ok(ParseOutcome::rejected());
    };
    let ParseOutcome::Parsed(lemma) = admit_lexed(MorStem::new(lemma.text()), word, errors) else {
        return Ok(ParseOutcome::rejected());
    };
    let ParseOutcome::Parsed(features) =
        admit_lexed(MorFeatures::from_written(features), word, errors)
    else {
        return Ok(ParseOutcome::rejected());
    };
    Ok(ParseOutcome::parsed(
        MorWord::new(pos, lemma).with_features(features),
    ))
}
