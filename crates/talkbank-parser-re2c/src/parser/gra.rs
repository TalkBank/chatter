//! Admit lexical GRA fields directly into shared grammatical relations.
use crate::source_text::SourceText;
use talkbank_model::model::*;
use talkbank_model::{ErrorCode, ErrorSink, ParseError, ParseOutcome};

pub(super) fn relation(
    index_text: &str,
    head_text: &str,
    label: &str,
    source: SourceText<'_>,
    errors: &(impl ErrorSink + ?Sized),
) -> ParseOutcome<GrammaticalRelation> {
    let numbers = match GraNumberFields::admit(index_text, head_text) {
        Ok(numbers) => numbers,
        Err(rejection) => {
            let field = rejection.field_text(index_text, head_text);
            report_gra(
                errors,
                source,
                field,
                rejection.code(),
                &rejection.message(field),
            );
            return ParseOutcome::rejected();
        }
    };
    match GrammaticalRelationType::new(label) {
        Ok(label) => ParseOutcome::parsed(numbers.with_relation(label)),
        Err(error) => {
            report_gra(
                errors,
                source,
                label,
                ErrorCode::MalformedGrammarRelation,
                &error.to_string(),
            );
            ParseOutcome::rejected()
        }
    }
}

/// Report at the actual lexical field; a mismatched source is a producer fault.
fn report_gra(
    errors: &(impl ErrorSink + ?Sized),
    source: SourceText<'_>,
    field: &str,
    code: ErrorCode,
    message: &str,
) {
    match source.span_of(field) {
        Some(span) => errors.report(ParseError::at_span(code, span, message)),
        None => errors.report(ParseError::at_location(
            ErrorCode::InternalError,
            talkbank_model::DiagnosticLocation::Unlocated,
            format!("GRA field does not belong to its source: {message}"),
        )),
    }
}
