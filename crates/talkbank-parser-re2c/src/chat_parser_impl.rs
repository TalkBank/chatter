//! Implementation of the `ChatParser` trait for the re2c-based parser.
//!
//! This makes our parser a drop-in replacement for `TreeSitterParser`
//! via the shared `ChatParser` trait. Shared tests verify both parsers
//! produce semantically equivalent output.

use talkbank_model::model::{
    ActTier, AddTier, CodTier, ComTier, DependentTier as ModelDependentTier, ExpTier, GpxTier,
    GraTier as ModelGraTier, GrammaticalRelation, Header, IDHeader, IntTier,
    MainTier as ModelMainTier, MorTier as ModelMorTier, MorWord, ParticipantEntry,
    PhoTier as ModelPhoTier, PhoWord, SitTier, SpaTier, Utterance as ModelUtterance, WorTier, Word,
};
use talkbank_model::{
    ErrorSink, FragmentFindings, FragmentSemanticContext, FragmentSource, ParseOutcome,
    ParserBackend, SpanShift, UtteranceCardinalityError,
};

use crate::parser::entry_points::ControlCheckedFragment;

mod text_tier;

/// Re2c-based CHAT parser implementing the shared `ChatParser` trait.
///
/// Unlike `TreeSitterParser`, this parser uses re2c for lexing and
/// source-owning tokens and chumsky parser combinators. It does not require
/// tree-sitter to be installed or configured.
pub struct Re2cParser;

/// What opens a whole-file parse of this backend
/// (`talkbank_model::ParseFindings::parse`). No public constructor, so only
/// this crate opens one:
///
/// ```compile_fail,E0423
/// let _key = talkbank_parser_re2c::chat_parser_impl::Re2cFunnelKey(());
/// ```
#[derive(Debug)]
pub struct Re2cFunnelKey(());

impl Re2cFunnelKey {
    /// The key, for this crate's whole-file parse.
    pub(crate) const fn new() -> Self {
        Self(())
    }
}

impl Re2cParser {
    /// Create a new re2c parser instance.
    ///
    /// Unlike `TreeSitterParser`, this is zero-cost, no grammar loading,
    /// no internal buffers. The parser is stateless and `Send + Sync`.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }

    /// Token entry points have no file dispatcher to inspect caller controls.
    /// Do that inspection before the lexer can reach its end-of-input sentinel.
    fn token_fragment_source<'source>(
        input: &'source str,
        offset: usize,
        errors: &impl ErrorSink,
    ) -> ParseOutcome<FragmentSource<'source>> {
        let ParseOutcome::Parsed(source) = FragmentSource::admit(input, offset, errors) else {
            return ParseOutcome::rejected();
        };
        talkbank_model::validation::report_control_characters(input, &source.error_sink(errors));
        ParseOutcome::parsed(source)
    }

    /// Keep the admitted caller origin through one control check and lowering.
    /// The control finding and the fragment's established rejection report
    /// both use the caller's coordinates.
    fn control_checked_fragment<'source, T: SpanShift, S: ErrorSink>(
        input: &'source str,
        offset: usize,
        errors: &FragmentFindings<'_, S>,
        context: &str,
        lower: impl FnOnce(ControlCheckedFragment<'source>, &dyn ErrorSink) -> ParseOutcome<T>,
    ) -> ParseOutcome<T> {
        let ParseOutcome::Parsed(source) = FragmentSource::admit(input, offset, errors) else {
            return ParseOutcome::Rejected;
        };
        let diagnostics = source.error_sink(errors);
        match ControlCheckedFragment::admit_reporting(source.input(), &diagnostics)
            .and_then(|checked| lower(checked, &diagnostics))
        {
            ParseOutcome::Parsed(value) => source.rebase_reporting(value, errors),
            ParseOutcome::Rejected => Self::rejected_fragment(source, errors, context),
        }
    }

    /// Report the location in caller coordinates, quoting only a located word.
    fn report_missing_omission_context(
        source: FragmentSource<'_>,
        errors: &impl ErrorSink,
        location: talkbank_model::Location,
    ) {
        let context = location.span().map(|span| {
            talkbank_model::ErrorContext::new(source.input(), span, "CA omission shorthand")
        });
        source
            .error_sink(errors)
            .report(talkbank_model::ParseError::new(
                talkbank_model::ErrorCode::InvalidWordFormat,
                talkbank_model::DiagnosticLocation::from(location),
                context,
                "Main-tier fragment requires an explicit CA option to interpret omission shorthand",
            ));
    }

    /// Native rejection must reach the caller's sink, not only the return enum.
    /// The admitted source owns both the original bytes and coordinate origin.
    /// Refuse the fragment for its shape. The reason is reported only when
    /// the lowering reported no error of its own, so a recovered parse is
    /// refused on its own errors with no cascade.
    fn rejected_fragment<T, S: ErrorSink>(
        source: talkbank_model::FragmentSource<'_>,
        errors: &FragmentFindings<'_, S>,
        context: &str,
    ) -> ParseOutcome<T> {
        errors.refuse(source, Self::fragment_refusal(source, context))
    }

    /// The refusal of a whole fragment for `context`, in its own coordinates.
    fn fragment_refusal(
        source: talkbank_model::FragmentSource<'_>,
        context: &str,
    ) -> talkbank_model::ParseError {
        let input = source.input();
        talkbank_model::ParseError::new(
            talkbank_model::ErrorCode::UnparsableContent,
            talkbank_model::DiagnosticLocation::from_offsets(0, input.len()),
            talkbank_model::ErrorContext::new(
                input,
                talkbank_model::Span::new(0, input.len()),
                context,
            ),
            format!("Native re2c grammar rejected the {context} fragment"),
        )
    }
}

