//! Part of the AST→model conversion (see `mod.rs`); split out for file size.

use crate::ast;
use talkbank_model::DocumentLines;
use talkbank_model::ErrorSink;
use talkbank_model::model::*;

use super::*;

/// Lower a main tier using the source retained by its line machine.
///
/// A caller cannot substitute unrelated source during conversion:
///
/// ```text
/// use talkbank_parser_re2c::{convert::main_tier_to_model, ast::LocatedMainTier};
/// use talkbank_parser_re2c::source_text::SourceText;
/// fn replace_source(tier: &LocatedMainTier<'_>, foreign: &str) {
///     main_tier_to_model(tier, SourceText::new(foreign), &talkbank_model::NullErrorSink);
/// }
/// ```
pub(crate) fn main_tier_to_model(
    located: ast::LocatedMainTier<'_>,
    errors: &(impl ErrorSink + ?Sized),
) -> MainTier {
    let (mt, locations, source) = located.into_parts();
    let speaker = SpeakerCode::new(mt.speaker.text());
    let content_items: Vec<UtteranceContent> = mt
        .tier_body
        .contents
        .iter()
        .map(|c| content_item_to_model(c, source, errors))
        .collect();
    // The AST admitted the ending as one value, so this lowers totally: a
    // postcode is never handed over without its terminator.
    let ending = match mt.tier_body.ending {
        ast::MainTierEnding::Unterminated => talkbank_model::model::TierEnding::Unterminated,
        ast::MainTierEnding::Terminated {
            terminator,
            postcodes,
        } => talkbank_model::model::TierEnding::terminated_with(
            terminator,
            postcodes
                .iter()
                .map(|postcode| postcode_to_model(postcode, source, errors))
                .collect(),
        ),
    };

    let mut main_tier = MainTier::new(locations, speaker, content_items, ending);
    // A byte beside an unreadable stretch that no item holds (the bell of
    // `hel\u{7}lo`) belongs to the stretch, so writing back keeps it.
    main_tier
        .content
        .close_unreadable_gaps(source.whole_slice().text());

    // Report the shared model's retained freecode recovery at every depth.
    talkbank_model::alignment::helpers::walk_content(
        &main_tier.content.content,
        None,
        &mut |item| {
            if let talkbank_model::alignment::helpers::ContentItem::Freecode(code) = item {
                code.validate_recovery(errors);
            }
        },
    );

    // Parsed and rejected terminal bullets both occupy the shared slot.
    if let Some(bullet) = mt.tier_body.media_bullet {
        main_tier = main_tier.with_bullet(bullet_from_token(bullet, source));
    }
    main_tier.content.extract_terminal_bullet();

    // The grammar already admitted each linker's meaning and source location.
    main_tier = main_tier.with_linkers(mt.tier_body.linkers);

    // Grammar admission owns both the code and its original location.
    if let Some(precode) = mt.tier_body.langcode {
        main_tier = main_tier.with_language_code(precode);
    }

    main_tier
}

/// Lower a lexed postcode at its own bytes in `source`, or report the
/// recoverable lexical match there when it has no content.
fn postcode_to_model(
    postcode: &crate::token::PostcodeToken<'_>,
    source: crate::source_text::SourceText<'_>,
    errors: &(impl ErrorSink + ?Sized),
) -> Postcode {
    let value = Postcode::from_lexed(
        locate(source, postcode.lexeme()),
        postcode.text(),
        postcode.lexeme(),
    );
    if value.text().is_none() {
        errors.report(talkbank_model::ParseError::new(
            talkbank_model::ErrorCode::InvalidPostcode,
            diagnostic_location(source, postcode.lexeme()),
            "Postcode is missing required content",
        ));
    }
    value
}

// ═══════════════════════════════════════════════════════════════
// Utterance conversion
// ═══════════════════════════════════════════════════════════════

