#![deny(clippy::wildcard_enum_match_arm)]

//! Crate-internal entry points that lex caller-owned source into temporary
//! token storage, behind the public whole-file funnel and the `ChatParser`
//! fragment entry points.
//!
//! Chumsky parsers borrow tokens only during parsing. Parser-specific source
//! carriers borrow the original input; text tiers return shared `BulletContent`
//! directly. Token and recovery buffers are dropped when parsing returns.
//!
//! `parse_chat_file_to_model` also converts the AST into a fully owned model.

use crate::ast::*;
use talkbank_model::{DiagnosticLocation, ErrorSink, ParseError, ParseOutcome, Span};

use talkbank_model::validation::ControlAdmittedText;

use super::{dependent_tiers, file, headers, main_tier};

/// Caller input admitted against the shared control policy before lexing.
/// This proves only the shared control-character policy, not fragment grammar.
pub(crate) struct ControlCheckedFragment<'source>(ControlAdmittedText<'source>);

impl<'source> ControlCheckedFragment<'source> {
    pub(crate) fn admit_reporting(
        source: &'source str,
        errors: &impl ErrorSink,
    ) -> ParseOutcome<Self> {
        match ControlAdmittedText::admit(source, errors) {
            Ok(source) => ParseOutcome::Parsed(Self(source)),
            Err(_) => ParseOutcome::Rejected,
        }
    }

    fn lex(
        self,
        condition: crate::lexer::StartCondition,
        errors: &impl ErrorSink,
    ) -> ParseOutcome<super::LexedSource<'source>> {
        super::LexedSource::admit(self.0.text(), condition, errors)
    }

    /// Parse the lexical word required by `ChatParser`, excluding attached syntax.
    /// The rich-word API retains annotations in its native carrier.
    /// A lexer failure is reported into `errors` as a tool failure.
    pub(crate) fn parse_standalone_word(
        self,
        errors: &impl ErrorSink,
    ) -> Option<talkbank_model::Word> {
        use chumsky::Parser as _;
        let lexed = self
            .lex(crate::lexer::COND_MAIN_CONTENT, errors)
            .into_option()?;
        main_tier::standalone_word(lexed.source_text())
            .parse(lexed.tokens())
            .into_result()
            .ok()
    }

    /// Lower the control-admitted PHO body. A lexer failure is reported
    /// into `errors` as the tool failure it is, so the fragment's refusal
    /// adds no input finding after it.
    pub(crate) fn parse_pho_body(
        self,
        errors: &impl ErrorSink,
    ) -> ParseOutcome<talkbank_model::PhoTier> {
        use chumsky::Parser as _;
        let ParseOutcome::Parsed(lexed) = self.lex(crate::lexer::COND_PHO_CONTENT, errors) else {
            return ParseOutcome::Rejected;
        };
        let extent = lexed.source_text().whole();
        match dependent_tiers::pho_tier_parser(extent, lexed.source_text())
            .parse(lexed.tokens())
            .into_result()
        {
            Ok(tier) => ParseOutcome::parsed(tier),
            Err(_) => ParseOutcome::rejected(),
        }
    }

    /// Lower the control-admitted SIN body, reporting a lexer failure into
    /// `errors` as a tool failure (see [`Self::parse_pho_body`]).
    pub(crate) fn parse_sin_body(
        self,
        errors: &impl ErrorSink,
    ) -> ParseOutcome<talkbank_model::SinTier> {
        use chumsky::Parser as _;
        let ParseOutcome::Parsed(lexed) = self.lex(crate::lexer::COND_SIN_CONTENT, errors) else {
            return ParseOutcome::Rejected;
        };
        let extent = lexed.source_text().whole();
        match dependent_tiers::sin_tier_parser(extent)
            .parse(lexed.tokens())
            .into_result()
        {
            Ok(tier) => ParseOutcome::parsed(tier),
            Err(_) => ParseOutcome::rejected(),
        }
    }
}

// ═══════════════════════════════════════════════════════════════
// Owned-result entry point (for batch processing / ChatParser trait)
// ═══════════════════════════════════════════════════════════════