impl Default for Re2cParser {
    fn default() -> Self {
        Self::new()
    }
}

impl ParserBackend for Re2cParser {
    type FunnelKey = Re2cFunnelKey;

    fn backend_name(&self) -> &'static str {
        "Re2cParser"
    }

    fn lower_chat_file(
        &self,
        input: &str,
        offset: usize,
        errors: &impl ErrorSink,
    ) -> ParseOutcome<talkbank_model::LenientChatFile> {
        let ParseOutcome::Parsed(fragment_source) =
            talkbank_model::FragmentSource::admit(input, offset, errors)
        else {
            return ParseOutcome::rejected();
        };
        let diagnostics = fragment_source.error_sink(errors);
        let file = crate::parser::parse_chat_file_to_model(input, &diagnostics);
        file.and_then(|file| fragment_source.rebase_reporting(file, errors))
    }

    fn lower_header<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<Header> {
        let ParseOutcome::Parsed(fragment_source) =
            talkbank_model::FragmentSource::admit(input, offset, errors)
        else {
            return ParseOutcome::rejected();
        };
        // The header and at most one line ending, read by the whole-file
        // lexer and parser: whitespace before the `@`, a blank line after
        // the header, or trailing whitespace the grammar does not admit is
        // reported as the whole-file parse reports it.
        let diagnostics = fragment_source.error_sink(errors);
        match crate::parser::HeaderFragment::parse(input, &diagnostics) {
            Some(fragment) => fragment_source.rebase_reporting(fragment.lower(), errors),
            None => ParseOutcome::rejected(),
        }
    }

    fn lower_id_header<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<IDHeader> {
        let ParseOutcome::Parsed(fragment_source) =
            talkbank_model::FragmentSource::admit(input, offset, errors)
        else {
            return ParseOutcome::rejected();
        };
        // The shared trait accepts a complete header, unlike the low-level
        // body-only helper. Native header admission keeps the prefix out of
        // the language field and accounts for every original caller byte.
        let diagnostics = fragment_source.error_sink(errors);
        match crate::parser::HeaderFragment::parse(input, &diagnostics).map(|header| header.lower())
        {
            Some(Header::ID(id)) => fragment_source.rebase_reporting(id, errors),
            _ => Self::rejected_fragment(fragment_source, errors, "ID header"),
        }
    }

    fn lower_participant_entry<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<ParticipantEntry> {
        let ParseOutcome::Parsed(fragment_source) =
            talkbank_model::FragmentSource::admit(input, offset, errors)
        else {
            return ParseOutcome::rejected();
        };
        // An entry lowered past a reported error is refused by the
        // fragment admission, so only the entry's shape is decided here.
        let diagnostics = fragment_source.error_sink(errors);
        crate::parser::parse_participants_header(input, &diagnostics).and_then(
            |parsed| match parsed.as_slice() {
                [entry] if entry.role().is_some() => {
                    fragment_source.rebase_reporting(entry.clone(), errors)
                }
                _ => Self::rejected_fragment(fragment_source, errors, "single participant entry"),
            },
        )
    }

    fn lower_utterance<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<ModelUtterance> {
        self.lower_utterance_with_context(input, offset, &FragmentSemanticContext::new(), errors)
    }

    fn lower_utterance_with_context<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        context: &FragmentSemanticContext,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<ModelUtterance> {
        let ParseOutcome::Parsed(fragment_source) =
            talkbank_model::FragmentSource::admit(input, offset, errors)
        else {
            return ParseOutcome::rejected();
        };
        let diagnostics = fragment_source.error_sink(errors);
        let ParseOutcome::Parsed(file) =
            crate::parser::parse_chat_file_to_model(input, &diagnostics)
        else {
            return ParseOutcome::Rejected;
        };
        // A recovered parse reported its errors into `errors`, so the
        // fragment admission refuses whatever is returned here.
        let single = match errors.single_utterance(file) {
            Ok(single) => single,
            Err(UtteranceCardinalityError::Missing) => {
                return Self::rejected_fragment(fragment_source, errors, "utterance");
            }
            // A second utterance is the caller's own defect, reported
            // whatever the first one's parse reported: not a consequence.
            Err(UtteranceCardinalityError::Multiple) => {
                fragment_source
                    .error_sink(errors)
                    .report(Self::fragment_refusal(
                        fragment_source,
                        "single utterance (multiple utterances supplied)",
                    ));
                return ParseOutcome::rejected();
            }
        };
        match single.interpret_omissions(context) {
            Ok(utterance) => fragment_source.rebase_reporting(utterance, errors),
            Err(location) => {
                Self::report_missing_omission_context(fragment_source, errors, location);
                ParseOutcome::rejected()
            }
        }
    }

    fn lower_main_tier<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<ModelMainTier> {
        self.lower_main_tier_with_context(input, offset, &FragmentSemanticContext::new(), errors)
    }

    fn lower_main_tier_with_context<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        context: &FragmentSemanticContext,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<ModelMainTier> {
        let ParseOutcome::Parsed(fragment_source) =
            talkbank_model::FragmentSource::admit(input, offset, errors)
        else {
            return ParseOutcome::rejected();
        };
        let diagnostics = fragment_source.error_sink(errors);
        // Reuse the native file dispatcher on the original fragment, so
        // recovered orphan annotations and missing separators remain errors.
        let ParseOutcome::Parsed(parsed) =
            crate::parser::parse_chat_file_streaming(input, &diagnostics)
        else {
            return ParseOutcome::Rejected;
        };
        let mut lines = parsed.into_lines().into_iter();
        match (lines.next(), lines.next()) {
            (Some(crate::ast::Line::Utterance(utterance)), None)
                if utterance.dependent_tiers().is_empty() =>
            {
                let (main, _, _) = utterance.into_parts();
                let model = crate::convert::main_tier_to_model(main, &diagnostics);
                match context.interpret_main_tier(model) {
                    Ok(main) => fragment_source.rebase_reporting(main, errors),
                    Err(location) => {
                        Self::report_missing_omission_context(fragment_source, errors, location);
                        ParseOutcome::rejected()
                    }
                }
            }
            _ => Self::rejected_fragment(fragment_source, errors, "main tier"),
        }
    }

    fn lower_word<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<Word> {
        self.lower_word_with_context(input, offset, &FragmentSemanticContext::new(), errors)
    }

    fn lower_word_with_context<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        context: &FragmentSemanticContext,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<Word> {
        Self::control_checked_fragment(input, offset, errors, "word", |checked, diagnostics| {
            let Some(mut word) = checked.parse_standalone_word(&diagnostics) else {
                return ParseOutcome::Rejected;
            };
            if context
                .conversation_mode()
                .has_effect(talkbank_model::model::CaOptionEffect::ParentheticalIsCaOmission)
            {
                talkbank_model::model::content::word::ca::normalize_ca_omission_word(&mut word);
            }
            ParseOutcome::Parsed(word)
        })
    }

    fn lower_mor_tier<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<ModelMorTier> {
        let ParseOutcome::Parsed(fragment_source) = FragmentSource::admit(input, offset, errors)
        else {
            return ParseOutcome::rejected();
        };
        crate::parser::parse_mor_tier_with_errors(input, &fragment_source.error_sink(errors))
            .and_then(|tier| fragment_source.rebase_reporting(tier, errors))
    }

    fn lower_mor_word<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<MorWord> {
        let ParseOutcome::Parsed(fragment_source) = FragmentSource::admit(input, offset, errors)
        else {
            return ParseOutcome::rejected();
        };
        crate::parser::parse_mor_word_with_errors(input, &fragment_source.error_sink(errors))
            .and_then(|word| fragment_source.rebase_reporting(word, errors))
    }

    fn lower_gra_tier<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<ModelGraTier> {
        let ParseOutcome::Parsed(fragment_source) = FragmentSource::admit(input, offset, errors)
        else {
            return ParseOutcome::rejected();
        };
        let diagnostics = fragment_source.error_sink(errors);
        crate::parser::parse_gra_tier_with_errors(input, &diagnostics)
            .and_then(|tier| fragment_source.rebase_reporting(tier, errors))
    }

    fn lower_gra_relation<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<GrammaticalRelation> {
        let ParseOutcome::Parsed(fragment_source) = FragmentSource::admit(input, offset, errors)
        else {
            return ParseOutcome::rejected();
        };
        let diagnostics = fragment_source.error_sink(errors);
        crate::parser::parse_gra_relation_with_errors(input, &diagnostics)
            .and_then(|relation| fragment_source.rebase_reporting(relation, errors))
    }

    fn lower_pho_tier<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<ModelPhoTier> {
        Self::control_checked_fragment(
            input,
            offset,
            errors,
            "phonology tier",
            |checked, diagnostics| match checked.parse_pho_body(&diagnostics) {
                ParseOutcome::Parsed(tier) if !tier.items.is_empty() => ParseOutcome::Parsed(tier),
                ParseOutcome::Parsed(_) | ParseOutcome::Rejected => ParseOutcome::Rejected,
            },
        )
    }

    fn lower_pho_word<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<PhoWord> {
        Self::control_checked_fragment(
            input,
            offset,
            errors,
            "phonology word",
            |checked, diagnostics| {
                checked.parse_pho_body(&diagnostics).and_then(|tier| {
                    let items: Result<[talkbank_model::PhoItem; 1], _> =
                        tier.items.into_vec().try_into();
                    match items {
                        Ok([talkbank_model::PhoItem::Word(word)]) => ParseOutcome::Parsed(word),
                        Ok([talkbank_model::PhoItem::Group(_)]) | Err(_) => ParseOutcome::Rejected,
                    }
                })
            },
        )
    }

    fn lower_sin_tier<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<talkbank_model::model::SinTier> {
        Self::control_checked_fragment(
            input,
            offset,
            errors,
            "nonempty SIN tier",
            |checked, diagnostics| checked.parse_sin_body(&diagnostics),
        )
    }

    fn lower_act_tier<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<ActTier> {
        text_tier::parse(input, offset, errors)
    }

    fn lower_cod_tier<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<CodTier> {
        text_tier::parse(input, offset, errors)
    }

    fn lower_com_tier<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<ComTier> {
        text_tier::parse(input, offset, errors)
    }

    fn lower_exp_tier<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<ExpTier> {
        text_tier::parse(input, offset, errors)
    }

    fn lower_add_tier<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<AddTier> {
        text_tier::parse(input, offset, errors)
    }

    fn lower_gpx_tier<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<GpxTier> {
        text_tier::parse(input, offset, errors)
    }

    fn lower_int_tier<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<IntTier> {
        text_tier::parse(input, offset, errors)
    }

    fn lower_spa_tier<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<SpaTier> {
        text_tier::parse(input, offset, errors)
    }

    fn lower_sit_tier<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<SitTier> {
        text_tier::parse(input, offset, errors)
    }

    fn lower_wor_tier<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<WorTier> {
        let ParseOutcome::Parsed(fragment_source) =
            Self::token_fragment_source(input, offset, errors)
        else {
            return ParseOutcome::rejected();
        };
        let diagnostics = fragment_source.error_sink(errors);
        match crate::convert::wor_tier_from_input(input, &diagnostics) {
            Ok(wor) => fragment_source.rebase_reporting(wor, errors),
            // An unparsable %wor tier used to arrive here as an empty one, so a
            // malformed tier and a tier with no words were indistinguishable.
            // Its reason is reported; the finding proves it.
            Err(_reported) => ParseOutcome::rejected(),
        }
    }

    fn lower_dependent_tier<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<ModelDependentTier> {
        let ParseOutcome::Parsed(fragment_source) =
            talkbank_model::FragmentSource::admit(input, offset, errors)
        else {
            return ParseOutcome::rejected();
        };
        // The rebasing sink, for the reason the two `%gra` entry points above
        // give: this path emitted no diagnostics at all before the `%gra`
        // lowering became fallible, so passing the raw sink introduced the
        // fragment-local span rather than inheriting it.
        let diagnostics = fragment_source.error_sink(errors);
        // A fragment has no utterance, so there is no parse health to record
        // recovery in; the rejection itself still reaches `diagnostics`.
        if let Some(tier) = crate::parser::parse_dependent_fragment(input, &diagnostics)
            && let Ok(entry) = crate::convert::lower_dependent_entry(tier, &diagnostics)
        {
            return fragment_source.rebase_reporting(entry.tier, errors);
        }
        Self::rejected_fragment(fragment_source, errors, "dependent tier")
    }
}
