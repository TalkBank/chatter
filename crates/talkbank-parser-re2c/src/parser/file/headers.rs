//! Content-header admission retains the exact lexer prefix and separator, and
//! lowers the line to the shared model once.
//!
//! The lexer's rule names the header ([`HeaderPrefixFamily`], whose known
//! headers map once to the model's kind through [`HeaderRoute::of`]) and
//! carries the colon and tab it matched: required for every rule that
//! matched them, optional only for the gem markers. Each maps to the model's
//! written separator once, totally, at the lexical boundary
//! ([`crate::lexical`]), when the line's kind is decided. The content's text, the
//! exact source bytes after the separator, is classified once by the model's
//! one emptiness decision ([`HeaderContent::classify`]), with no allocation:
//! the content tokens tile the source contiguously (every lexer rule starts
//! where the previous one ended), so the text is the source slice they
//! cover. Malformed content (a token the lexer marked) is refused before
//! anything else, blank or not, exactly as tree-sitter refuses a body with a
//! recovery node in it; otherwise blank content is the empty state, and
//! content builds the header through the model's own constructors for the
//! kind.

mod route;

use crate::ast::LocatedHeader;
use crate::lexical;
use crate::token::{
    HeaderPrefixFamily, HeaderPrefixToken, LexedHeader, SeparatedPrefixToken, Token,
};
use chumsky::Parser as _;
use route::{Declaration, HeaderRoute};
use talkbank_model::model::{
    BlankContent, ChatOptionFlags, CommentContent, GemKind, Header, HeaderContent, HeaderText,
    ParticipantGap, PlainKind, QualifiedKind, RecoveryText, SpeakerCode, StructuredKind, TextKind,
    WrittenSeparator,
};
use talkbank_model::{ErrorCode, ErrorSink};

