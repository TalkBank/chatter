//! Present the relation and its model-owned dependency neighborhood.

use std::convert::Infallible;

use crate::alignment::formatters::format_mor_item;
use crate::alignment::types::AlignmentHoverInfo;
use crate::alignment::view::{GraHover, GraView, NativeUtteranceView};
use talkbank_model::alignment::{GraHeadRef, GraNeighborhoodHead};
use talkbank_model::model::{
    ChatString, ChatWriter, GrammaticalRelation, MorChunkPosition, WriteChat,
};

/// Build hover info for a `%gra` relation under the cursor.
pub fn find_gra_tier_hover_info(
    source_view: &NativeUtteranceView<'_>,
) -> Option<AlignmentHoverInfo> {
    let view = GraView::new(source_view)?;
    let info = match view.at_hover()? {
        GraHover::Linked { neighborhood, host } => {
            let head = match neighborhood.head() {
                GraNeighborhoodHead::Root => "ROOT".into(),
                GraNeighborhoodHead::Chunk(chunk) => chunk_label(chunk),
                GraNeighborhoodHead::Unresolved(index) => format!("word {index}"),
            };
            let mut info = relation_hover(
                neighborhood.relation(),
                chunk_label(neighborhood.source()),
                head,
            );
            if !neighborhood.dependents().is_empty() {
                let text = ChatString::render(|text| {
                    for (ordinal, dependent) in neighborhood.dependents().iter().enumerate() {
                        if ordinal > 0 {
                            text.write_str(", ")?;
                        }
                        write_chunk_label(dependent.chunk(), text)?;
                        text.write_str(" (")?;
                        dependent.relation().write_chat(text)?;
                        text.write_str(")")?;
                    }
                    Ok(())
                });
                info.details.push(("Dependents".into(), text));
            }
            if let Some((item, source)) = host {
                info.aligned_to_mor = Some(format_mor_item(item));
                info.aligned_to_main = Some(source.to_chat_string());
            }
            info
        }
        GraHover::Local(relation) => {
            let head = match relation.head() {
                GraHeadRef::Root => "ROOT".into(),
                GraHeadRef::Word(index) => format!("word {index}"),
            };
            relation_hover(relation, format!("word {}", relation.index()), head)
        }
    };
    Some(info)
}

fn relation_hover(
    relation: &GrammaticalRelation,
    word: String,
    head: String,
) -> AlignmentHoverInfo {
    AlignmentHoverInfo::new("Grammatical Relation", relation.to_string()).with_details(vec![
        ("Word".into(), word),
        ("Relation".into(), relation.relation().to_string()),
        ("Head".into(), head),
    ])
}

fn chunk_label(chunk: MorChunkPosition<'_>) -> String {
    ChatString::render(|text| write_chunk_label(chunk, text))
}

fn write_chunk_label(chunk: MorChunkPosition<'_>, text: &mut ChatString) -> Result<(), Infallible> {
    if let Some(lemma) = chunk.chunk().lemma() {
        text.write_str(lemma)
    } else {
        text.write_str("word ")?;
        (chunk.index().as_usize() + 1).write_chat(text)
    }
}
