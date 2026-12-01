//! Fragment-aware parsing methods on TreeSitterParser.
//!
//! These methods accept an `offset` parameter for span adjustment and an
//! `ErrorSink` for streaming error reporting. They wrap the raw parsing
//! methods and handle offset correction for embedded CHAT fragments.
//!
//! CHAT reference anchors:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Headers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>
//!
//! # Architecture
//!
//! Most tier parsing follows the "minimal wrapper" pattern: the caller's
//! admitted `FragmentSource` is wrapped in a minimal valid CHAT document, the
//! wrapper is parsed, and the tier is lowered from the parse as a
//! `Synthetic<_>` value that only the wrapper can move into the caller's
//! coordinates (`api::fragment`). The pattern is encapsulated in
//! `parser_impl::wrapper_parse_tier()`.

use talkbank_model::dependent_tier::DependentTier;
use talkbank_model::model::{
    ActTier, AddTier, CodTier, ComTier, ExpTier, GpxTier, GraTier, GrammaticalRelation, Header,
    IDHeader, IntTier, MainTier, MorTier, MorWord, ParticipantEntry, PhoTier, PhoWord, SinTier,
    SitTier, SpaTier, Utterance, WorTier, Word,
};
use talkbank_model::{DiagnosticLocation, ErrorCode, ErrorContext, ErrorSink, ParseError};
use talkbank_model::{FragmentFindings, FragmentSemanticContext, ParseOutcome, ParserBackend};

use super::parser_impl::{
    GraRelationFragment, MorWordFragment, PhoWordFragment, wrapper_parse_generic_tier,
    wrapper_parse_tier,
};
use super::single_item::SingleItem;
use crate::parser::TreeSitterParser;

const PARTICIPANTS_HEADER_PREFIX: &str = "@Participants:\t";

fn reject_item_shape<T>(
    input: &str,
    errors: &impl ErrorSink,
    message: &'static str,
) -> ParseOutcome<T> {
    errors.report(ParseError::new(
        ErrorCode::InvalidWordFormat,
        DiagnosticLocation::from_offsets(0, input.len()),
        ErrorContext::new(input, talkbank_model::Span::new(0, input.len()), input),
        message,
    ));
    ParseOutcome::rejected()
}

/// Reject a main tier whose CA omission shorthand needs file context the
/// caller did not supply.
///
/// Runs over the INPUT-relative tier, before the fragment source rebases it,
/// so the word's location is already a snippet coordinate and the sink does
/// the one move into the caller's document. The shorthand's presence rejects
/// the fragment; the snippet is quoted only for a located word (every
/// tree-sitter word is).
fn report_context_dependent_main_tier_error(
    errors: &impl ErrorSink,
    input: &str,
    location: talkbank_model::Location,
) {
    let context = location.span().and_then(|span| {
        input
            .get(span.to_range())
            .map(|found| ErrorContext::new(input, span, found))
    });

    errors.report(
        ParseError::new(
            ErrorCode::InvalidWordFormat,
            DiagnosticLocation::from(location),
            context,
            "Main-tier fragment requires file context to interpret CA omission shorthand",
        )
        .with_suggestion(
            "Pass the document's own @Options through parse_main_tier_with_context, or write the omitted word as 0word, which needs no file context",
        ),
    );
}

/// What opens a whole-file parse of this backend
/// (`talkbank_model::ParseFindings::parse`). No public constructor, so only
/// this crate opens one:
///
/// ```compile_fail,E0423
/// let _key = talkbank_parser::api::TreeSitterFunnelKey(());
/// ```
#[derive(Debug)]
pub struct TreeSitterFunnelKey(());

impl TreeSitterFunnelKey {
    /// The key, for this crate's whole-file parse.
    pub(crate) const fn new() -> Self {
        Self(())
    }
}

/// The Tree-sitter fragment lowerings behind [`talkbank_model::ChatParser`].
///
/// Each takes an `offset` for span adjustment and reports every diagnostic
/// into the admission's [`FragmentFindings`], on success as on failure; the
/// shared `ChatParser` entry points, the only public route to them, refuse a
/// value lowered past a reported error.
///
/// For simple full-file parsing, use `parse_chat_file()` or
/// `parse_chat_file_streaming()` directly, no offset needed.
impl ParserBackend for TreeSitterParser {
    type FunnelKey = TreeSitterFunnelKey;