pub(crate) fn utterance_to_model(
    u: ast::Utterance<'_>,
    errors: &(impl talkbank_model::FunnelSink + ?Sized),
) -> talkbank_model::model::Utterance {
    // The main tier records what parsing it reported (recovery and the body
    // check) and what lowering it reports here: the two phases Tree-sitter's
    // single main-tier lowering covers, through the recorder both share.
    let main_findings = talkbank_model::TierFindings::new(errors);
    let (main_tier, main_parse, dependent_tiers) = u.into_parts();
    let mut main = main_tier_to_model(main_tier, &main_findings);
    main.record_parse(main_parse);
    main.record_parse(main_findings.finish());
    // Every admitted entry lowers once, retaining its recovery and content
    // span, and attaches through the shared policy. The one entry that
    // yields no tier is a line the shared model refused to retain, which it
    // reported as this backend's defect; the drop carries that report, so
    // the utterance records the lost line.
    let mut tiers = talkbank_model::LoweredTiers::new(main);
    for entry in dependent_tiers {
        tiers.attach_lowered(match lower_dependent_entry(entry, errors) {
            // Dependent tiers record nothing more here: a tier kept as
            // unparsed source withdraws its own alignment domain when the
            // utterance's health is read (`Utterance::parse_health`), from
            // the tiers themselves, and an error inside one is recorded on
            // it by the parse's sweep.
            Ok(entry) => talkbank_model::DependentLowering::Kept {
                entry,
                parse: talkbank_model::TierParse::Clean,
            },
            Err(dropped) => dropped.into_lowering(),
        });
    }
    errors.funnel().finish_utterance(tiers)
}

/// A dependent-tier line model conversion could not keep, with the finding
/// of the tool failure the shared model reported for it.
#[derive(Debug)]
pub struct DroppedLine {
    kind: Option<talkbank_model::generated::dependent_tier_labels::StandardDependentTierKind>,
    region: talkbank_model::Span,
    reported: talkbank_model::RecoveryFinding,
}

impl DroppedLine {
    /// The drop as the shared attach policy records it.
    #[must_use]
    pub const fn into_lowering(self) -> talkbank_model::DependentLowering {
        talkbank_model::DependentLowering::Dropped {
            kind: self.kind,
            region: self.region,
            reported: self.reported,
        }
    }
}