/// Parse a complete CHAT file to an owned model.
///
/// Lex → parse → convert. The intermediate AST borrows from the caller's input;
/// the returned model is fully owned (all `String`s, no borrows).
pub fn parse_chat_file_to_model(
    input: &str,
    errors: &impl ErrorSink,
) -> ParseOutcome<talkbank_model::LenientChatFile> {
    // Every error this parse reports is kept with where it stands, so the
    // model records a recovery for each one (see `ReportedParseErrors`).
    talkbank_model::ParseFindings::parse::<crate::Re2cParser, _>(
        crate::chat_parser_impl::Re2cFunnelKey::new(),
        errors,
        |findings| {
            parse_chat_file_recorded(input, findings)
                .map(|ast| crate::convert::chat_file_to_model(ast, findings))
        },
    )
}

/// [`parse_chat_file_streaming`] inside a whole-file parse: the sink is the
/// parse's `ParseFindings`, by type, so the lexer and parser cannot be handed
/// the caller's outer sink there.
fn parse_chat_file_recorded<'a, S: ErrorSink + ?Sized>(
    input: &'a str,
    findings: &talkbank_model::ParseFindings<'_, S>,
) -> ParseOutcome<ChatFile<'a>> {
    parse_chat_file_streaming(input, findings)
}

// ═══════════════════════════════════════════════════════════════
// AST-returning entry points (for tests and direct AST inspection)
// ═══════════════════════════════════════════════════════════════

/// One main tier parsed from a caller's line, with what model conversion
/// needs beside the AST: the located tier and the source its slices point
/// into, already admitted as the text the converter locates against.
#[cfg(test)]
pub(crate) struct ParsedMainTierLine<'a> {
    /// The parsed tier with the line machine's locations for it.
    pub(crate) main_tier: crate::ast::LocatedMainTier<'a>,
}

#[cfg(test)]
impl<'a> ParsedMainTierLine<'a> {
    /// The original source owned by the located tier, never a replacement input.
    #[must_use]
    pub(crate) fn source(&self) -> crate::source_text::SourceText<'a> {
        self.main_tier.source()
    }
}

/// Parse a main tier and return it located, with its source.
///
/// `None` when the grammar refuses the line. The line machine then places
/// the line it accepted; that cannot fail for a line the grammar accepted,
/// since both read the same unfiltered token stream here.
#[cfg(test)]
#[must_use]
pub(crate) fn parse_main_tier_with_source(input: &str) -> Option<ParsedMainTierLine<'_>> {
    use chumsky::Parser as _;
    let lexed = ControlCheckedFragment::admit_reporting(input, &talkbank_model::NullErrorSink)
        .into_option()?
        .lex(crate::lexer::COND_INITIAL, &talkbank_model::NullErrorSink)
        .into_option()?;
    let region = lexed.whole_region()?;
    let source = region.source_text();
    let tier = main_tier::main_tier_parser(source)
        .parse(region.tokens())
        .into_result()
        .ok()?;
    let locations = region.main_tier_locations()?;
    Some(ParsedMainTierLine {
        main_tier: crate::ast::LocatedMainTier::new(tier, locations, region.source_slice()),
    })
}

/// Parse a @Participants header content (after `@Participants:\t`).
pub(crate) fn parse_participants_header(
    input: &str,
    errors: &impl ErrorSink,
) -> ParseOutcome<talkbank_model::model::ParticipantEntries> {
    talkbank_model::validation::report_control_characters(input, errors);
    super::LexedSource::admit(input, crate::lexer::COND_PARTICIPANTS_CONTENT, errors)
        .map(|lexed| headers::parse_participants_tokens(lexed.located(), errors))
}