    fn backend_name(&self) -> &'static str {
        "TreeSitterParser"
    }

    // =========================================================================
    // Word-Level Fragment Parsing
    // =========================================================================

    /// Parse a word with the enclosing document's semantic options.
    ///
    /// Only admitted words are normalized; refusal and source coordinates are
    /// retained by the ordinary fragment boundary. CA interpretation uses the
    /// same typed operation as whole-document parsing, without reading raw text.
    fn lower_word_with_context<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        context: &FragmentSemanticContext,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<Word> {
        self.lower_word(input, offset, errors).map(|mut word| {
            if context
                .conversation_mode()
                .has_effect(talkbank_model::model::CaOptionEffect::ParentheticalIsCaOmission)
            {
                talkbank_model::model::content::word::ca::normalize_ca_omission_word(&mut word);
            }
            word
        })
    }

    /// Parse an individual word with offset adjustment and streaming errors.
    fn lower_word<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<Word> {
        let ParseOutcome::Parsed(fragment_source) =
            talkbank_model::FragmentSource::admit(input, offset, errors)
        else {
            return ParseOutcome::rejected();
        };
        // A word fragment has no file dispatcher to inspect its controls:
        // report them here, as the whole-file source admission would.
        talkbank_model::validation::report_control_characters(
            input,
            &fragment_source.error_sink(errors),
        );
        self.lower_word_input(input, &fragment_source.error_sink(errors))
            .and_then(|word| fragment_source.rebase_reporting(word, errors))
    }

    // =========================================================================
    // Main Tier Fragment Parsing
    // =========================================================================

    /// Parse a main tier line with offset adjustment and streaming errors.
    fn lower_main_tier<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<MainTier> {
        self.lower_main_tier_with_context(
            input,
            offset,
            &FragmentSemanticContext::default(),
            errors,
        )
    }

    /// Parse a main tier line with explicit semantic context.
    fn lower_main_tier_with_context<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        context: &FragmentSemanticContext,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<MainTier> {
        let ParseOutcome::Parsed(fragment_source) =
            talkbank_model::FragmentSource::admit(input, offset, errors)
        else {
            return ParseOutcome::rejected();
        };
        let adjusting_sink = fragment_source.error_sink(errors);
        self.lower_main_tier_input(input, &adjusting_sink)
            .and_then(|main| match context.interpret_main_tier(main) {
                Ok(main) => fragment_source.rebase_reporting(main, errors),
                Err(location) => {
                    report_context_dependent_main_tier_error(&adjusting_sink, input, location);
                    ParseOutcome::rejected()
                }
            })
    }

    /// Parse a single utterance with offset adjustment and streaming errors.
    fn lower_utterance<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<Utterance> {
        self.lower_utterance_with_context(
            input,
            offset,
            &FragmentSemanticContext::default(),
            errors,
        )
    }

    /// Parse a single utterance with explicit semantic context.
    fn lower_utterance_with_context<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        context: &FragmentSemanticContext,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<Utterance> {
        let ParseOutcome::Parsed(fragment_source) =
            talkbank_model::FragmentSource::admit(input, offset, errors)
        else {
            return ParseOutcome::rejected();
        };
        let adjusting_sink = fragment_source.error_sink(errors);
        self.lower_utterance_input(input, errors, &adjusting_sink)
            .and_then(|single| match single.interpret_omissions(context) {
                Ok(utterance) => fragment_source.rebase_reporting(utterance, errors),
                Err(location) => {
                    report_context_dependent_main_tier_error(&adjusting_sink, input, location);
                    ParseOutcome::rejected()
                }
            })
    }

    /// Parse a complete CHAT file with offset adjustment and streaming errors.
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
        let adjusting_sink = fragment_source.error_sink(errors);
        let chat = self.parse_chat_file_streaming(input, &adjusting_sink);
        fragment_source.rebase_reporting(chat, errors)
    }

    // =========================================================================
    // Headers
    // =========================================================================

    /// Parse any header line with offset adjustment and streaming errors.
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
        self.lower_header_input(input, &fragment_source.error_sink(errors))
            .and_then(|header| fragment_source.rebase_reporting(header, errors))
    }

    /// Parse an @ID header with offset adjustment and streaming errors.
    fn lower_id_header<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<IDHeader> {
        let ParseOutcome::Parsed(Header::ID(id)) = self.lower_header(input, offset, errors) else {
            return ParseOutcome::rejected();
        };
        ParseOutcome::parsed(id)
    }

    /// Parse a participant entry with offset adjustment and streaming errors.
    ///
    /// One wrapper: the caller's entry sits on a wrapper-supplied
    /// `@Participants:` line inside the post-preamble document, is lowered
    /// there and rebased once. (It used to hand its synthetic source to the
    /// public header API as if it were a document, which wrapped it again.)
    fn lower_participant_entry<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<ParticipantEntry> {
        use crate::parser::chat_file_parser::header_dispatch::{
            HeaderCoverage, POST_BEGIN_HEADER_INDEX, POST_BEGIN_PREFIX, POST_BEGIN_SUFFIX,
        };
        let ParseOutcome::Parsed(fragment_source) =
            talkbank_model::FragmentSource::admit(input, offset, errors)
        else {
            return ParseOutcome::rejected();
        };
        // The wrapper's header lowering does not see the caller's controls.
        talkbank_model::validation::report_control_characters(
            input,
            &fragment_source.error_sink(errors),
        );
        let ParseOutcome::Parsed(wrapper) = super::fragment::reported(
            super::fragment::WrappedFragment::new(
                &[POST_BEGIN_PREFIX, PARTICIPANTS_HEADER_PREFIX],
                fragment_source,
                POST_BEGIN_SUFFIX,
            ),
            errors,
        ) else {
            return ParseOutcome::rejected();
        };
        let ParseOutcome::Parsed(header) = self.lower_wrapped_header(
            &wrapper,
            POST_BEGIN_HEADER_INDEX,
            HeaderCoverage::LabelSupplied,
            errors,
        ) else {
            return ParseOutcome::rejected();
        };
        let entry = header.try_map(|header| {
            let Header::Participants { entries } = header else {
                return Err("Expected a participant entry");
            };
            SingleItem::admit(entries)
                .map(SingleItem::into_inner)
                .map_err(|_| "Expected exactly one participant entry")
        });
        match entry {
            Ok(entry) => match wrapper.rebase(entry) {
                Ok(entry) => ParseOutcome::parsed(entry),
                Err(failure) => {
                    errors.report_vec(failure.into_error_vec());
                    ParseOutcome::rejected()
                }
            },
            Err(message) => reject_item_shape(input, &fragment_source.error_sink(errors), message),
        }
    }

    // =========================================================================
    // Morphology Tiers
    // =========================================================================

    /// Parse a %mor tier line with offset adjustment and streaming errors.
    fn lower_mor_tier<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<MorTier> {
        wrapper_parse_tier::<MorTier>(self, input, offset, errors)
    }

    /// Parse a single MOR word with offset adjustment and streaming errors.
    fn lower_mor_word<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<MorWord> {
        wrapper_parse_tier::<MorWordFragment>(self, input, offset, errors)
    }

    // =========================================================================
    // Grammar Tiers
    // =========================================================================

    /// Parse a %gra tier line with offset adjustment and streaming errors.
    fn lower_gra_tier<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<GraTier> {
        wrapper_parse_tier::<GraTier>(self, input, offset, errors)
    }

    /// Parse a single grammatical relation with offset adjustment and streaming errors.
    fn lower_gra_relation<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<GrammaticalRelation> {
        wrapper_parse_tier::<GraRelationFragment>(self, input, offset, errors)
    }

    // =========================================================================
    // Phonology Tiers
    // =========================================================================

    /// Parse a %pho tier line with offset adjustment and streaming errors.
    fn lower_pho_tier<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<PhoTier> {
        wrapper_parse_tier::<PhoTier>(self, input, offset, errors)
    }

    /// Parse a single phonological word with offset adjustment and streaming errors.
    fn lower_pho_word<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<PhoWord> {
        wrapper_parse_tier::<PhoWordFragment>(self, input, offset, errors)
    }

    // =========================================================================
    // Other Tiers
    // =========================================================================

    /// Parse a %sin tier with offset adjustment and streaming errors.
    fn lower_sin_tier<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<SinTier> {
        wrapper_parse_tier::<SinTier>(self, input, offset, errors)
    }

    /// Parse a %act tier with offset adjustment and streaming errors.
    fn lower_act_tier<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<ActTier> {
        wrapper_parse_tier::<ActTier>(self, input, offset, errors)
    }

    /// Parse a %cod tier with offset adjustment and streaming errors.
    fn lower_cod_tier<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<CodTier> {
        wrapper_parse_tier::<CodTier>(self, input, offset, errors)
    }

    /// Parse a %com tier with offset adjustment and streaming errors.
    fn lower_com_tier<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<ComTier> {
        wrapper_parse_tier::<ComTier>(self, input, offset, errors)
    }

    /// Parse a %exp tier with offset adjustment and streaming errors.
    fn lower_exp_tier<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<ExpTier> {
        wrapper_parse_tier::<ExpTier>(self, input, offset, errors)
    }

    /// Parse a %add tier with offset adjustment and streaming errors.
    fn lower_add_tier<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<AddTier> {
        wrapper_parse_tier::<AddTier>(self, input, offset, errors)
    }

    /// Parse a %gpx tier with offset adjustment and streaming errors.
    fn lower_gpx_tier<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<GpxTier> {
        wrapper_parse_tier::<GpxTier>(self, input, offset, errors)
    }

    /// Parse a %int tier with offset adjustment and streaming errors.
    fn lower_int_tier<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<IntTier> {
        wrapper_parse_tier::<IntTier>(self, input, offset, errors)
    }

    /// Parse a %spa tier with offset adjustment and streaming errors.
    fn lower_spa_tier<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<SpaTier> {
        wrapper_parse_tier::<SpaTier>(self, input, offset, errors)
    }

    /// Parse a %sit tier with offset adjustment and streaming errors.
    fn lower_sit_tier<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<SitTier> {
        wrapper_parse_tier::<SitTier>(self, input, offset, errors)
    }

    /// Parse a %wor tier with offset adjustment and streaming errors.
    fn lower_wor_tier<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<WorTier> {
        wrapper_parse_tier::<WorTier>(self, input, offset, errors)
    }

    /// Parse any dependent tier line (including prefix) with offset adjustment and streaming errors.
    fn lower_dependent_tier<S: ErrorSink>(
        &self,
        input: &str,
        offset: usize,
        errors: &FragmentFindings<'_, S>,
    ) -> ParseOutcome<DependentTier> {
        wrapper_parse_generic_tier(self, input, offset, errors)
    }
}
