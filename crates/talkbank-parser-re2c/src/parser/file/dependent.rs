//! Dependent-tier prefix admission and tier-specific recovery.

use crate::ast::*;
use crate::parser::mor_body::MorBody;
use crate::parser::{TokenCursor, dependent_tiers};
use crate::token::{DependentBodyKind, DependentPrefixToken, Token};
use chumsky::Parser as _;
use talkbank_model::dependent_tier::{StructuredTierLabel, UnparsedStructuredTier};
use talkbank_model::{ErrorSink, ParseError};

/// Keep the line of a structured tier, as rejected source of the tier `L`,
/// stored under the variant `rejected` builds.
///
/// `L` is inferred from the rejected variant, so the variant and the label
/// the shared model checks the line against are one statement. When the
/// model refuses the line (it is not one line carrying `L`'s label), it has
/// reported this backend's defect as a tool failure, and the line becomes
/// [`DependentTierParsed::Refused`] with that finding: model conversion
/// drops it on its utterance, in `L`'s domain, so the loss is recorded
/// where it happened.
fn retain_rejected<'a, L: StructuredTierLabel>(
    line: crate::source_text::SourceSlice<'_>,
    rejected: fn(UnparsedStructuredTier<L>) -> DependentTierParsed<'a>,
    errors: &impl ErrorSink,
) -> DependentTierParsed<'a> {
    match UnparsedStructuredTier::retain(line.span(), line.text(), errors) {
        Ok(raw) => rejected(raw),
        Err(reported) => DependentTierParsed::Refused {
            kind: L::KIND,
            reported,
        },
    }
}

/// Report that the body of the structured tier `L` could not be read, in
/// the shared model's wording, and keep the line as [`retain_rejected`]
/// does. The tier named in the message is the tier of the variant the
/// result is stored in.
fn reject_unreadable_body<'a, L: StructuredTierLabel>(
    line: crate::source_text::SourceSlice<'_>,
    rejected: fn(UnparsedStructuredTier<L>) -> DependentTierParsed<'a>,
    report: impl FnOnce(&str),
    errors: &impl ErrorSink,
) -> DependentTierParsed<'a> {
    report(&L::KIND.unreadable_body_message());
    retain_rejected(line, rejected, errors)
}

/// Only the complete state can select a body grammar. An incomplete prefix
/// carries nothing: its line is named by the label it is written with.
enum DependentPrefix<'a> {
    Complete(DependentPrefixToken<'a>),
    Incomplete,
}

