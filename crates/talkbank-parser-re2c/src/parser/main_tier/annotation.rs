//! Annotations: the bracketed codes after an item (`[/]`, `[: x]`, `[= y]`),
//! the gap before them, and the shared loops that read a run of them.

use super::*;

/// Parse an annotation, including structured replacement-word sequences.
pub(super) fn annotation<'tokens, 'a: 'tokens>(
    source: SourceText<'a>,
) -> impl Parser<'tokens, Tokens<'tokens, 'a>, ParsedAnnotation<'a>, Faulted> + Clone {
    replacement_annotation(source)
        .map(ParsedAnnotation::Replacement)
        .or(any().try_map(move |tok: Token<'a>, span| {
            token_to_parsed_annotation(&tok, source).ok_or(TokenFault::at(span))
        }))
}

/// Parse replacement words through the same unannotated word productions used
/// by main-tier words. A missing word or closing bracket is a parser rejection.
pub(super) fn replacement_annotation<'tokens, 'a: 'tokens>(
    source: SourceText<'a>,
) -> impl Parser<'tokens, Tokens<'tokens, 'a>, ReplacementParsed<'a>, Faulted> + Clone {
    let word = unannotated_word(source);
    select! { Token::ReplacementBegin(begin) => begin }
        .then_ignore(ws())
        .then(word.clone())
        .then(ws().ignore_then(word).repeated().collect::<Vec<_>>())
        // grammar.js replacement: padding before `]` (`[: foo ]`) is extra
        // whitespace, trimmed and never an error (ruling of 2026-11-18).
        .then_ignore(ws())
        .then(select! { Token::RightBracket(end) => end })
        .try_map(move |(((begin, first), rest), end), span| {
            ReplacementParsed::new(source, begin, first, rest, end)
                .map_err(|_| TokenFault::at(span))
        })
}

/// The grammar requires whitespace before each base annotation, as before
/// any separate bracket construct: its `$.whitespaces`, [`required_ws`].
pub(super) fn trailing_base_annotations<'tokens, 'a: 'tokens>(
    source: SourceText<'a>,
) -> impl Parser<'tokens, Tokens<'tokens, 'a>, Vec<BaseAnnotation<'a>>, Faulted> + Clone {
    required_ws()
        .ignore_then(annotation(source).try_map(|annotation, span| {
            BaseAnnotation::admit(annotation).ok_or(TokenFault::at(span))
        }))
        .repeated()
        .collect()
}

/// Parse a bare annotation token as content.
///
/// An annotation with nothing to its left is not grammatical: in
/// `grammar.js` an annotation is a separate item of `contents`, and the typed
/// pass attaches it to the host before it, so an annotation is always
/// ATTACHED. This production exists solely so the re2c side can carry the
/// invalid construct far enough to report E759 with a useful message; the
/// tree-sitter pass keeps the same bytes as an unreadable stretch with E316.
pub(super) fn bare_annotation<'tokens, 'a: 'tokens>(
    source: SourceText<'a>,
) -> impl Parser<'tokens, Tokens<'tokens, 'a>, ContentItem<'a>, Faulted> + Clone {
    annotation(source).map(ContentItem::OrphanAnnotation)
}
