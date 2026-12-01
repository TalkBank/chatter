//! The shared CHAT parsing API, and the backend contract behind it.
//!
//! Two traits, one list. [`ParserBackend`] is what a parser backend
//! implements: one lowering per construct, each lowering a fragment into a
//! [`FragmentFindings`] sink it cannot construct. [`ChatParser`] is what
//! callers use: it is implemented once, here, for every backend, and each
//! of its fragment entry points runs the backend's lowering through
//! `FragmentFindings::admit`. So no backend can return a fragment whose
//! lowering reported an error as a parsed value: the admission refuses it,
//! and a backend has no other way to answer a caller. What the admission
//! judges is what the lowering reported: a lowering that recovered and
//! reported nothing would be admitted. That is a lowering defect, not a
//! policy; the fragment admission closes the one route it can see (a
//! wrapped whole-file parse holding a recovery it reported nowhere,
//! [`FragmentFindings::single_utterance`]), and the backend lowerings
//! report every diagnostic, warnings included, on success as on failure.
//!
//! Both traits are generated from the one list of entry points at the
//! bottom of this file, so a construct cannot be added to one and not the
//! other.

use crate::{
    ActTier, AddTier, CodTier, ComTier, DependentTier, ExpTier, FragmentFindings,
    FragmentSemanticContext, GpxTier, GraTier, GrammaticalRelation, Header, IDHeader, IntTier,
    MainTier, MorTier, MorWord, ParseOutcome, ParticipantEntry, PhoTier, PhoWord, SinTier, SitTier,
    SpaTier, Utterance, WorTier, Word,
};
use crate::{ErrorSink, LenientChatFile};