/// Only the four content-header prefix variants can enter this line parser.
/// Each carries the lexer-issued separator; no unrelated token can supply one.
pub(super) enum ContentHeaderPrefix<'a> {
    Named(HeaderPrefixToken<'a>),
    BirthOf(SeparatedPrefixToken<'a>),
    BirthplaceOf(SeparatedPrefixToken<'a>),
    L1Of(SeparatedPrefixToken<'a>),
}

/// What a content header line is to the model, decided once from its prefix,
/// with the separator evidence each kind can have: a text, structured or
/// qualified header's rule always matched its colon and tab, so only a gem
/// can be without one.
enum LineKind<'a> {
    /// A header whose whole content is one text or scalar value.
    Text(TextKind, WrittenSeparator),
    /// A header whose content has its own grammar.
    Structured(StructuredKind, WrittenSeparator),
    /// A gem marker, with its colon and tab or bare.
    Gem(GemKind, Option<WrittenSeparator>),
    /// A participant-qualified header, the participant it names and whether
    /// whitespace separated the two.
    Qualified(QualifiedKind, &'a str, WrittenSeparator, ParticipantGap),
    /// A declaration with its own admission state.
    Declaration(Declaration),
    /// A header name the model does not carry.
    Unsupported,
}

/// What a continuation line right after a header's separator is.
///
/// Mirrors the grammar's split of separators: a header whose content is a
/// value with its own grammar uses `value_header_sep`, which takes the
/// continuation as extra whitespace before the value, while a free-text
/// header's content (`free_text`) begins with the continuation and keeps it.
enum LeadingContinuation {
    /// Whitespace before the value: skipped, so the value is read as if it
    /// were written on the header's own line.
    BeforeValue,
    /// Part of the free text the header holds.
    InContent,
}

impl LineKind<'_> {
    /// The one decision of what a leading continuation is, per kind. Each
    /// kind is named, so a new one must be placed here before it compiles.
    const fn leading_continuation(&self) -> LeadingContinuation {
        use LeadingContinuation::{BeforeValue, InContent};
        match self {
            Self::Declaration(
                Declaration::Id | Declaration::Languages | Declaration::Participants,
            ) => BeforeValue,
            Self::Structured(kind, _) => match kind {
                StructuredKind::Options
                | StructuredKind::Media
                | StructuredKind::Types
                | StructuredKind::Page => BeforeValue,
                StructuredKind::Comment => InContent,
            },
            Self::Text(kind, _) => match kind {
                TextKind::Date
                | TextKind::TimeDuration
                | TextKind::TimeStart
                | TextKind::Number
                | TextKind::RecordingQuality
                | TextKind::Transcription => BeforeValue,
                TextKind::Pid
                | TextKind::Situation
                | TextKind::TapeLocation
                | TextKind::Location
                | TextKind::RoomLayout
                | TextKind::Transcriber
                | TextKind::Warning
                | TextKind::Activities
                | TextKind::Bck
                | TextKind::Videos
                | TextKind::T
                | TextKind::Font
                | TextKind::Window
                | TextKind::ColorWords => InContent,
            },
            Self::Qualified(kind, ..) => match kind {
                QualifiedKind::Birth | QualifiedKind::L1Of => BeforeValue,
                QualifiedKind::Birthplace => InContent,
            },
            Self::Gem(..) | Self::Unsupported => InContent,
        }
    }
}

/// A content line, its source regions admitted once by the lexer owner.
struct Line<'r, 'a> {
    /// The content tokens after the separator, before the line ending.
    content: crate::parser::located::LocatedTokens<'r, 'a>,
    /// The content's exact source text (empty when there are no tokens).
    text: &'a str,
    /// The header from its prefix through its content.
    header_content: crate::parser::located::NonEmptyRegion<'r, 'a>,
    /// The whole header line, including its ending.
    header_line: crate::parser::located::NonEmptyRegion<'r, 'a>,
    /// The original source, for placing comment bullets.
    source: crate::source_text::SourceText<'a>,
}

impl Line<'_, '_> {
    /// Whether the lexer marked any content token malformed.
    fn malformed(&self) -> bool {
        self.content
            .tokens()
            .iter()
            .any(|token| token.error_context().is_some())
    }

    /// Report malformed content (E316) and keep the header's source as an
    /// unknown header with `reason`.
    fn refuse(&self, reason: &str, errors: &impl ErrorSink) -> Header {
        self.header_content
            .report_error(ErrorCode::UnparsableContent, reason, errors);
        self.unknown(Some(reason))
    }

    /// The header's source, kept as an unknown header.
    fn unknown(&self, reason: Option<&str>) -> Header {
        Header::Unknown {
            text: RecoveryText::observed(self.header_content.source_slice().text()),
            parse_reason: reason.map(str::to_owned),
            suggested_fix: None,
        }
    }
}

/// The reason recorded when content is malformed.
const MALFORMED: &str = talkbank_model::model::MALFORMED_HEADER_CONTENT;

impl<'a> ContentHeaderPrefix<'a> {
    /// The line's kind, decided once per line: the lexer's header family,
    /// gem marker, colon and tab, and label gap mapped to the model's.
    fn line_kind(&self) -> LineKind<'a> {
        let qualified = |kind, prefix: &SeparatedPrefixToken<'a>| {
            LineKind::Qualified(
                kind,
                prefix.text(),
                lexical::written_separator(prefix.colon_tab()),
                lexical::participant_gap(prefix.label_gap()),
            )
        };
        match self {
            Self::Named(prefix) => match prefix.family() {
                HeaderPrefixFamily::Separated(header, colon_tab) => {
                    LineKind::separated(header, lexical::written_separator(colon_tab))
                }
                HeaderPrefixFamily::Gem(marker, colon_tab) => LineKind::Gem(
                    lexical::gem_kind(marker),
                    colon_tab.map(lexical::written_separator),
                ),
                HeaderPrefixFamily::Unknown => LineKind::Unsupported,
            },
            Self::BirthOf(prefix) => qualified(QualifiedKind::Birth, prefix),
            Self::BirthplaceOf(prefix) => qualified(QualifiedKind::Birthplace, prefix),
            Self::L1Of(prefix) => qualified(QualifiedKind::L1Of, prefix),
        }
    }

    pub(super) fn parse_line(
        self,
        cursor: &mut super::super::TokenCursor<'_, 'a>,
        errors: &impl ErrorSink,
    ) -> Result<LocatedHeader<'a>, super::super::located::ReportedRegionFailure> {
        let kind = self.line_kind();
        let lexed = cursor.owner();
        let header_start = cursor.position();
        cursor.advance();
        // A separator the lexer issued as its own token is consumed here.
        if let Some(Token::HeaderSep(_)) = cursor.peek().map(|next| next.token()) {
            cursor.advance();
        }
        // A value may begin on a continuation line; that continuation is
        // whitespace before the value, never part of it.
        if let LeadingContinuation::BeforeValue = kind.leading_continuation()
            && let Some(Token::Continuation(_)) = cursor.peek().map(|next| next.token())
        {
            cursor.advance();
        }
        let content_start = cursor.position();
        cursor.skip_to_newline();
        let content_end = cursor.position();
        let content = lexed.admit_tokens(content_start..content_end, errors)?;
        let text = lexed
            .optional_region(content_start..content_end, errors)?
            .map_or("", |region| region.source_slice().text());
        let header_content = lexed.admit_region(header_start..content_end, errors)?;
        let _ = cursor.take_newline();
        let header_line = lexed.admit_region(header_start..cursor.position(), errors)?;
        let line = Line {
            content,
            text,
            header_content,
            header_line,
            source: lexed.source_text(),
        };
        let header = kind.lower(&line, errors);
        Ok(line.header_line.locate_header(header))
    }
}

