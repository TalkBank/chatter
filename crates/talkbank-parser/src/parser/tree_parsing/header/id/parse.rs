//! Lower the deterministic, source-owned fields of an `@ID` header.

use crate::error::{DiagnosticLocation, ErrorCode, ErrorContext, ErrorSink, ParseError};
use crate::generated_views::{
    AsRawNode, IdContentsNode, IdHeaderNode, IdLanguagesNode, SourceBound, SourceMember,
};
use crate::node_types::{ID_CONTENTS, ID_HEADER, ID_LANGUAGES};
use crate::parser::node_span::span_of;
use crate::parser::tree_parsing::parser_helpers::surface_view_displaced;
use crate::parser::typed_cst::required_view_member;
use talkbank_model::ParseOutcome;
use talkbank_model::model::{Header, IdLanguages, LanguageCodes};

fn written<'source>(member: SourceMember<'_, 'source>) -> Option<&'source str> {
    match member {
        SourceMember::Present(value) => Some(value.text()),
        SourceMember::Missing(_) | SourceMember::Absent => None,
    }
}

pub fn parse_id_header<'tree>(
    typed: SourceBound<'tree, '_, IdHeaderNode<'tree>>,
    errors: &impl ErrorSink,
) -> Result<Header, crate::CstFailure> {
    let header = crate::generated_views::id_header::SourceView::of(typed)
        .map_err(crate::CstFailure::from)?;
    surface_view_displaced(header.walk(), ID_HEADER, errors);
    let contents = required_view_member::<IdContentsNode>(
        header.body().id_contents(),
        ID_HEADER,
        "id_contents",
    )?;
    let view = crate::generated_views::id_contents::SourceView::of(contents)
        .map_err(crate::CstFailure::from)?;
    surface_view_displaced(view.walk(), ID_CONTENTS, errors);
    let body = view.body();
    let node = typed.raw_node();
    let language = match body.part0() {
        SourceMember::Absent => {
            ParseOutcome::parsed(IdLanguages::from(LanguageCodes::new(Vec::new())))
        }
        SourceMember::Present(field) => {
            let field = field
                .typed::<IdLanguagesNode>()
                .ok_or(crate::CstFailure::DeterministicRuleMismatch { rule: ID_CONTENTS })?;
            super::super::metadata::parse_id_languages(field, errors)?
        }
        SourceMember::Missing(_) => {
            errors.report(ParseError::new(
                ErrorCode::EmptyIDLanguage,
                DiagnosticLocation::new(span_of(node)),
                ErrorContext::new(typed.source(), span_of(node), ID_LANGUAGES),
                "Malformed id_languages field in @ID header",
            ));
            ParseOutcome::Rejected
        }
    };
    let speaker = written(body.id_speaker()).map_or(ParseOutcome::Rejected, ParseOutcome::parsed);
    let role = written(body.id_role()).map_or(ParseOutcome::Rejected, ParseOutcome::parsed);
    let corpus = body.part3().and_then(|field| written(field.id_corpus()));
    let age = body.part10().and_then(|field| written(field.id_age()));
    let sex = body.part13().and_then(|field| written(field.id_sex()));
    let group = body.part16().and_then(|field| written(field.id_group()));
    let ses = body.part19().and_then(|field| written(field.id_ses()));
    let education = body
        .part26()
        .and_then(|field| written(field.id_education()));
    let custom_field = body
        .part29()
        .and_then(|field| written(field.id_custom_field()));

    let (ParseOutcome::Parsed(language), ParseOutcome::Parsed(speaker), ParseOutcome::Parsed(role)) =
        (language, speaker, role)
    else {
        return Ok(Header::UnparsedID(
            talkbank_model::model::UnparsedIDHeader::new(span_of(node), typed.text()),
        ));
    };

    // No Rust-side trimming needed, the grammar's optional($.whitespaces)
    // wrappers and trimming field regexes ensure field content arrives without
    // leading/trailing whitespace. A blank required field is classified by
    // the shared builder.
    let id_header =
        talkbank_model::model::IDHeader::from_read(talkbank_model::model::IdFieldsRead {
            language,
            corpus,
            speaker,
            age,
            sex,
            group,
            ses,
            role,
            education,
            custom: custom_field,
        });
    Ok(Header::ID(id_header))
}