/// Generate [`ParserBackend`] and [`ChatParser`] from one list of fragment
/// entry points. Each entry names the public entry point, its context-taking
/// form, the backend lowering behind each, and the value type, after the
/// entry point's documentation.
macro_rules! fragment_entry_points {
    ($(
        $(#[doc = $doc:literal])*
        $parse:ident, $parse_with_context:ident
            => $lower:ident, $lower_with_context:ident: $value:ty;
    )*) => {
        /// What a CHAT parser backend implements: the whole-file parse and
        /// one lowering per fragment construct.
        ///
        /// Callers never call these; they use [`ChatParser`], which every
        /// backend implements through this trait. Each fragment lowering
        /// reports into a [`FragmentFindings`], which only the
        /// [`ChatParser`] admission makes, so a lowering never holds the
        /// caller's own sink and cannot answer the caller directly.
        ///
        /// A lowering:
        /// - returns [`ParseOutcome::Parsed`] if it produced a value, and
        ///   [`ParseOutcome::Rejected`] only if it could not;
        /// - reports every diagnostic into `errors` as it is discovered,
        ///   with spans already moved by `offset`, like the value's.
        ///
        /// Whether a value it produced reaches the caller is not its
        /// decision: one lowered past a reported error is refused.
        pub trait ParserBackend {
            /// What opens a whole-file parse of this backend
            /// ([`crate::ParseFindings::parse`]), the one route to parsed
            /// provenance. A backend makes it a type of its own crate with
            /// no public constructor, so code outside the backend cannot
            /// open a parse and finish tiers it assembled as parsed.
            type FunnelKey;

            /// Human-readable name of this backend.
            fn backend_name(&self) -> &'static str;

            /// Parse a complete CHAT file with streaming diagnostics. The
            /// model is read-only ([`LenientChatFile`]): it may hold
            /// recovered content, recorded on the model by the whole-file
            /// funnel ([`crate::ParseFindings::parse`]).
            fn lower_chat_file(
                &self,
                input: &str,
                offset: usize,
                errors: &impl ErrorSink,
            ) -> ParseOutcome<LenientChatFile>;

            $(
                #[doc = concat!("The lowering behind [`ChatParser::", stringify!($parse), "`].")]
                fn $lower<S: ErrorSink>(
                    &self,
                    input: &str,
                    offset: usize,
                    errors: &FragmentFindings<'_, S>,
                ) -> ParseOutcome<$value>;

                #[doc = concat!(
                    "The lowering behind [`ChatParser::", stringify!($parse_with_context),
                    "`]. A backend whose lowering of this construct has no ",
                    "context-dependent semantics keeps this default, which ignores the context."
                )]
                fn $lower_with_context<S: ErrorSink>(
                    &self,
                    input: &str,
                    offset: usize,
                    _context: &FragmentSemanticContext,
                    errors: &FragmentFindings<'_, S>,
                ) -> ParseOutcome<$value> {
                    self.$lower(input, offset, errors)
                }
            )*
        }

        /// Shared CHAT parsing API for parsing at any granularity.
        ///
        /// - **File level**: complete CHAT documents.
        /// - **Line level**: headers, utterances, main tiers, dependent tiers.
        /// - **Token level**: words, `%mor` words, `%gra` relations.
        /// - **Component level**: participants, `@ID` fields.
        ///
        /// Implemented for every [`ParserBackend`], and only that way: the
        /// blanket implementation below is the sole one, so a backend cannot
        /// replace an entry point with its own.
        ///
        /// # Offset parameter
        ///
        /// Every method takes an `offset`, added to every span of the
        /// returned value and of every diagnostic: `0` for standalone text,
        /// or the byte position where the text starts in a larger document.
        ///
        /// # Outcomes
        ///
        /// Diagnostics stream into `errors` as they are discovered. A
        /// fragment entry point returns [`ParseOutcome::Parsed`] only for a
        /// fragment whose parse reported no error; a fragment that needed
        /// recovery, or could not be read at all, is
        /// [`ParseOutcome::Rejected`], with the reason in `errors`. A
        /// recovered fragment has no model that could record its recovery,
        /// so it is never handed back as if it were clean. To inspect
        /// recovered content, parse the whole file: its read-only model
        /// ([`LenientChatFile`]) keeps the recovery records.
        pub trait ChatParser: ParserBackend {
            /// Human-readable name of this parser implementation.
            fn parser_name(&self) -> &'static str {
                self.backend_name()
            }

            /// Parse a complete CHAT file with streaming diagnostics. The
            /// model is read-only ([`LenientChatFile`]): it may hold
            /// recovered content.
            fn parse_chat_file(
                &self,
                input: &str,
                offset: usize,
                errors: &impl ErrorSink,
            ) -> ParseOutcome<LenientChatFile> {
                self.lower_chat_file(input, offset, errors)
            }

            $(
                $(#[doc = $doc])*
                fn $parse(
                    &self,
                    input: &str,
                    offset: usize,
                    errors: &impl ErrorSink,
                ) -> ParseOutcome<$value> {
                    FragmentFindings::admit(errors, |findings| self.$lower(input, offset, findings))
                }

                #[doc = concat!(
                    "[`Self::", stringify!($parse), "`] with explicit semantic context ",
                    "(the enclosing file's `@Options`)."
                )]
                fn $parse_with_context(
                    &self,
                    input: &str,
                    offset: usize,
                    context: &FragmentSemanticContext,
                    errors: &impl ErrorSink,
                ) -> ParseOutcome<$value> {
                    FragmentFindings::admit(errors, |findings| {
                        self.$lower_with_context(input, offset, context, findings)
                    })
                }
            )*
        }
    };
}

/// The one implementation of [`ChatParser`]: every entry point admits what
/// the backend lowered.
impl<P: ParserBackend + ?Sized> ChatParser for P {}