/// Move a parsed dependent tier and its content geometry into a model entry.
///
/// Every admitted entry produces exactly one model tier, with one
/// exception: a line the shared model refuses to retain as source, here or
/// when the AST was built ([`ast::DependentTierParsed::Refused`]), which the
/// model has reported as this backend's defect, comes back as the
/// [`DroppedLine`] that records it. Rejected
/// content keeps its shared recovery variant; that variant, not this
/// function, withdraws the tier's alignment trust when the utterance's
/// health is read. No consumer can silently filter a failed conversion out
/// of the utterance.
///
/// A Phon companion, readable or not, is lowered by the shared model
/// (`PhonTierKind::lower`); a refused one comes back as its recovery variant.
pub(crate) fn lower_dependent_entry(
    entry: ast::DependentTierEntryParsed<'_>,
    errors: &(impl ErrorSink + ?Sized),
) -> Result<DependentTierEntry, DroppedLine> {
    use talkbank_model::dependent_tier::{ObservedTierLine, PhonLineSyntax};
    use talkbank_model::generated::dependent_tier_labels::StandardDependentTierKind;
    let (tier, content_range, original) = entry.into_parts();
    let extent = original.span();
    let source = original.source();
    let location = talkbank_model::Location::Located(extent);
    // The complete observed line, as the shared model retains one.
    // A refused line is dropped with the finding of the tool failure the
    // model reported, in the domain of the tier it would have been.
    let observe_line = |kind: Option<StandardDependentTierKind>| {
        ObservedTierLine::for_parser(extent, original.text(), errors).map_err(|reported| {
            DroppedLine {
                kind,
                region: extent,
                reported,
            }
        })
    };

    let model = match tier {
        // A rejected structured tier keeps its line under its own recovery
        // variant. The line was checked against the variant's label when it
        // was retained.
        ast::DependentTierParsed::RejectedMor(tier) => {
            talkbank_model::DependentTier::UnparsedMor(tier)
        }
        ast::DependentTierParsed::RejectedPho(tier) => {
            talkbank_model::DependentTier::UnparsedPho(tier)
        }
        ast::DependentTierParsed::RejectedMod(tier) => {
            talkbank_model::DependentTier::UnparsedMod(tier)
        }
        ast::DependentTierParsed::RejectedSin(tier) => {
            talkbank_model::DependentTier::UnparsedSin(tier)
        }
        ast::DependentTierParsed::Mor(mor) => talkbank_model::model::DependentTier::Mor(mor),
        ast::DependentTierParsed::RejectedGra(tier) => {
            talkbank_model::DependentTier::UnparsedGra(tier)
        }
        ast::DependentTierParsed::Gra(gra) => talkbank_model::DependentTier::Gra(gra),
        ast::DependentTierParsed::Pho(pho) => talkbank_model::DependentTier::Pho(pho),
        ast::DependentTierParsed::Mod(pho) => talkbank_model::DependentTier::Mod(pho),
        ast::DependentTierParsed::Sin(sin) => talkbank_model::DependentTier::Sin(sin),
        ast::DependentTierParsed::RejectedWor(tier) => {
            talkbank_model::DependentTier::UnparsedWor(tier)
        }
        ast::DependentTierParsed::Wor(wor) => talkbank_model::DependentTier::Wor(wor),
        ast::DependentTierParsed::RejectedText { label } => {
            let raw = observe_line(label.phon_companion().map(StandardDependentTierKind::Phon))?;
            match label.phon_companion() {
                // The lexer refused this line as CHAT text and reported it.
                // The shared model keeps the line and its typed refusal; the
                // recovery variant withdraws its own tier's alignment trust.
                Some(kind) => kind.lower(raw, PhonLineSyntax::Damaged, errors),
                // Marked under the label the line itself carries; the
                // lexer has reported why it could not be read.
                None => talkbank_model::DependentTier::UnreadableText(
                    talkbank_model::UnreadableTextTier::new(label.to_label(), raw.location()),
                ),
            }
        }
        ast::DependentTierParsed::Unreadable(marker) => {
            talkbank_model::DependentTier::UnreadableText(marker)
        }
        // Refused when the AST was built; the model reported the tool
        // failure then, and the drop carries its finding.
        ast::DependentTierParsed::Refused { kind, reported } => {
            return Err(DroppedLine {
                kind: Some(kind),
                region: extent,
                reported,
            });
        }
        // The label was classified once, at prefix admission; this match is
        // over the lowering it selected and compares no label text.
        ast::DependentTierParsed::Text { label, content } => match label.route() {
            // Empty observed content remains explicit, not invented
            // whitespace: `TextTier::empty` says the tier declared nothing.
            ast::TextTierRoute::PlainText(kind) => {
                kind.lower(match RecoveryText::free_text(content.text()) {
                    Ok(text) => TextTier::new(location, text),
                    Err(_) => TextTier::empty(location),
                })
            }

            // A Phon companion: hand the complete observed line to the shared
            // model's one lowering edge, which is total: it returns exactly
            // one tier for every line, and this backend attaches it. This
            // backend reports nothing for a body the Phon grammar refuses;
            // validation reports that rule after source presence and group
            // pause. A line that does not carry the kind's label is reported
            // by the model and becomes the unreadable-text marker, as from
            // the other backend.
            ast::TextTierRoute::Phon(kind) => kind.lower(
                observe_line(Some(StandardDependentTierKind::Phon(*kind)))?,
                PhonLineSyntax::Clean,
                errors,
            ),

            // The custom namespace is disjoint from the standard labels, and
            // its content is never interpreted.
            ast::TextTierRoute::UserDefined(user_label) => {
                // Its text is not interpreted, but a media bullet in it is
                // still a bullet to the lexer, and the whitespace after one is
                // its delimiter, as on every text tier.
                if crate::convert::has_tab_after_delimiter(content.tokens()) {
                    errors.report(talkbank_model::ParseError::at_location(
                        talkbank_model::ErrorCode::UnparsableContent,
                        location,
                        format!(
                            "malformed %{} text content: {}",
                            label.as_str(),
                            crate::convert::BulletContentRefusal::TabAfterDelimiter
                        ),
                    ));
                }
                talkbank_model::model::DependentTier::UserDefined(
                    talkbank_model::model::UserDefinedDependentTier {
                        label: user_label.clone(),
                        // No fabrication. An empty tier is now representable,
                        // so this reports what it found and lets E756 judge it.
                        // It used to substitute a single space, which tripped
                        // E756 by accident: the right diagnostic for the wrong
                        // reason, and only because the model had no honest way
                        // to say "this line carried nothing".
                        content: RecoveryText::free_text(content.text()).ok(),
                        location,
                    },
                )
            }

            // Only the admitted bullet-text family pays for bullet conversion.
            // Its one fallible lowering either supplies all nine constructors
            // with admitted content or retains the original rejected tier.
            ast::TextTierRoute::BulletText(kind) => {
                match tokens_to_bullet_content(content.tokens(), source) {
                    Ok(content) => kind.lower(location, content),
                    Err(error) => {
                        errors.report(talkbank_model::ParseError::at_location(
                            talkbank_model::ErrorCode::UnparsableContent,
                            location,
                            format!("malformed %{} text content: {error}", label.as_str()),
                        ));
                        talkbank_model::DependentTier::UnreadableText(
                            talkbank_model::UnreadableTextTier::new(
                                label.nonempty().clone(),
                                location,
                            ),
                        )
                    }
                }
            }

            // TimTier (structured time)
            ast::TextTierRoute::Tim => {
                let raw_text = content.text();
                // An empty `%tim` is not merely undeclared, it is a time
                // that is not there; a substituted space once made it parse
                // as though a value had been read.
                //
                // It also used to lose the `Tim` identity, lowering an empty
                // `%tim:` to an unsupported DEPENDENT TIER and so reporting
                // E605 ("unsupported dependent tier '%tim'") about a tier
                // name that is perfectly supported. `TimTier` grew the
                // `Empty` state on 2026-08-16, so the tier keeps its
                // identity and E756 judges it, agreeing with tree-sitter.
                //
                // Emptiness is tested AFTER trimming, not by
                // `RecoveryText`: a body of one space is a declaration
                // that was never made, and treating it as content made
                // `from_text` call it a non-time and report E603, "Invalid
                // %tim tier format: ''", ALONGSIDE E756. Two codes for one
                // fact, and the more specific of them false. Tree-sitter's
                // separator absorbs that space and reaches `Empty`, so this
                // is also what makes the two backends agree.
                //
                // The content is stored UNTRIMMED. Only the verdict uses
                // `trim`; trimming the payload too would change the bytes a
                // `%tim` line roundtrips to, which is a different change
                // from the one being made here.
                talkbank_model::model::DependentTier::Tim(match RecoveryText::new(raw_text) {
                    Ok(text) if text.as_str().trim().is_empty() => {
                        talkbank_model::dependent_tier::TimTier::empty(location)
                    }
                    Ok(text) => talkbank_model::dependent_tier::TimTier::from_text(location, text),
                    Err(_) => talkbank_model::dependent_tier::TimTier::empty(location),
                })
            }

            // Any other label: kept as an unsupported tier under its name.
            ast::TextTierRoute::Unsupported => talkbank_model::model::DependentTier::Unsupported(
                talkbank_model::model::UnsupportedDependentTier {
                    label: label.nonempty().clone().into(),
                    content: RecoveryText::new(content.text()).ok(),
                    location,
                },
            ),
        },
    };
    Ok(DependentTierEntry::from_source(model, content_range))
}

