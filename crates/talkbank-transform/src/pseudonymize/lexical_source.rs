//! Exact lexical source fields, never a raw-text tokenization fallback.

use talkbank_model::model::WriteChat;
use talkbank_model::{Word, WordContent};
use talkbank_parser::generated_views::{
    AsRawNode, ParsedSource, ShorteningNode, SourceSlice, StandaloneWordNode, UnderscoreNode,
    Verdict, WordSegmentNode,
};

/// Sensitive proposed edit to one generated lexical field.
/// A collection of these is not permission to write document output.
pub struct LexicalEdit<'input> {
    source: SourceSlice<'input, 'input>,
    replacement: String,
}

impl LexicalEdit<'_> {
    /// Exact original spelling, including parentheses for a shortening.
    pub fn original(&self) -> &str {
        self.source.text()
    }

    /// Byte range within the producing document, not an independently supplied string.
    pub fn range(&self) -> std::ops::Range<usize> {
        self.source.raw_node().byte_range()
    }

    /// Proposed text; empty means removal of a later lexical piece.
    pub fn replacement(&self) -> &str {
        &self.replacement
    }
}

impl<'input> LexicalEdit<'input> {
    pub(super) fn new(source: SourceSlice<'input, 'input>, replacement: String) -> Self {
        Self {
            source,
            replacement,
        }
    }
}

/// Same-parse association or lexical-piece correspondence could not be proven.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LexicalSourceRefusal;

/// Bind only orthographic lexical pieces, indexed in the model's content list.
/// Marker and suffix bytes never become edit candidates. The shortening node
/// owns its entire subtree: its inner segment must not appear as a second edit.
pub(super) fn fields<'input>(
    parsed: &'input ParsedSource<'_>,
    word: &Word,
) -> Result<Vec<(usize, SourceSlice<'input, 'input>)>, LexicalSourceRefusal> {
    let refused = LexicalSourceRefusal;
    let span = word.location.span().ok_or(refused)?;
    let word_node =
        crate::cst_source::enclosing(parsed, span, |child| child.typed::<StandaloneWordNode>())
            .map_err(|_| refused)?
            .ok_or(refused)?;
    if word_node.raw_node().byte_range() != span.to_range() || word_node.text() != word.raw_text() {
        return Err(refused);
    }
    let mut cursor = word_node.raw_node().walk();
    let view =
        talkbank_parser::generated_views::standalone_word::SourceView::of(word_node, &mut cursor)
            .map_err(|_| refused)?;
    if view.walk().verdict() != Verdict::Clean {
        return Err(refused);
    }
    let body = crate::cst_source::present(view.body().word_body()).ok_or(refused)?;
    let mut model = word.content().iter().enumerate().filter(|(_, part)| {
        // A linkage `_` is spelling inside a name (`Mary_Jane`), and a
        // shortening is part of it (`parc(e)`): a replaced name removes them
        // with the text around them.
        matches!(
            part,
            WordContent::Text(_) | WordContent::Shortening(_) | WordContent::LinkageMarker(_)
        )
    });
    let mut result = Vec::new();
    let mut covered_until = body.raw_node().start_byte();
    for descendant in body.descendants() {
        let source = descendant.map_err(|_| refused)?;
        if source.raw_node().start_byte() < covered_until {
            continue;
        }
        // A shortening is one source field, its parentheses included, as it
        // is one model item and one edit; the item writes itself to compare.
        if let Some(shortening) = source.typed::<ShorteningNode>() {
            let Some((index, item @ WordContent::Shortening(_))) = model.next() else {
                return Err(refused);
            };
            if shortening.text() != item.to_chat_string() {
                return Err(refused);
            }
            covered_until = source.raw_node().end_byte();
            result.push((index, source));
        } else if let Some(segment) = source.typed::<WordSegmentNode>() {
            let Some((index, WordContent::Text(text))) = model.next() else {
                return Err(refused);
            };
            if segment.text() != text.as_ref() {
                return Err(refused);
            }
            covered_until = source.raw_node().end_byte();
            result.push((index, source));
        } else if source.typed::<UnderscoreNode>().is_some() {
            let Some((index, WordContent::LinkageMarker(_))) = model.next() else {
                return Err(refused);
            };
            covered_until = source.raw_node().end_byte();
            result.push((index, source));
        }
    }
    if model.next().is_some() {
        return Err(refused);
    }
    Ok(result)
}
