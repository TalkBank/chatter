//! Parsing for `@Languages` headers.
//!
//! CHAT reference anchors:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Languages_Header>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Language_Codes>
//!
//! A selected language token supplies its own source. Recovery can flag a list
//! without replacing a missing code with an invented language.

use crate::CstFailure;
use crate::generated_views::{
    AsRawNode, LanguageCodeNode, LanguagesHeaderNode, Placement, SourceBound, SourceMember,
};
use crate::node_types::{LANGUAGES_CONTENTS, LANGUAGES_HEADER};
use tree_sitter::Node;

use crate::error::{DiagnosticLocation, ErrorCode, ErrorContext, ErrorSink, ParseError};
use crate::parser::node_span::span_of;
use crate::parser::tree_parsing::parser_helpers::{check_not_missing, surface_view_displaced};
use crate::parser::typed_cst::required_view_member;
use talkbank_model::ParseOutcome;
use talkbank_model::model::{Header, LanguageCode};

/// Admit one typed language-code node to the model. Text cannot be supplied
/// independently of the node used for its diagnostic; recovery slots never
/// enter this transition.
pub(super) fn parse_language_code<'tree>(
    typed: SourceBound<'tree, '_, LanguageCodeNode<'tree>>,
    errors: &impl ErrorSink,
) -> ParseOutcome<LanguageCode> {
    admit_language_code(typed.raw_node(), typed.text(), typed.source(), errors)
}

fn admit_language_code(
    node: Node<'_>,
    text: &str,
    source: &str,
    errors: &impl ErrorSink,
) -> ParseOutcome<LanguageCode> {
    match LanguageCode::new(text) {
        Ok(code) => ParseOutcome::parsed(code),
        Err(error) => {
            let span = span_of(node);
            errors.report(ParseError::new(
                ErrorCode::EmptyLanguagesHeader,
                DiagnosticLocation::new(span),
                ErrorContext::new(source, span, "language_code"),
                format!("Invalid @Languages code: {error}"),
            ));
            ParseOutcome::rejected()
        }
    }
}

/// Parse Languages header from tree-sitter node
///
/// **Grammar Rule**:
/// ```javascript
/// languages_header: $ => seq(
///     token('@Languages:\t'),
///     $.languages_contents,
///     $.newline
/// )
///
/// languages_contents: $ => seq(
///     $.language_code,
///     repeat(seq(optional($.whitespaces), $.comma, $.whitespaces, $.language_code))
/// )
/// ```
///
/// The header, contents, and repeated code fields retain their canonical source.
/// Only present, readable code nodes enter the validated model constructor;
/// missing/error slots retain their existing CHAT recovery diagnostics. Producer
/// or source-binding faults propagate separately as internal failures.
pub fn parse_languages_header<'tree>(
    typed: SourceBound<'tree, '_, LanguagesHeaderNode<'tree>>,
    errors: &impl ErrorSink,
) -> Result<Header, CstFailure> {
    let findings = talkbank_model::ErrorCollector::new();
    let result = parse_languages_list(typed, &findings);
    let findings = findings.into_vec();
    let rejected = findings.iter().any(talkbank_model::ParseError::is_error);
    errors.report_all(findings);
    match result {
        Ok(_) if rejected => Ok(Header::UnparsedLanguages(
            talkbank_model::model::UnparsedLanguageHeader::new(
                span_of(typed.raw_node()),
                typed.text(),
                talkbank_model::model::LanguageHeaderFailure::List,
            ),
        )),
        result => result,
    }
}

fn parse_languages_list<'tree>(
    typed: SourceBound<'tree, '_, LanguagesHeaderNode<'tree>>,
    errors: &impl ErrorSink,
) -> Result<Header, CstFailure> {
    let header = crate::generated_views::languages_header::SourceView::of(typed)
        .map_err(crate::CstFailure::from)?;
    if typed.raw_node().has_error() {
        super::super::report_header_structural_errors(
            typed.raw_node(),
            LANGUAGES_HEADER,
            typed.source(),
            errors,
        );
    }
    surface_view_displaced(header.walk(), LANGUAGES_HEADER, errors);
    let selected = crate::parser::typed_cst::required_present_member::<
        crate::generated_views::LanguagesContentsNode,
    >(
        header.body().languages_contents(),
        LANGUAGES_HEADER,
        LANGUAGES_CONTENTS,
    )?;
    let contents = crate::generated_views::languages_contents::SourceView::of(selected)?;
    let body = contents.body();
    let mut codes = Vec::new();
    for code in std::iter::once(body.language_code())
        .chain(body.part1().iter().map(|pair| pair.language_code()))
    {
        match code {
            SourceMember::Missing(node) => {
                check_not_missing(node.raw_node(), node.source(), errors, LANGUAGES_CONTENTS);
            }
            SourceMember::Present(_) | SourceMember::Absent => {
                let code = required_view_member::<LanguageCodeNode>(
                    code,
                    LANGUAGES_CONTENTS,
                    "language_code",
                )?;
                codes.extend(parse_language_code(code, errors).into_option());
            }
        }
    }
    for &(child, placement) in contents.walk().children() {
        if let Placement::Listed(_) = placement {
            let span = span_of(child.raw_node());
            errors.report(ParseError::new(
                ErrorCode::EmptyLanguagesHeader,
                DiagnosticLocation::new(span),
                ErrorContext::new(child.source(), span, LANGUAGES_CONTENTS),
                "Unparsable content in @Languages code list",
            ));
        }
    }
    Ok(Header::Languages {
        codes: codes.into(),
    })
}

/// Retain a single rejected header whose prefix survived as a generated typed
/// node. Never infer header identity from ERROR text, and never absorb a
/// multi-line recovery region into a single header.
pub(crate) fn recover_languages_header(
    source: crate::generated_views::SourceSlice<'_, '_>,
) -> Result<Option<Header>, CstFailure> {
    let body = source.text().trim_end_matches(['\r', '\n']);
    if body.contains(['\r', '\n']) {
        return Ok(None);
    }
    for descendant in source.descendants() {
        let descendant = descendant?;
        if let Some(prefix) = descendant.typed::<crate::generated_views::LanguagesPrefixNode>()
            && prefix.raw_node().start_byte() == source.raw_node().start_byte()
        {
            return Ok(Some(Header::UnparsedLanguages(
                talkbank_model::model::UnparsedLanguageHeader::new(
                    span_of(source.raw_node()),
                    source.text(),
                    talkbank_model::model::LanguageHeaderFailure::Syntax,
                ),
            )));
        }
    }
    Ok(None)
}