/// Parse a shared MOR word with diagnostics in caller-input coordinates.
pub(crate) fn parse_mor_word_with_errors(
    input: &str,
    errors: &impl ErrorSink,
) -> ParseOutcome<talkbank_model::MorWord> {
    use chumsky::Parser as _;
    let ParseOutcome::Parsed(checked) = ControlCheckedFragment::admit_reporting(input, errors)
    else {
        return ParseOutcome::Rejected;
    };
    let ParseOutcome::Parsed(lexed) = checked.lex(crate::lexer::COND_MOR_CONTENT, errors) else {
        return ParseOutcome::Rejected;
    };
    let parsed = dependent_tiers::mor_word_parser(lexed.source_text(), errors)
        .parse(lexed.tokens())
        .into_result();
    admit_mor_fragment(input, parsed, errors)
}

/// Parse one shared relation, retaining diagnostics in caller-input coordinates.
pub(crate) fn parse_gra_relation_with_errors(
    input: &str,
    errors: &impl ErrorSink,
) -> ParseOutcome<talkbank_model::GrammaticalRelation> {
    use chumsky::Parser as _;
    lex_gra_fragment(input, errors).and_then(|lexed| {
        let source = lexed.source_text();
        let parsed = dependent_tiers::gra_relation_fragment(source, errors)
            .parse(lexed.tokens())
            .into_result();
        complete_gra_fragment(
            parsed,
            source.whole(),
            "Expected exactly one GRA relation",
            errors,
        )
    })
}

/// Parse text-tier content with inline-bullet diagnostics in source coordinates.
/// Grammar refusal is `Rejected`, never a successful empty-content fallback.
pub(crate) fn parse_text_tier_with_errors(
    input: &str,
    errors: &impl ErrorSink,
) -> ParseOutcome<talkbank_model::BulletContent> {
    parse_text_tier_in_condition(input, crate::lexer::COND_TIER_CONTENT, errors)
}

/// Comment fragments share the file comment grammar, including pictures.
pub(crate) fn parse_com_tier_with_errors(
    input: &str,
    errors: &impl ErrorSink,
) -> ParseOutcome<talkbank_model::BulletContent> {
    parse_text_tier_in_condition(input, crate::lexer::COND_COM_CONTENT, errors)
}

fn parse_text_tier_in_condition(
    input: &str,
    condition: crate::lexer::StartCondition,
    errors: &impl ErrorSink,
) -> ParseOutcome<talkbank_model::BulletContent> {
    use chumsky::Parser as _;
    // Every finding reaches `errors`; content lowered past a lexical or
    // bullet error is still returned, and the fragment admission around the
    // lowering refuses it.
    talkbank_model::validation::report_control_characters(input, errors);
    let ParseOutcome::Parsed(lexed) = super::LexedSource::admit(input, condition, errors) else {
        return ParseOutcome::Rejected;
    };
    let ParseOutcome::Parsed(tokens) =
        dependent_tiers::DiagnosedTextTierTokens::admit(lexed.whole_tokens(), errors)
    else {
        return ParseOutcome::Rejected;
    };
    let source = tokens.source_text();
    let whole_input_error = |message: String| {
        ParseError::new(
            talkbank_model::ErrorCode::UnparsableContent,
            DiagnosticLocation::from_offsets(0, input.len()),
            talkbank_model::ErrorContext::new(
                input,
                talkbank_model::Span::new(0, input.len()),
                "text-tier body",
            ),
            message,
        )
    };
    let Ok(body) = dependent_tiers::text_tier_parser()
        .parse(tokens.tokens())
        .into_result()
    else {
        errors.report(whole_input_error(
            "Native text-tier grammar cannot consume the complete caller input".to_owned(),
        ));
        return ParseOutcome::Rejected;
    };
    match crate::convert::tokens_to_bullet_content(body, source) {
        Ok(content) => ParseOutcome::Parsed(content),
        Err(error) => {
            errors.report(whole_input_error(format!(
                "Native text-tier content refused: {error}"
            )));
            ParseOutcome::Rejected
        }
    }
}

