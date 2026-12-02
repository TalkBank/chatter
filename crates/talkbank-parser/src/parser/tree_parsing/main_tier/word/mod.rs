#![deny(clippy::wildcard_enum_match_arm)]

//! Word parsing from tree-sitter CST, direct CST traversal.
//!
//! The grammar parses word internals structurally:
//!   standalone_word = [word_prefix] word_body [form_marker] [word_lang_suffix] [pos_tag]
//!   word_body = repeat1(word_segment | shortening | stress_marker | lengthening | '+')
//!
//! This module walks the CST children to build the typed `Word` model
//! without any Chumsky dependency.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#Words>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Word_Tier>

use crate::error::{DiagnosticLocation, ErrorCode, ErrorContext, ErrorSink, ParseError};
use crate::generated_views::{AsRawNode, SourceBound, StandaloneWordNode};
use crate::parser::tree_parsing::parser_helpers::collect_recovery_nodes;
use crate::parser::typed_cst::ReportedCstFailure;
use talkbank_model::content::word::{
    ConflictingWordSuffixes, PrefixCategory, WordPosTag, WordSuffix, WrittenBodyWithoutText,
    WrittenWordBodyBuilder,
};
use talkbank_model::model::{EmptyText, NonEmptyStr};

mod language;
mod outcome;
mod pieces;
mod tokens;
mod view;
use crate::parser::node_span::span_of;
pub(in crate::parser) use outcome::{LoweredWord, UntimedWord};

/// Convert a tree-sitter `standalone_word` node into the typed `Word` model.
///
/// Grammar: `seq(optional(choice(word_prefix, zero)), word_body,
/// optional(choice(form_marker, repeated_form_marker)),
/// optional(word_lang_suffix), optional(pos_tag))`. `extract_standalone_word`
/// places the five in typed slots; the body's pieces go through the deterministic view. Until 2026-09-09 this walked the children by
/// `node.kind()` string, with a silent arm for anything else.
///
/// Content, replacement, %wor and fragment callers retain the producer-bound
/// word and its admitted source text. Missing placeholders still reject;
/// source ownership and a typed kind are not syntax validity. Body and piece
/// projections, prefix/suffix and inline CA conversions retain ownership too.
pub(in crate::parser) fn convert_word_node<'tree>(
    typed: SourceBound<'tree, '_, StandaloneWordNode<'tree>>,
    errors: &impl ErrorSink,
) -> Result<LoweredWord, ReportedCstFailure> {
    let source = typed.source();
    let node = typed.node().raw_node();
    if node.is_missing() {
        errors.report(ParseError::new(
            ErrorCode::MalformedWordContent,
            DiagnosticLocation::new(span_of(node)),
            ErrorContext::new(source, span_of(node), ""),
            format!(
                "Internal error: attempted to convert MISSING tree-sitter node at byte {}",
                node.start_byte()
            ),
        ));
        return Ok(LoweredWord::rejected());
    }

    view::lower_word(typed, errors)
}

fn finish_word<'tree>(
    typed: SourceBound<'tree, '_, StandaloneWordNode<'tree>>,
    content_items: WrittenWordBodyBuilder,
    category: Option<PrefixCategory>,
    suffix: Result<Option<WordSuffix>, ConflictingWordSuffixes>,
    part_of_speech: Option<WordPosTag>,
    errors: &impl ErrorSink,
) -> LoweredWord {
    let node = typed.raw_node();
    let source = typed.source();
    let span = span_of(node);
    let raw_text = typed.text();

    let suffix = match suffix {
        Ok(suffix) => suffix,
        Err(conflict) => {
            errors.report(ParseError::new(
                ErrorCode::InvalidFormType,
                DiagnosticLocation::new(span),
                ErrorContext::new(source, span, ""),
                conflict.to_string(),
            ));
            return LoweredWord::rejected();
        }
    };

    // Parser recovery can produce a word node with empty text (from
    // `[: unclosed`, for instance). Source admission proves a readable slice,
    // not that it contains any text. The word's source text is proven
    // non-empty here, where the diagnostic can name the node; the
    // constructor takes the proof.
    let raw_text = match NonEmptyStr::new(raw_text) {
        Ok(raw_text) => raw_text,
        Err(EmptyText) => {
            errors.report(
                ParseError::new(
                    ErrorCode::UnparsableContent,
                    DiagnosticLocation::new(span),
                    ErrorContext::new(source, span, ""),
                    "Unparsable content: word node produced empty text after parser recovery",
                )
                .with_suggestion(
                    "Check for unclosed brackets or missing word content near this position",
                ),
            );
            return LoweredWord::rejected();
        }
    };

    let body = match content_items.finish_with_text() {
        Ok(body) => body,
        Err(WrittenBodyWithoutText::Missing) => {
            // A recovered prefix or suffix owns no spoken material.
            // Keep its recovery outside Word and report the original nodes.
            collect_recovery_nodes(typed.source_slice().language_node(), source, |diagnostic| {
                errors.report(diagnostic)
            });
            return LoweredWord::incomplete(span, category);
        }
        Err(WrittenBodyWithoutText::MarkersOnly) => {
            errors.report(
                ParseError::new(
                    ErrorCode::StressNotBeforeSpokenMaterial,
                    DiagnosticLocation::new(span),
                    ErrorContext::new(source, span, ""),
                    format!(
                        "Word '{}' contains no spoken material after markers are stripped",
                        raw_text.as_str()
                    ),
                )
                .with_suggestion(
                    "Stress and lengthening markers must attach to actual spoken material",
                ),
            );
            return LoweredWord::rejected();
        }
    };

    LoweredWord::complete(span, body, category, suffix, part_of_speech)
}
