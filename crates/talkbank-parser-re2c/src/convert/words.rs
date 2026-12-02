//! Convert parsed word bodies and word metadata into model words.

use crate::ast;
use crate::ast::WordBodyItem;
use crate::source_text::SourceText;
use talkbank_model::content::word::WrittenWordBodyBuilder;
use talkbank_model::model::*;
use talkbank_model::{ErrorCode, ErrorSink, ParseError};

/// Append an admitted leaf and retain its geometry in the producing source.
///
/// # Errors
/// The builder's refusal, as a message: text that an unindexed overlap
/// point before it would read as its index, or a lengthening after a
/// lengthening. The scanner reads an index digit into its point and takes a
/// whole run of colons as one lengthening, so it never yields either; a
/// refusal is this backend's defect, which the caller reports.
fn append_body_item(
    body: &mut WrittenWordBodyBuilder,
    item: &WordBodyItem<'_>,
    source: SourceText<'_>,
) -> Result<(), String> {
    match item {
        WordBodyItem::Text(text) => body
            .push_text(text.clone())
            .map_err(|refusal| format!("parser fault: a scanned word segment {refusal}"))?,
        WordBodyItem::Shortening(shortening) => {
            let item = |item: &ast::ShorteningBodyItem<'_>| match item {
                ast::ShorteningBodyItem::Text(text) => ShorteningItem::text(text.clone()),
                ast::ShorteningBodyItem::Linkage(s) => {
                    ShorteningItem::Linkage(WordLinkageMarker::new(super::locate(source, s)))
                }
            };
            body.push_shortening(WordShortening::from_written(
                ShorteningMarker::new(super::locate(source, shortening.open)),
                item(shortening.body.first()),
                shortening.body.iter().skip(1).map(item),
                ShorteningMarker::new(super::locate(source, shortening.close)),
            ));
        }
        WordBodyItem::Lengthening(run) => body
            .push_lengthening(WordLengthening::with_count(
                super::locate(source, run.text()),
                run.count(),
            ))
            .map_err(|refusal| format!("parser fault: a scanned lengthening run {refusal}"))?,
        WordBodyItem::CompoundMarker(s) => {
            body.push_compound(WordCompoundMarker::new(super::locate(source, s)));
        }
        WordBodyItem::Stress(kind, s) => {
            body.push_stress(WordStressMarker::new(super::locate(source, s), *kind));
        }
        WordBodyItem::SyllablePause(s) => {
            body.push_syllable_pause(WordSyllablePause::new(super::locate(source, s)));
        }
        WordBodyItem::CliticBoundary(s) => {
            body.push_clitic(WordCliticBoundary::new(super::locate(source, s)));
        }
        WordBodyItem::LinkageMarker(s) => {
            body.push_linkage(WordLinkageMarker::new(super::locate(source, s)));
        }
        WordBodyItem::OverlapPoint(point) => body.push_overlap(OverlapPoint::new(
            super::locate(source, point.text()),
            point.kind(),
            point.index(),
        )),
        WordBodyItem::CaElement(kind, s) => {
            body.push_ca_element(CAElement::new(super::locate(source, s), *kind));
        }
        WordBodyItem::UnderlineBegin(s) => {
            body.push_underline_begin(UnderlineMarker::new(super::locate(source, s)));
        }
        WordBodyItem::UnderlineEnd(s) => {
            body.push_underline_end(UnderlineMarker::new(super::locate(source, s)));
        }
        WordBodyItem::CaDelimiter(kind, s) => {
            body.push_ca_delimiter(CADelimiter::new(super::locate(source, s), *kind));
        }
    }
    Ok(())
}

/// Convert a parsed word using the source admitted with its spelling.
///
/// Conversion accepts no replacement source:
///
/// ```text
/// use talkbank_parser_re2c::{ast::WordWithAnnotations, convert::word_from_parsed};
/// use talkbank_parser_re2c::source_text::SourceText;
/// fn replace_source(word: &WordWithAnnotations<'_>, foreign: &str) {
///     word_from_parsed(word, SourceText::new(foreign), &talkbank_model::NullErrorSink);
/// }
/// ```
#[must_use]
///
/// A piece the shared builder refuses is this backend's defect, reported to
/// `errors` as an internal error and left out of the word, as Tree-sitter
/// reports and leaves out a piece the model refuses.
pub fn word_from_parsed(
    w: &ast::WordWithAnnotations<'_>,
    errors: &(impl ErrorSink + ?Sized),
) -> Word {
    let source = w.source().source();
    let mut body = WrittenWordBodyBuilder::default();
    for item in &w.body {
        if let Err(message) = append_body_item(&mut body, item, source) {
            errors.report(ParseError::at_span(
                ErrorCode::InternalError,
                w.source().span(),
                message,
            ));
        }
    }
    let mut word = Word::from_written_body(
        talkbank_model::Location::Located(w.source().span()),
        body.finish(),
        w.category,
        w.suffix.clone(),
    );

    // POS tag, tag-extracted content
    if let Some(tag) = &w.pos_tag {
        word = word.with_part_of_speech(tag.clone());
    }

    word
}

/// [`word_from_parsed`] where no diagnostic sink is in reach (a parser
/// combinator lowering a word on the spot): a backend defect the shared
/// builder refuses is returned instead, and the caller faults the token.
///
/// # Errors
/// [`WordLoweringDefect`] when the builder refused a scanned piece.
pub(crate) fn word_from_parsed_or_fault(
    w: &ast::WordWithAnnotations<'_>,
) -> Result<Word, WordLoweringDefect> {
    let defects = talkbank_model::ErrorCollector::new();
    let word = word_from_parsed(w, &defects);
    match defects.has_errors() {
        false => Ok(word),
        true => Err(WordLoweringDefect),
    }
}

/// The shared builder refused a piece the scanner produced: this backend's
/// defect, which faults the token it was lowering.
#[derive(Debug)]
pub(crate) struct WordLoweringDefect;