impl<'a> LineKind<'a> {
    /// The model meaning of a known header written with its separator.
    const fn separated(header: LexedHeader, separator: WrittenSeparator) -> Self {
        match HeaderRoute::of(header) {
            HeaderRoute::Text(kind) => Self::Text(kind, separator),
            HeaderRoute::Structured(kind) => Self::Structured(kind, separator),
            HeaderRoute::Declaration(declaration) => Self::Declaration(declaration),
            HeaderRoute::Unsupported => Self::Unsupported,
        }
    }

    /// The one lowering: the line's kind, then malformed content refused,
    /// then the one emptiness decision, then the kind's own constructor.
    ///
    /// Malformed content is refused before any reader sees it, for every
    /// kind that has content, structured ones included: a reader given the
    /// tokens around a malformed one could build a header from part of the
    /// line, and tree-sitter refuses a body with an ERROR node in or beside
    /// it the same way, so both keep the line as an unknown header with the
    /// same reason.
    fn lower(self, line: &Line<'_, 'a>, errors: &impl ErrorSink) -> Header {
        let content = HeaderContent::classify(line.text);
        match self {
            LineKind::Declaration(declaration) => lower_declaration(declaration, line, errors),
            LineKind::Text(..)
            | LineKind::Structured(..)
            | LineKind::Gem(..)
            | LineKind::Qualified(..)
            | LineKind::Unsupported
                if line.malformed() =>
            {
                line.refuse(MALFORMED, errors)
            }
            LineKind::Unsupported => line.unknown(None),
            LineKind::Structured(kind, separator) => match content {
                HeaderContent::Blank => PlainKind::Structured(kind).empty(separator),
                HeaderContent::Text(text) => lower_structured(kind, text, line, errors),
            },
            LineKind::Text(kind, separator) => match content {
                HeaderContent::Blank => PlainKind::Text(kind).empty(separator),
                HeaderContent::Text(text) => kind.header(text),
            },
            LineKind::Gem(gem, separator) => match (content, separator) {
                (HeaderContent::Blank, Some(separator)) => PlainKind::Gem(gem).empty(separator),
                // No colon at all: the gem's legal bare form.
                (HeaderContent::Blank, None) => gem.bare(),
                (HeaderContent::Text(text), Some(_)) => gem.labelled(text),
                // A bare gem marker carries no content; content after one is
                // malformed.
                (HeaderContent::Text(_), None) => line.refuse(MALFORMED, errors),
            },
            LineKind::Qualified(kind, participant, separator, gap) => match content {
                HeaderContent::Blank => {
                    kind.empty(SpeakerCode::new(participant), gap, separator, errors)
                }
                HeaderContent::Text(text) => {
                    kind.header(SpeakerCode::new(participant), gap, text, errors)
                }
            },
        }
    }
}