/// Admit one original dependent-tier line through the existing native dispatch,
/// without constructing a synthetic main tier or document around it.
pub(crate) fn parse_dependent_fragment<'a>(
    input: &'a str,
    errors: &impl ErrorSink,
) -> Option<DependentTierEntryParsed<'a>> {
    let lexed = lex_file_source(input, errors).into_option()?;
    // The same token-level findings a whole file gets (a bullet time's
    // leading zero, E748, among them): without them a dependent-tier
    // fragment accepted what its whole file rejects.
    file::report_lexical_findings(&lexed, errors);
    let mut cursor = lexed.cursor();
    let mut tiers = file::parse_dependent_tiers(&mut cursor, errors).into_iter();
    match (tiers.next(), tiers.next()) {
        (Some(tier), None) if cursor.is_finished() => Some(tier),
        _ => None,
    }
}

/// Parse a complete CHAT file with streaming error reporting (AST, borrows).
/// Crate-private: the AST is reached from outside only through the funnel.
pub(crate) fn parse_chat_file_streaming<'a>(
    input: &'a str,
    errors: &impl ErrorSink,
) -> ParseOutcome<ChatFile<'a>> {
    lex_file_source(input, errors).map(|lexed| file::parse_file_with_errors(&lexed, errors))
}

/// File and header-fragment admission share source-level diagnostics and one lexer run.
pub(super) fn lex_file_source<'a>(
    input: &'a str,
    errors: &impl ErrorSink,
) -> ParseOutcome<super::LexedSource<'a>> {
    talkbank_model::validation::report_control_characters(input, errors);
    report_header_colon_without_tab(input, errors);
    super::LexedSource::admit(input, crate::lexer::COND_INITIAL, errors)
}

/// Report E303 at the source boundary before lexing malformed headers.
///
/// The re2c lexer dispatches valid headers from their complete `@Name:\t`
/// prefix. A colon followed by anything else cannot enter a header-content
/// condition, so preserving the invalid separator as ordinary tokens loses
/// the fact that this was a header separator. Inspecting the physical header
/// line here keeps that provenance available to the diagnostic sink.
fn report_header_colon_without_tab(input: &str, errors: &impl ErrorSink) {
    for physical_line in crate::source_text::SourceText::new(input).physical_lines() {
        let line = physical_line.text();
        let Some(header) = line.strip_prefix('@') else {
            continue;
        };
        let Some(colon_in_header) = header.find(':') else {
            continue;
        };
        let name = &header[..colon_in_header];
        if name.is_empty()
            || !name
                .chars()
                .all(|character| character.is_ascii_alphabetic() || character == ' ')
        {
            continue;
        }

        let after_colon = &header[colon_in_header + 1..];
        if name == "Page"
            || (["Languages", "Date", "Media"].contains(&name)
                && after_colon
                    .bytes()
                    .all(|byte| byte == b'\t' || byte == b' '))
        {
            continue;
        }
        if after_colon.starts_with('\t') {
            continue;
        }
        let found = match after_colon.chars().next() {
            None => "Nothing".to_owned(),
            Some(' ') => "A space".to_owned(),
            Some(character) => format!("'{character}'"),
        };
        errors.report(
            ParseError::new(
                talkbank_model::errors::codes::ErrorCode::SyntaxError,
                DiagnosticLocation::new(physical_line.span()),
                None,
                format!("{found} after the header colon; CHAT requires a single TAB"),
            )
            .with_suggestion("Put exactly one TAB between the header's ':' and its value"),
        );
    }
}

/// Parse a shared MOR tier with diagnostics in caller-input coordinates.
pub(crate) fn parse_mor_tier_with_errors(
    input: &str,
    errors: &impl ErrorSink,
) -> ParseOutcome<talkbank_model::MorTier> {
    let ParseOutcome::Parsed(checked) = ControlCheckedFragment::admit_reporting(input, errors)
    else {
        return ParseOutcome::Rejected;
    };
    let ParseOutcome::Parsed(lexed) = checked.lex(crate::lexer::COND_MOR_CONTENT, errors) else {
        return ParseOutcome::Rejected;
    };
    // The file parser's reader, so a fragment's unreadable items are named
    // as they are in a file; the body's own E316 is over the whole input.
    match super::mor_body::read_mor_body(
        &lexed.whole_tokens(),
        lexed.source_text().whole().into(),
        errors,
    ) {
        super::mor_body::MorBody::Parsed(tier) => ParseOutcome::Parsed(tier),
        super::mor_body::MorBody::Rejected => ParseOutcome::Rejected,
        // The model's one E305, as Tree-sitter reports the same body.
        super::mor_body::MorBody::Unterminated(body) => {
            errors.report(talkbank_model::unterminated_mor_body(body));
            ParseOutcome::Rejected
        }
        super::mor_body::MorBody::UnreadableBody => {
            report_unconsumed_mor_fragment(input, errors);
            ParseOutcome::Rejected
        }
    }
}

