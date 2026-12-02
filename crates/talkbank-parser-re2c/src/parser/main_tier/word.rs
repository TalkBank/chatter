//! Words: a rich word with its form markers and annotations, and the
//! fragment and standalone entry points.

use super::*;
use crate::token::WordLanguagePayload;
use talkbank_model::WordLanguageMarker;

/// A parsed word retains its ordered trailing markers before the caller
/// chooses whether its result can contain retrace wrappers.
struct WordMarkerRun<'a> {
    word: WordWithAnnotations<'a>,
    markers: Vec<BaseAnnotation<'a>>,
}

fn word_marker_run<'tokens, 'a: 'tokens>(
    source: SourceText<'a>,
) -> impl Parser<'tokens, Tokens<'tokens, 'a>, WordMarkerRun<'a>, Faulted> + Clone {
    unannotated_word(source)
        .then(
            required_ws()
                .ignore_then(replacement_annotation(source))
                .or_not(),
        )
        .then(trailing_base_annotations(source))
        .map(|((mut word, replacement), markers)| {
            word.replacement = replacement;
            WordMarkerRun { word, markers }
        })
}

/// Main-tier content allows the word to be wrapped by its authored retraces.
pub fn rich_word<'tokens, 'a: 'tokens>(
    source: SourceText<'a>,
) -> impl Parser<'tokens, Tokens<'tokens, 'a>, ContentItem<'a>, Faulted> + Clone {
    word_marker_run(source).map(|run| Chain::Word(run.word).fold(run.markers).into_content_item())
}

/// Lower standalone word syntax directly to a shared word for WOR.
/// Unconsumed annotations reject the containing tier instead of disappearing.
pub(crate) fn standalone_word<'tokens, 'a: 'tokens>(
    source: SourceText<'a>,
) -> impl Parser<'tokens, Tokens<'tokens, 'a>, talkbank_model::Word, Faulted> + Clone {
    unannotated_word(source).try_map(|word, span| {
        crate::convert::word_from_parsed_or_fault(&word).map_err(|_| TokenFault::at(span))
    })
}

/// Parse lexical word syntax only; suffix admission belongs to `rich_word`.
pub(super) fn unannotated_word<'tokens, 'a: 'tokens>(
    source: SourceText<'a>,
) -> impl Parser<'tokens, Tokens<'tokens, 'a>, WordWithAnnotations<'a>, Faulted> + Clone {
    select! {
        Token::Word { raw_text, prefix, body, form_marker, lang_suffix, pos_tag } =>
            (raw_text, prefix, body, form_marker, lang_suffix, pos_tag),
    }
    .try_map(
        move |(raw_text, prefix, body_str, form_marker, lang_suffix_opt, pos_tag), span| {
            let word_source = source.bind_slice(raw_text).ok_or(TokenFault::at(span))?;
            let form_marker = form_marker
                .map(|payload| {
                    talkbank_model::model::FormType::from_payload(
                        talkbank_model::model::FormMarkerPayload::after_at(payload),
                    )
                })
                .transpose()
                .map_err(|_| TokenFault::at(span))?;
            let category = prefix.map(crate::lexical::word_category);
            let body = parse_word_body(body_str).map_err(|_| TokenFault::at(span))?;
            let lang = lang_suffix_opt
                .map(|payload| match payload {
                    WordLanguagePayload::Shortcut => Ok(WordLanguageMarker::Shortcut),
                    WordLanguagePayload::Codes(codes) => {
                        WordLanguageMarker::from_explicit_payload(codes)
                    }
                })
                .transpose()
                .map_err(|_| TokenFault::at(span))?;
            let suffix = talkbank_model::WordSuffix::from_markers(form_marker, lang)
                .map_err(|_| TokenFault::at(span))?;
            let pos_tag = pos_tag
                .map(talkbank_model::WordPosTag::new)
                .transpose()
                .map_err(|_| TokenFault::at(span))?;
            let word = WordWithAnnotations {
                category,
                body,
                suffix,
                pos_tag,
                replacement: None,
                annotations: Vec::new(),
                source: word_source,
            };
            Ok(word)
        },
    )
}