/// A structured header with content, read by its own grammar. No content
/// token is malformed: [`LineKind::lower`] refused that line first.
fn lower_structured(
    kind: StructuredKind,
    text: HeaderText<'_>,
    line: &Line<'_, '_>,
    errors: &impl ErrorSink,
) -> Header {
    use super::super::headers;
    let tokens = line.content.tokens();
    match kind {
        // Token grammars read their tokens themselves: the parser's failure
        // is the recovery.
        StructuredKind::Types => headers::types_header_parser()
            .parse(tokens)
            .into_result()
            .map_or_else(
                |_| structured_failure(line, "Malformed @Types header", errors),
                Header::Types,
            ),
        StructuredKind::Media => headers::media_header_parser()
            .parse(tokens)
            .into_result()
            .map_or_else(
                |_| structured_failure(line, MALFORMED, errors),
                Header::Media,
            ),
        StructuredKind::Page => headers::page_header_parser()
            .parse(tokens)
            .into_result()
            .map_or_else(
                |_| structured_failure(line, "Malformed @Page number", errors),
                |page| Header::Page { page },
            ),
        StructuredKind::Comment => {
            match crate::convert::tokens_to_bullet_content(tokens, line.source) {
                Ok(content) => match CommentContent::try_from_bullets(content) {
                    Ok(content) => Header::Comment { content },
                    // Nonblank text that lowers to content writing nothing lost
                    // what was written: malformed, never a blank comment.
                    Err(BlankContent) => line.refuse(MALFORMED, errors),
                },
                Err(malformed) => line.refuse(&malformed.to_string(), errors),
            }
        }
        StructuredKind::Options => match ChatOptionFlags::parse(text) {
            Ok(options) => Header::Options { options },
            Err(malformed) => line.refuse(&malformed.to_string(), errors),
        },
    }
}

/// A structured body grammar refused the content: E316, and the header kept
/// as an unknown header with the grammar's reason.
fn structured_failure(line: &Line<'_, '_>, reason: &str, errors: &impl ErrorSink) -> Header {
    line.header_content
        .report_error(ErrorCode::UnparsableContent, MALFORMED, errors);
    line.unknown(Some(reason))
}

/// The declarations keep their own admission states and codes, including
/// for an empty declaration.
fn lower_declaration(
    declaration: Declaration,
    line: &Line<'_, '_>,
    errors: &impl ErrorSink,
) -> Header {
    use super::super::headers;
    use talkbank_model::model;
    let tokens = line.content.tokens();
    let extent = line.header_line.extent();
    let line_text = line.header_line.source_slice().text();
    let report = || {
        line.header_content
            .report_error(ErrorCode::UnparsableContent, MALFORMED, errors);
    };
    match declaration {
        Declaration::Id => headers::id_header_parser(line.header_content.source_text())
            .parse(tokens)
            .into_result()
            .map_or_else(
                |_| {
                    report();
                    Header::UnparsedID(model::UnparsedIDHeader::new(extent, line_text))
                },
                |parsed| Header::ID(parsed.admit(errors)),
            ),
        Declaration::Languages => headers::languages_header_parser()
            .parse(tokens)
            .into_result()
            .map_or_else(
                |_| {
                    report();
                    Header::UnparsedLanguages(model::UnparsedLanguageHeader::new(
                        extent,
                        line_text,
                        model::LanguageHeaderFailure::List,
                    ))
                },
                |codes| Header::Languages { codes },
            ),
        Declaration::Participants => {
            let malformed = line.malformed();
            if malformed {
                report();
            }
            let findings = talkbank_model::ErrorCollector::new();
            let entries = headers::parse_participants_tokens(line.content.located(), &findings);
            let findings = findings.into_vec();
            let rejected = malformed
                || findings
                    .iter()
                    .any(|finding| finding.code != ErrorCode::EmptyParticipantRole);
            errors.report_all(
                findings
                    .into_iter()
                    .filter(|finding| !rejected || finding.code != ErrorCode::EmptyParticipantRole)
                    .collect(),
            );
            if rejected {
                Header::UnparsedParticipants(model::UnparsedParticipantHeader::new(
                    extent, line_text,
                ))
            } else {
                Header::Participants { entries }
            }
        }
    }
}