/// A fragment the MOR grammar consumed keeps its own outcome (a refused word
/// was reported where it was refused); one it could not consume is refused
/// here, over the whole caller input.
fn admit_mor_fragment<T, E>(
    input: &str,
    parsed: Result<ParseOutcome<T>, E>,
    errors: &impl ErrorSink,
) -> ParseOutcome<T> {
    match parsed {
        Ok(outcome) => outcome,
        Err(_) => {
            report_unconsumed_mor_fragment(input, errors);
            ParseOutcome::rejected()
        }
    }
}

/// The E316 for a MOR fragment the grammar could not consume, over the
/// whole caller input.
fn report_unconsumed_mor_fragment(input: &str, errors: &impl ErrorSink) {
    errors.report(ParseError::new(
        talkbank_model::ErrorCode::UnparsableContent,
        DiagnosticLocation::from_offsets(0, input.len()),
        talkbank_model::ErrorContext::new(input, Span::new(0, input.len()), "MOR fragment"),
        "Native MOR grammar cannot consume the complete caller input",
    ));
}

/// Parse a shared GRA tier, reporting numeric errors before rejecting construction.
pub(crate) fn parse_gra_tier_with_errors(
    input: &str,
    errors: &impl ErrorSink,
) -> ParseOutcome<talkbank_model::GraTier> {
    use chumsky::Parser as _;
    lex_gra_fragment(input, errors).and_then(|lexed| {
        let source = lexed.source_text();
        let parsed = dependent_tiers::gra_tier_parser(source, source.whole(), errors)
            .parse(lexed.tokens())
            .into_result();
        complete_gra_fragment(
            parsed,
            source.whole(),
            "Failed to parse nonempty GRA tier",
            errors,
        )
    })
}

fn lex_gra_fragment<'source>(
    input: &'source str,
    errors: &impl ErrorSink,
) -> ParseOutcome<super::LexedSource<'source>> {
    ControlCheckedFragment::admit_reporting(input, errors)
        .and_then(|checked| checked.lex(crate::lexer::COND_GRA_CONTENT, errors))
}

fn complete_gra_fragment<T, E>(
    parsed: Result<ParseOutcome<T>, E>,
    extent: Span,
    message: &'static str,
    errors: &impl ErrorSink,
) -> ParseOutcome<T> {
    match parsed {
        Ok(outcome) => outcome,
        Err(_) => {
            errors.report(ParseError::at_span(
                talkbank_model::ErrorCode::ParseFailed,
                extent,
                message,
            ));
            ParseOutcome::Rejected
        }
    }
}

#[cfg(test)]
mod tests {
    use super::parse_chat_file_streaming;
    use crate::Re2cParser;
    use talkbank_model::{ChatParser, ErrorCollector, NullErrorSink};