/// Parse dependent tiers following a main tier.
///
/// When a tier-specific chumsky parser fails, the error is reported
/// and raw content is retained for inspection. Rejected morphology has its
/// own recovery state, distinct from a valid generic text tier.
pub(in crate::parser) fn parse_dependent_tiers<'a>(
    cursor: &mut TokenCursor<'_, 'a>,
    errors: &impl ErrorSink,
) -> Vec<DependentTierEntryParsed<'a>> {
    let lexed = cursor.owner();
    let mut dep_tiers = Vec::new();

    while let Some(current) = cursor.peek() {
        let line_start = current.index();
        let prefix = current.token();
        let prefix_span = current.span();
        // Classify the token before consuming anything from the next line.
        #[allow(
            clippy::wildcard_enum_match_arm,
            reason = "a non-dependent prefix belongs to the next line and must remain unconsumed"
        )]
        let prefix = match prefix {
            Token::TierPrefix(prefix) => DependentPrefix::Complete(prefix.clone()),
            Token::IncompleteTierPrefix(_) => DependentPrefix::Incomplete,
            _ => break,
        };
        cursor.advance();

        let content_start = cursor.position();
        cursor.skip_to_newline();
        let content_end = cursor.position();
        let Ok(line_content) = lexed.admit_region(line_start..content_end, errors) else {
            break;
        };
        let _ = cursor.take_newline();
        // The tier's extent: its prefix through its line ending, as the
        // tree-sitter grammar and this backend's headers measure a line.
        let Ok(line) = lexed.admit_region(line_start..cursor.position(), errors) else {
            break;
        };
        let extent = line.extent();

        let prefix = match prefix {
            DependentPrefix::Complete(prefix) => prefix,
            DependentPrefix::Incomplete => {
                line_content.report_error(
                    talkbank_model::ErrorCode::MalformedTierHeader,
                    "Dependent tier label must be followed by a colon and a tab",
                    errors,
                );
                // The label the line itself carries, through what ends a
                // label (a colon, space or tab), as the shared model reads a
                // retained line. The lexer's alphanumeric prefix is shorter
                // for `%modsyl,:`, and naming the line by it chose a Phon
                // lowering whose label the line does not carry.
                let source = line_content.source_slice().text();
                let written = source
                    .find([':', ' ', '\t', '\r', '\n'])
                    .map_or(source, |end| &source[..end]);
                let Ok(label) = TextTierLabel::from_prefix_text(written) else {
                    line_content.report_error(
                        talkbank_model::ErrorCode::InternalError,
                        "native incomplete dependent prefix has no label",
                        errors,
                    );
                    continue;
                };
                dep_tiers.push(DependentTierEntryParsed::from_lexed(
                    DependentTierParsed::RejectedText { label },
                    None,
                    line.source_slice(),
                ));
                continue;
            }
        };
        let prefix_text = prefix.text();
        let content_range = match line.dependent_content_span() {
            Ok(body) => body,
            Err(fault) => {
                errors.report(ParseError::new(
                    talkbank_model::ErrorCode::InternalError,
                    talkbank_model::DiagnosticLocation::from_offsets(
                        prefix_span.start,
                        prefix_span.end,
                    ),
                    None,
                    fault.to_string(),
                ));
                None
            }
        };
        let mut push = |tier| {
            dep_tiers.push(DependentTierEntryParsed::from_lexed(
                tier,
                content_range,
                line.source_slice(),
            ));
        };

        let Ok(selected) = lexed.admit_tokens(content_start..content_end, errors) else {
            break;
        };
        let tier_tokens = selected.tokens();

        // Only complete text-backed tiers reach payload admission. Incomplete
        // prefixes above retain rejected source without interpreting its body.
        let admit_text_label = || {
            TextTierLabel::from_prefix_text(prefix_text).map_err(|error| {
                line_content.report_error(
                    talkbank_model::ErrorCode::InternalError,
                    &format!("native dependent prefix has no label: {error}"),
                    errors,
                );
            })
        };
        // "This structured tier's body could not be read": the wording is
        // the model's, shared with the other backend, and it is located on
        // the tier's content.
        let report_unreadable_body = |message: &str| {
            let _ = line_content.report_unreadable_body(message, errors);
        };
        // A rejected line is pushed as rejected source, or refused with the
        // finding of the tool failure when the model will not keep it.
        let line_source = line.source_slice();

        // A structured tier's first item stands on the tier's own line: the
        // Tree-sitter grammar has no continuation before it, and CLAN CHECK
        // reports a tier with nothing after its colon on that line (its
        // error 31). Free text may begin on a continuation line.
        let structured = match prefix.kind() {
            DependentBodyKind::Mor
            | DependentBodyKind::Pho
            | DependentBodyKind::Mod
            | DependentBodyKind::Gra
            | DependentBodyKind::Sin
            | DependentBodyKind::Wor => true,
            DependentBodyKind::Text => false,
        };
        if structured && matches!(tier_tokens.first(), Some(Token::Continuation(_))) {
            report_unreadable_body("its first item is on a continuation line, not after the tab");
        }

        // The lexer selected the body grammar at exact-prefix admission.
        // A longer label cannot accidentally enter a shorter label's parser.
        match prefix.kind() {
            DependentBodyKind::Mor => {
                // The shared reader reports each item's fault (an unreadable
                // item as the model's one E702, the code the other backend
                // gives it); the body's E316 is reported here, for a fault
                // of its structure, in the wording every structured tier uses.
                match crate::parser::mor_body::read_mor_body(
                    &selected,
                    talkbank_model::Location::Located(extent),
                    errors,
                ) {
                    MorBody::Parsed(tier) => push(DependentTierParsed::Mor(tier)),
                    MorBody::Rejected => {
                        push(retain_rejected(
                            line_source,
                            DependentTierParsed::RejectedMor,
                            errors,
                        ));
                    }
                    // A body that ends without its terminator is the
                    // model's one E305, the code Tree-sitter gives it.
                    MorBody::Unterminated(body) => {
                        errors.report(talkbank_model::unterminated_mor_body(body));
                        push(retain_rejected(
                            line_source,
                            DependentTierParsed::RejectedMor,
                            errors,
                        ));
                    }
                    MorBody::UnreadableBody => {
                        push(reject_unreadable_body(
                            line_source,
                            DependentTierParsed::RejectedMor,
                            report_unreadable_body,
                            errors,
                        ));
                    }
                }
            }
            DependentBodyKind::Pho => {
                match dependent_tiers::pho_tier_parser(extent, lexed.source_text())
                    .parse(tier_tokens)
                    .into_result()
                {
                    Ok(tier) => push(DependentTierParsed::Pho(tier)),
                    Err(_) => {
                        push(reject_unreadable_body(
                            line_source,
                            DependentTierParsed::RejectedPho,
                            report_unreadable_body,
                            errors,
                        ));
                    }
                }
            }
            DependentBodyKind::Mod => {
                match dependent_tiers::pho_tier_parser(extent, lexed.source_text())
                    .parse(tier_tokens)
                    .into_result()
                {
                    Ok(tier) => push(DependentTierParsed::Mod(tier)),
                    Err(_) => {
                        push(reject_unreadable_body(
                            line_source,
                            DependentTierParsed::RejectedMod,
                            report_unreadable_body,
                            errors,
                        ));
                    }
                }
            }
            DependentBodyKind::Gra => {
                match dependent_tiers::gra_tier_parser(lexed.source_text(), extent, errors)
                    .parse(tier_tokens)
                    .into_result()
                {
                    Ok(talkbank_model::ParseOutcome::Parsed(tier)) => {
                        push(DependentTierParsed::Gra(tier));
                    }
                    // The tier parser reported why it rejected the tier.
                    Ok(talkbank_model::ParseOutcome::Rejected) => {
                        push(retain_rejected(
                            line_source,
                            DependentTierParsed::RejectedGra,
                            errors,
                        ));
                    }
                    Err(_) => {
                        push(reject_unreadable_body(
                            line_source,
                            DependentTierParsed::RejectedGra,
                            report_unreadable_body,
                            errors,
                        ));
                    }
                }
            }
            DependentBodyKind::Sin => {
                match dependent_tiers::sin_tier_parser(extent)
                    .parse(tier_tokens)
                    .into_result()
                {
                    Ok(tier) => push(DependentTierParsed::Sin(tier)),
                    Err(_) => {
                        push(reject_unreadable_body(
                            line_source,
                            DependentTierParsed::RejectedSin,
                            report_unreadable_body,
                            errors,
                        ));
                    }
                }
            }
            DependentBodyKind::Wor => {
                match dependent_tiers::wor_tier_parser(lexed.source_text(), extent)
                    .parse(tier_tokens)
                    .into_result()
                {
                    Ok(wor) => push(DependentTierParsed::Wor(wor)),
                    Err(_) => {
                        push(reject_unreadable_body(
                            line_source,
                            DependentTierParsed::RejectedWor,
                            report_unreadable_body,
                            errors,
                        ));
                    }
                }
            }
            DependentBodyKind::Text => {
                let Ok(label) = admit_text_label() else {
                    continue;
                };
                // A free-text body is judged by the shared model before this
                // backend reads its tokens: an unreadable one becomes the
                // model's marker, with the model's one E316, and its tokens
                // (the lexer's error token at every stray U+0015) are not
                // admitted, so nothing else is reported for the line. The
                // other backend asks the same question of the same line.
                match talkbank_model::UnreadableTextTier::judge_line(
                    line_source.text(),
                    line_source.span(),
                    errors,
                ) {
                    talkbank_model::FreeTextBody::Unreadable(marker) => {
                        push(DependentTierParsed::Unreadable(marker));
                        continue;
                    }
                    talkbank_model::FreeTextBody::Readable
                    | talkbank_model::FreeTextBody::NotJudged => {}
                }
                let content = dependent_tiers::DiagnosedTextTierTokens::admit(selected, errors);
                push(match content {
                    // This is the one place a text body's label selects its
                    // lowering: the model said what the label names when it
                    // was admitted, and the label carries that to conversion.
                    talkbank_model::ParseOutcome::Parsed(content) => {
                        match label.into_text_body() {
                            Ok(label) => DependentTierParsed::Text {
                                label,
                                content: content.into_content(),
                            },
                            // The lexer and the model disagree about a
                            // structured label. That is this backend's
                            // defect: say so and keep the line as rejected
                            // source, never as a tier built from text.
                            Err(fault) => {
                                line_content.report_error(
                                    talkbank_model::ErrorCode::InternalError,
                                    &fault.to_string(),
                                    errors,
                                );
                                DependentTierParsed::RejectedText {
                                    label: fault.into_label(),
                                }
                            }
                        }
                    }
                    talkbank_model::ParseOutcome::Rejected => {
                        DependentTierParsed::RejectedText { label }
                    }
                });
            }
        }
    }

    dep_tiers
}