// ═══════════════════════════════════════════════════════════════
// ChatFile conversion
// ═══════════════════════════════════════════════════════════════

/// Lower a parsed re2c AST to the model, reporting the lowering's own
/// diagnostics into `errors`.
///
/// # Why this is a function and not `From`
///
/// It was `impl From<&ast::ChatFile> for ChatFile`, which is infallible by
/// signature and so had nowhere to put a diagnostic. Utterance lowering
/// reports into the sink; an infallible conversion that discards what it
/// learned is the banned shape.
///
/// The participant join's findings (E522, E523, E524) are not reported
/// here: `ChatFile::validate` owns them and reports them once, for parsed
/// and imported models alike. Both parsers reporting them as well made each
/// finding appear twice.
///
/// The sink is the parse's `ParseFindings`, by type, so conversion cannot be
/// handed the caller's outer sink and every error it reports reaches a model
/// record.
pub(crate) fn chat_file_to_model<S: ErrorSink + ?Sized>(
    file: ast::ChatFile<'_>,
    errors: &talkbank_model::ParseFindings<'_, S>,
) -> DocumentLines {
    file.into_lines()
        .into_iter()
        .map(|line| match line {
            // The parse's `ParseFindings` records any recovery here.
            ast::Line::Header(header) => {
                let (span, header) = header.into_parts();
                talkbank_model::model::Line::header(span, header)
            }
            ast::Line::Utterance(u) => {
                talkbank_model::model::Line::Utterance(Box::new(utterance_to_model(*u, errors)))
            }
            ast::Line::Unreadable(line) => talkbank_model::model::Line::Unreadable(line),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::lower_dependent_entry;
    use crate::ast::{DependentTierEntryParsed, DependentTierParsed, TextTierLabel};
    use talkbank_model::{ErrorCode, ErrorCollector, LoweredTiers};

    /// Guards: a dependent-tier line the shared model refuses to retain (here two lines handed
    ///   over as one, a backend defect) is not dropped silently from the utterance: the
    ///   conversion returns the drop with the finding of the tool failure it reported, and
    ///   attaching it records the lost line on the utterance, so the parse can neither be
    ///   admitted nor exported as valid with the tier missing.
    /// Kind: contract
    /// Not a type: the defect is a lexer handing over text that is not one tier line; no
    ///   authored input reaches it, so only an entry built in this crate around such text can
    ///   show that the drop carries its record (the drop itself cannot be built without one).
    /// State: none.
    /// Concurrency: none.
    #[test]
    fn a_line_the_model_refuses_is_dropped_with_its_record() -> Result<(), String> {
        let text = "%xfoo:\tone\n%xfoo:\ttwo\n";
        let source = crate::source_text::SourceText::new(text);
        let label = TextTierLabel::from_prefix_text("%xfoo:\t").map_err(|e| format!("{e:?}"))?;
        let entry = DependentTierEntryParsed::from_lexed(
            DependentTierParsed::RejectedText { label },
            None,
            source.whole_slice(),
        );
        let errors = ErrorCollector::new();
        let Err(dropped) = lower_dependent_entry(entry, &errors) else {
            return Err("a refused line must come back as a recorded drop".into());
        };
        let codes: Vec<_> = errors.into_vec().into_iter().map(|e| e.code).collect();
        assert_eq!(codes, [ErrorCode::InternalError]);

        let main = talkbank_model::MainTier::new(
            talkbank_model::MainTierLocations::UNLOCATED,
            "CHI",
            Vec::new(),
            talkbank_model::Terminator::Period {
                location: talkbank_model::Location::Unlocated,
            },
        );
        let mut tiers = LoweredTiers::new(main);
        tiers.attach_lowered(dropped.into_lowering());
        assert!(tiers.dependent_tiers.is_empty());
        assert!(
            tiers.main.recovery().is_some(),
            "the dropped line is recorded on the utterance"
        );
        Ok(())
    }
}