    /// Guards: Every native fragment entry refuses embedded NUL and hidden trailing input.
    /// Kind: boundary
    /// Not a type: `ControlCheckedFragment` is the only route into native fragment parsing after
    ///   shared raw-control admission. Five legal compiled reference fragments become NUL-suffixed
    ///   and NUL-separated raw byte witnesses.
    /// State: none
    /// Concurrency: none
    #[test]
    fn fragment_helpers_refuse_embedded_end_of_input() -> Result<(), Box<dyn std::error::Error>> {
        let reference = include_str!("../../../../corpus/reference/tiers/pho.cha");
        let signs = include_str!("../../../../corpus/reference/tiers/sin.cha");
        let body = |source: &'static str,
                    prefix: &str|
         -> Result<&'static str, Box<dyn std::error::Error>> {
            Ok(source
                .lines()
                .find_map(|line| line.strip_prefix(prefix))
                .ok_or("expected a reference line with the prefix")?)
        };
        let mut accepted = Vec::new();
        for (name, input, parse) in [
            (
                "located main tier",
                reference
                    .lines()
                    .find(|line| line.starts_with('*'))
                    .ok_or("expected a reference main tier line")?,
                (|s| super::parse_main_tier_with_source(s).is_some()) as fn(&str) -> bool,
            ),
            (
                "pho",
                body(reference, "%pho:\t")?,
                (|s| {
                    matches!(
                        Re2cParser.parse_pho_tier(s, 0, &NullErrorSink),
                        talkbank_model::ParseOutcome::Parsed(_)
                    )
                }) as fn(&str) -> bool,
            ),
            (
                "sin",
                body(signs, "%sin:\t")?,
                (|s| {
                    matches!(
                        Re2cParser.parse_sin_tier(s, 0, &NullErrorSink),
                        talkbank_model::ParseOutcome::Parsed(_)
                    )
                }) as fn(&str) -> bool,
            ),
            (
                "id",
                body(reference, "@ID:\t")?,
                (|s| {
                    Re2cParser
                        .parse_id_header(&format!("@ID:\t{s}"), 0, &NullErrorSink)
                        .into_option()
                        .is_some()
                }) as fn(&str) -> bool,
            ),
            (
                "word",
                body(reference, "*CHI:\t")?
                    .split_whitespace()
                    .next()
                    .ok_or("expected a word on the reference utterance")?,
                (|s| {
                    Re2cParser
                        .parse_word(s, 0, &NullErrorSink)
                        .into_option()
                        .is_some()
                }) as fn(&str) -> bool,
            ),
        ] {
            assert!(parse(input), "legal reference {name}: {input:?}");
            for malformed in [format!("{input}\0"), format!("{input}\0{input}")] {
                if parse(&malformed) {
                    accepted.push((name, malformed));
                }
            }
        }
        assert!(
            accepted.is_empty(),
            "silently accepted hidden input: {accepted:?}"
        );
        Ok(())
    }

    fn diagnostic_codes(input: &str) -> Vec<String> {
        let errors = ErrorCollector::new();
        let _file = parse_chat_file_streaming(input, &errors);
        errors
            .to_vec()
            .into_iter()
            .map(|error| error.code.to_string())
            .collect()
    }

    /// Guards: Malformed supported header separators each produce one E303.
    /// Kind: boundary
    /// Not a type: `ControlCheckedFragment` is the only route into native fragment parsing after
    ///   shared raw-control admission. Situation and Comment space absent-tab and absent-content
    ///   spellings exercise native header lexing.
    /// State: none
    /// Concurrency: none
    #[test]
    fn malformed_header_separators_report_e303() {
        for header in ["@Situation: at home", "@Comment:note", "@Comment:"] {
            let input = format!("@UTF8\n@Begin\n{header}\n*CHI:\thello .\n@End\n");
            let codes = diagnostic_codes(&input);
            assert_eq!(
                codes.iter().filter(|code| code.as_str() == "E303").count(),
                1,
                "{header}: {codes:?}"
            );
        }
    }

    /// Guards: Unrelated or supported colon forms avoid the header-separator diagnostic.
    /// Kind: boundary
    /// Not a type: `ControlCheckedFragment` is the only route into native fragment parsing after
    ///   shared raw-control admission. Seven exact source spellings distinguish recognized
    ///   malformed headers from other grammar or empty-value cases.
    /// State: none
    /// Concurrency: none
    #[test]
    fn valid_or_non_header_colons_do_not_report_e303() {
        for header in [
            "@Situation:\tat home",
            "@Begin",
            "@ID|x:",
            "@Languages:",
            "@Date: ",
            "@Media:\t",
            "@Page: 1",
        ] {
            let codes = diagnostic_codes(header);
            assert!(
                codes.iter().all(|code| code != "E303"),
                "{header}: {codes:?}"
            );
        }
    }
}
