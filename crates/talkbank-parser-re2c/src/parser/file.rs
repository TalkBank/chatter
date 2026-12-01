//! File-level parser, assembles headers, utterances, and dependent tiers.
//!
//! This module is imperative (sequential line dispatch) rather than
//! combinator-based, because the file structure is prefix-dispatched:
//! dependent tier type is determined by reading the `%mor:`, `%gra:` etc.
//! prefix text, which doesn't map cleanly to chumsky's token-variant matching.
//!
//! Sub-parsers for individual tiers are chumsky combinators from
//! `dependent_tiers` and `main_tier`.
//!
//! **Error reporting:** When a chumsky sub-parser fails, this module
//! reports the failure to the `ErrorSink` and retains the corresponding
//! rejected-tier or header recovery state.

#![deny(clippy::wildcard_enum_match_arm)]

use crate::ast::*;
use crate::token::Token;
use talkbank_model::{ErrorSink, ParseError, TierFindings};

mod body_recovery;
mod dependent;
mod headers;
mod lexical_findings;
mod main_recovery;
mod refused_main;
pub(super) use dependent::parse_dependent_tiers;
pub(super) use lexical_findings::report_lexical_findings;
pub(crate) use lexical_findings::report_unrepresentable_bullet_times;

/// Which side of the file's `@End` the dispatcher is on, as observed.
#[derive(Clone, Copy)]
enum Boundary {
    /// No `@End` line has been read yet.
    BeforeEnd,
    /// An `@End` line has been read; anything after it is reported.
    AfterEnd,
}