fragment_entry_points! {
    /// Parse any header line with streaming diagnostics.
    parse_header, parse_header_with_context
        => lower_header, lower_header_with_context: Header;
    /// Parse an `@ID` header with streaming diagnostics.
    parse_id_header, parse_id_header_with_context
        => lower_id_header, lower_id_header_with_context: IDHeader;
    /// Parse a participant entry (one entry of an `@Participants` header).
    parse_participant_entry, parse_participant_entry_with_context
        => lower_participant_entry, lower_participant_entry_with_context: ParticipantEntry;
    /// Parse a single utterance (main tier and dependent tiers) with
    /// streaming diagnostics. Inputs containing multiple utterances are
    /// rejected rather than truncated.
    ///
    /// A complete single-utterance document retains its own `@Options`;
    /// supplied context supplements those options, and bare fragments rely
    /// on the caller for semantics requiring file-level context.
    parse_utterance, parse_utterance_with_context
        => lower_utterance, lower_utterance_with_context: Utterance;
    /// Parse a main tier line (`*CHI: ...`) with streaming diagnostics.
    ///
    /// The complete input must be one main tier. Attached dependent tiers are
    /// refused rather than discarded; use `parse_utterance` to retain them.
    parse_main_tier, parse_main_tier_with_context
        => lower_main_tier, lower_main_tier_with_context: MainTier;
    /// Parse an individual word (main tier token) with streaming diagnostics.
    parse_word, parse_word_with_context
        => lower_word, lower_word_with_context: Word;
    /// Parse a `%mor` tier line with streaming diagnostics.
    parse_mor_tier, parse_mor_tier_with_context
        => lower_mor_tier, lower_mor_tier_with_context: MorTier;
    /// Parse a single MOR word with streaming diagnostics.
    parse_mor_word, parse_mor_word_with_context
        => lower_mor_word, lower_mor_word_with_context: MorWord;
    /// Parse a `%gra` tier line with streaming diagnostics.
    parse_gra_tier, parse_gra_tier_with_context
        => lower_gra_tier, lower_gra_tier_with_context: GraTier;
    /// Parse a single grammatical relation with streaming diagnostics.
    parse_gra_relation, parse_gra_relation_with_context
        => lower_gra_relation, lower_gra_relation_with_context: GrammaticalRelation;
    /// Parse a `%pho` tier line with streaming diagnostics.
    parse_pho_tier, parse_pho_tier_with_context
        => lower_pho_tier, lower_pho_tier_with_context: PhoTier;
    /// Parse a single phonological word with streaming diagnostics.
    parse_pho_word, parse_pho_word_with_context
        => lower_pho_word, lower_pho_word_with_context: PhoWord;
    /// Parse a `%sin` (gesture) tier line with streaming diagnostics.
    parse_sin_tier, parse_sin_tier_with_context
        => lower_sin_tier, lower_sin_tier_with_context: SinTier;
    /// Parse an `%act` (action) tier line with streaming diagnostics.
    parse_act_tier, parse_act_tier_with_context
        => lower_act_tier, lower_act_tier_with_context: ActTier;
    /// Parse a `%cod` (coding) tier line with streaming diagnostics.
    parse_cod_tier, parse_cod_tier_with_context
        => lower_cod_tier, lower_cod_tier_with_context: CodTier;
    /// Parse a `%com` (comment) tier line with streaming diagnostics.
    parse_com_tier, parse_com_tier_with_context
        => lower_com_tier, lower_com_tier_with_context: ComTier;
    /// Parse an `%exp` (explanation) tier line with streaming diagnostics.
    parse_exp_tier, parse_exp_tier_with_context
        => lower_exp_tier, lower_exp_tier_with_context: ExpTier;
    /// Parse an `%add` (addressee) tier line with streaming diagnostics.
    parse_add_tier, parse_add_tier_with_context
        => lower_add_tier, lower_add_tier_with_context: AddTier;
    /// Parse a `%gpx` (gestural/physical context) tier line with streaming
    /// diagnostics.
    parse_gpx_tier, parse_gpx_tier_with_context
        => lower_gpx_tier, lower_gpx_tier_with_context: GpxTier;
    /// Parse an `%int` (intonation) tier line with streaming diagnostics.
    parse_int_tier, parse_int_tier_with_context
        => lower_int_tier, lower_int_tier_with_context: IntTier;
    /// Parse a `%spa` (speech act) tier line with streaming diagnostics.
    parse_spa_tier, parse_spa_tier_with_context
        => lower_spa_tier, lower_spa_tier_with_context: SpaTier;
    /// Parse a `%sit` (situation) tier line with streaming diagnostics.
    parse_sit_tier, parse_sit_tier_with_context
        => lower_sit_tier, lower_sit_tier_with_context: SitTier;
    /// Parse a `%wor` (words) tier line with streaming diagnostics.
    parse_wor_tier, parse_wor_tier_with_context
        => lower_wor_tier, lower_wor_tier_with_context: WorTier;
    /// Parse any dependent tier line with streaming diagnostics.
    ///
    /// Unlike the specific tier parsers above (which expect content *without*
    /// the `%tier:` prefix), this method accepts the **complete** dependent
    /// tier line including the prefix and dispatches to the appropriate
    /// specific parser.
    parse_dependent_tier, parse_dependent_tier_with_context
        => lower_dependent_tier, lower_dependent_tier_with_context: DependentTier;
}