/// Parse a complete CHAT file from a temporary token slice, reporting
/// parse failures to the given error sink.
pub(crate) fn parse_file_with_errors<'a>(
    lexed: &super::LexedSource<'a>,
    errors: &impl ErrorSink,
) -> ChatFile<'a> {
    let source = lexed.source();
    lexical_findings::report_lexical_findings(lexed, errors);
    let mut cursor = lexed.cursor();
    let mut lines = Vec::new();
    // This is only an observed document boundary, not a synthesized @Begin
    // requirement: header and utterance fragments use the same dispatcher.
    let mut boundary = Boundary::BeforeEnd;

    // A marker header line: the marker token, any trailing whitespace the
    // lexer split off (reported, so the line is recorded as recovered, as
    // Tree-sitter reports it), then its line ending.
    macro_rules! push_marker {
        ($header:expr) => {{
            let header_start = cursor.position();
            cursor.advance();
            if let Some(trailing) = cursor
                .peek()
                .filter(|next| matches!(next.token(), Token::ErrorHeaderTrailingSpace(_)))
            {
                let span = trailing.span();
                errors.report(ParseError::trailing_header_whitespace(
                    talkbank_model::Span::new(span.start, span.end),
                ));
                cursor.advance();
            }
            let _ = cursor.take_newline();
            let Ok(region) = lexed.admit_region(header_start..cursor.position(), errors) else {
                break;
            };
            lines.push(Line::Header(Box::new(region.locate_header($header))));
        }};
    }

    while let Some(current) = cursor.peek() {
        if matches!(boundary, Boundary::AfterEnd)
            && !matches!(*current.token(), Token::Newline(_) | Token::BOM(_))
        {
            let end = cursor.line_end_position();
            let Ok(region) = lexed.admit_region(current.index()..end, errors) else {
                break;
            };
            region.report_error(
                talkbank_model::ErrorCode::UnexpectedSyntax,
                "Content follows the explicit @End boundary",
                errors,
            );
        }
        #[allow(
            clippy::wildcard_enum_match_arm,
            reason = "file dispatch reports unhandled lexical tokens; content traversal remains exhaustive"
        )]
        match current.token() {
            // No-content headers: each lexer token is its header.
            Token::HeaderUtf8(_) => push_marker!(talkbank_model::model::Header::Utf8),
            Token::HeaderBegin(_) => push_marker!(talkbank_model::model::Header::Begin),
            Token::HeaderEnd(_) => {
                boundary = Boundary::AfterEnd;
                push_marker!(talkbank_model::model::Header::End);
            }
            Token::HeaderBlank(_) => push_marker!(talkbank_model::model::Header::Blank),
            Token::HeaderNewEpisode(_) => {
                push_marker!(talkbank_model::model::Header::NewEpisode);
            }

            Token::HeaderPrefix(prefix) => {
                let Ok(header) = headers::ContentHeaderPrefix::Named(prefix.clone())
                    .parse_line(&mut cursor, errors)
                else {
                    break;
                };
                lines.push(Line::Header(Box::new(header)));
            }
            Token::HeaderBirthOf(prefix) => {
                let Ok(header) = headers::ContentHeaderPrefix::BirthOf(prefix.clone())
                    .parse_line(&mut cursor, errors)
                else {
                    break;
                };
                lines.push(Line::Header(Box::new(header)));
            }
            Token::HeaderBirthplaceOf(prefix) => {
                let Ok(header) = headers::ContentHeaderPrefix::BirthplaceOf(prefix.clone())
                    .parse_line(&mut cursor, errors)
                else {
                    break;
                };
                lines.push(Line::Header(Box::new(header)));
            }
            Token::HeaderL1Of(prefix) => {
                let Ok(header) = headers::ContentHeaderPrefix::L1Of(prefix.clone())
                    .parse_line(&mut cursor, errors)
                else {
                    break;
                };
                lines.push(Line::Header(Box::new(header)));
            }

            // Main tier
            Token::Star(_) => {
                let start = current.index();
                cursor.skip_to_newline();
                let _ = cursor.take_newline();

                let Ok(region) = lexed.admit_region(start..cursor.position(), errors) else {
                    break;
                };
                // Everything this line's main tier reports while it is
                // recovered and checked is recorded once, as the Tree-sitter
                // backend records its main-tier lowering, so a recovered
                // line taints the main tier on both backends alike.
                let main_findings = TierFindings::new(errors);
                let tier_input = main_recovery::prepare_main_tier(&region, &main_findings);

                // The grammar proves the line's shape over the (possibly
                // filtered) token stream, keeping each stretch it cannot read
                // as an unreadable item, as Tree-sitter keeps its ERROR
                // stretches; the line machine places the line from its own
                // spans. A head the grammar accepted but the machine cannot
                // find is an internal fault, reported as such rather than
                // lowered without a location.
                match refused_main::read_main_tier(&region, &tier_input, boundary) {
                    Ok(refused_main::MainTierRead::Read(main_tier)) => {
                        let Some(locations) = region.main_tier_locations() else {
                            region.report_error(
                                talkbank_model::errors::codes::ErrorCode::InternalError,
                                "main tier parsed from a line that does not begin `*SPK:`",
                                errors,
                            );
                            skip_orphan_dependent_tiers(&mut cursor);
                            continue;
                        };
                        body_recovery::report_body_recovery(
                            &main_tier.tier_body.contents,
                            &region,
                            &main_findings,
                        );
                        let main_parse = main_findings.finish();
                        let dep_tiers = parse_dependent_tiers(&mut cursor, errors);
                        lines.push(Line::Utterance(Box::new(Utterance::from_parsed(
                            LocatedMainTier::new(*main_tier, locations, region.source_slice()),
                            main_parse,
                            dep_tiers,
                        ))));
                    }
                    // The last line of an input with no `@End` is E321; any
                    // other refused line is E316, over its content when its
                    // head reads.
                    // The refused line and the dependent tiers written under
                    // it (which have no main tier to attach to) are kept as
                    // one unreadable line, so no byte leaves the model.
                    Ok(refused_main::MainTierRead::Refused(refused)) => {
                        refused.report(errors);
                        skip_orphan_dependent_tiers(&mut cursor);
                        let end = cursor.peek().map_or(source.len(), |next| next.span().start);
                        match talkbank_model::model::UnreadableLine::of_lines(
                            source,
                            region.extent().start()..end,
                        ) {
                            Some(line) => lines.push(Line::Unreadable(line)),
                            None => region.report_error(
                                talkbank_model::ErrorCode::InternalError,
                                "a refused main tier is not a run of whole source lines",
                                errors,
                            ),
                        }
                    }
                    Err(fault) => {
                        region.report_error(
                            talkbank_model::ErrorCode::InternalError,
                            &fault.to_string(),
                            errors,
                        );
                        skip_orphan_dependent_tiers(&mut cursor);
                    }
                }
            }

            // A line break not consumed by a header or utterance is a blank
            // line, unless malformed-line recovery left its terminator here.
            Token::Newline(ending) => {
                // A refused blank line stays in the model as an unreadable
                // line with no bytes, as Tree-sitter keeps it.
                if let Some(blank) = current.refuse_blank_line(ending, errors) {
                    keep_refused_bytes(&mut lines, source, blank);
                }
                cursor.advance();
            }

            // A continuation no header or utterance consumed: when it opens
            // at a line start, the line ending it begins with ends a blank
            // line (E747), and the tab-led line after it is refused by
            // whatever arm meets it next.
            Token::Continuation(continuation) => {
                let ending = super::located::continuation_ending(continuation);
                if let Some(blank) = current.refuse_blank_line(ending, errors) {
                    keep_refused_bytes(&mut lines, source, blank);
                }
                cursor.advance();
            }

            // Skip remaining structural tokens
            Token::Whitespace(_) | Token::BOM(_) => {
                cursor.advance();
            }

            // Orphan tier prefix (no preceding main tier), report E319
            Token::TierPrefix(_) | Token::IncompleteTierPrefix(_) => {
                let line_start = current.index();
                let byte_start = current.span().start;
                cursor.skip_to_newline();
                let _ = cursor.take_newline();
                let Ok(region) = lexed.admit_region(line_start..cursor.position(), errors) else {
                    break;
                };
                region.report_error(
                    talkbank_model::errors::codes::ErrorCode::UnparsableLine,
                    "orphan dependent tier (no preceding main tier)",
                    errors,
                );
                // Further orphans under it are the same refused run.
                skip_orphan_dependent_tiers(&mut cursor);
                let end = cursor.peek().map_or(source.len(), |next| next.span().start);
                keep_refused_bytes(&mut lines, source, byte_start..end);
            }

            // The lexer already classified a whole unsupported line. Preserve
            // that fact instead of degrading it to a generic syntax failure.
            Token::ErrorLine(_) => {
                let mut span = current.span();
                cursor.advance();
                if let Some(newline) = cursor.take_newline() {
                    span.end = newline.end;
                }
                errors.report(ParseError::new(
                    talkbank_model::ErrorCode::UnexpectedLineType,
                    talkbank_model::DiagnosticLocation::from_offsets(span.start, span.end),
                    talkbank_model::ErrorContext::new(
                        source,
                        talkbank_model::Span::new(span.start, span.end),
                        "unsupported_line",
                    ),
                    "Unsupported line skipped",
                ));
                keep_refused_bytes(&mut lines, source, span.start..span.end);
            }

            // An unknown token refuses the rest of its line, which no
            // header, tier or main-tier arm can begin: skipping only the
            // token let a later token on the same line (`*` in `%*pho:`)
            // open a main tier in the middle of a line.
            _ => {
                let tok = current.token();
                let span = current.span();
                errors.report(ParseError::new(
                    talkbank_model::errors::codes::ErrorCode::UnexpectedSyntax,
                    talkbank_model::DiagnosticLocation::from_offsets(span.start, span.end),
                    None,
                    format!("unhandled token in parse_chat_file: {:?}", tok.text()),
                ));
                cursor.skip_to_newline();
                let end = match cursor.take_newline() {
                    Some(newline) => newline.end,
                    None => source.len(),
                };
                keep_refused_bytes(&mut lines, source, span.start..end);
            }
        }
    }

    ChatFile::from_parsed(lines, source)
}

/// Keep bytes a file-level arm refused and reported as an unreadable line
/// when they are whole source lines (an orphan dependent tier, an
/// unsupported line, a blank line), so a lenient parse writes them back.
/// Bytes inside a line (a stray token, a header's trailing bytes) are not a
/// line of their own; their error is left on the line that holds them by the
/// parse's `ParseFindings`, which every reported error reaches, so no arm
/// here needs a record of its own.
fn keep_refused_bytes(lines: &mut Vec<Line<'_>>, source: &str, range: std::ops::Range<usize>) {
    if let Some(line) = talkbank_model::model::UnreadableLine::of_lines(source, range) {
        lines.push(Line::Unreadable(line));
    }
}

/// Dependent tiers after a main tier that did not lower are orphaned without
/// it; consume them without misreporting each as an independent orphan.
fn skip_orphan_dependent_tiers(cursor: &mut super::TokenCursor<'_, '_>) {
    while cursor.peek().is_some_and(|next| {
        matches!(
            next.token(),
            Token::TierPrefix(_) | Token::IncompleteTierPrefix(_)
        )
    }) {
        cursor.skip_to_newline();
        let _ = cursor.take_newline();
    }
}
