//! Chumsky parser combinators for header parsing.
//!
//! Header parsers: @ID, @Languages, @Participants.

use chumsky::prelude::*;

use crate::token::Token;

use super::dependent_tiers::opt_newline;
use super::whitespace::{required_ws, ws};

/// Chumsky input type.
use super::Tokens;

// ═══════════════════════════════════════════════════════════
// @ID header, extract 10 pipe-delimited fields from IdFields token
// ═══════════════════════════════════════════════════════════

/// An `@ID` body read field by field, before its language list is admitted.
///
/// The language list's shape rule (every comma separates two codes) reports
/// E510, so it needs a diagnostic sink, which a token combinator has not got.
/// The combinator therefore stops at the pieces, and [`Self::admit`] hands
/// them to the model's [`talkbank_model::model::IdLanguageItems::admit`], the
/// same owner the Tree-sitter lowering calls. No `IDHeader` exists before
/// its languages are admitted.
pub struct ParsedIdHeader<'a> {
    languages: talkbank_model::model::IdLanguageItems,
    corpus: &'a str,
    speaker: &'a str,
    age: &'a str,
    sex: &'a str,
    group: &'a str,
    ses: &'a str,
    role: &'a str,
    education: &'a str,
    custom: &'a str,
}

impl ParsedIdHeader<'_> {
    /// Admit the language list, reporting each empty item, and build the header.
    pub fn admit(self, errors: &impl talkbank_model::ErrorSink) -> talkbank_model::model::IDHeader {
        // The lexer hands every field over as text, an absent one empty;
        // the model's builder reads an empty optional field as absent and
        // an empty required one as blank.
        talkbank_model::model::IDHeader::from_read(talkbank_model::model::IdFieldsRead {
            language: self.languages.admit(errors),
            corpus: Some(self.corpus),
            speaker: self.speaker,
            age: Some(self.age),
            sex: Some(self.sex),
            group: Some(self.group),
            ses: Some(self.ses),
            role: self.role,
            education: Some(self.education),
            custom: Some(self.custom),
        })
    }
}

/// Split the language field at its commas into items, each comma at its
/// source span. Whitespace around an item is extra whitespace. A nonblank
/// item that is no language code rejects the header (E316), as before.
fn id_language_items(
    language: &str,
    source: crate::source_text::SourceText<'_>,
) -> Option<talkbank_model::model::IdLanguageItems> {
    use talkbank_model::model::{IdLanguageItem, IdLanguageItems, LanguageCode};
    let item = |segment: &str| match segment.trim() {
        "" => Some(IdLanguageItem::Empty),
        code => LanguageCode::new(code).ok().map(IdLanguageItem::Code),
    };
    let mut segments = language.split(',');
    let mut items = IdLanguageItems::new(item(segments.next()?)?);
    for (segment, (at, comma)) in segments.zip(language.match_indices(',')) {
        items.push(
            source.span_of(&language[at..at + comma.len()])?,
            item(segment)?,
        );
    }
    Some(items)
}

/// Parse an `@ID` body into its fields, without dropping any.
pub fn id_header_parser<'tokens, 'a: 'tokens>(
    source: crate::source_text::SourceText<'a>,
) -> impl Parser<'tokens, Tokens<'tokens, 'a>, ParsedIdHeader<'a>> + Clone {
    select! {
        Token::IdFields { language, corpus, speaker, age, sex, group, ses, role, education, custom }
            => (language, corpus, speaker, age, sex, group, ses, role, education, custom),
    }
    .try_map(
        move |(language, corpus, speaker, age, sex, group, ses, role, education, custom), _| {
            // A blank field stays an empty list, which validation reports
            // once as E510; empty items of a nonblank list are reported by
            // `IdLanguageItems::admit` when the header is admitted.
            let languages = id_language_items(language, source)
                .ok_or_else(chumsky::error::EmptyErr::default)?;
            Ok(ParsedIdHeader {
                languages,
                corpus,
                speaker,
                age,
                sex,
                group,
                ses,
                role,
                education,
                custom,
            })
        },
    )
    .then_ignore(ws())
    .then_ignore(opt_newline())
}

// ═══════════════════════════════════════════════════════════
// @Languages header, comma-separated language codes
// ═══════════════════════════════════════════════════════════

/// Parse a `@Languages` header content.
pub fn languages_header_parser<'tokens, 'a: 'tokens>()
-> impl Parser<'tokens, Tokens<'tokens, 'a>, talkbank_model::LanguageCodes> + Clone {
    let code = select! { Token::LanguageCode(s) => s }.try_map(|text, _| {
        talkbank_model::LanguageCode::new(text).map_err(|_| chumsky::error::EmptyErr::default())
    });
    let comma = select! { Token::Comma(_) => () };

    ws().ignore_then(
        // grammar.js languages_contents: optional padding, comma, REQUIRED
        // whitespace, so `eng,spa` is refused.
        code.separated_by(ws().then(comma).then(required_ws()))
            .at_least(1)
            .collect::<Vec<_>>(),
    )
    .then_ignore(ws())
    .then_ignore(opt_newline())
    .map(talkbank_model::LanguageCodes::new)
}

/// Admit exactly one Types triple; the enclosing parse requires complete input.
pub(super) fn types_header_parser<'tokens, 'a: 'tokens>()
-> impl Parser<'tokens, Tokens<'tokens, 'a>, talkbank_model::model::TypesHeader> + Clone {
    select! {
        Token::TypesFields { design, activity, group } => (design, activity, group),
    }
    .try_map(|(design, activity, group), _| {
        talkbank_model::model::TypesHeader::parse(design, activity, group)
            .map_err(|_| chumsky::error::EmptyErr::default())
    })
}

/// Parse complete media fields directly into the shared model.
pub(super) fn media_header_parser<'tokens, 'a: 'tokens>()
-> impl Parser<'tokens, Tokens<'tokens, 'a>, talkbank_model::model::MediaHeader> + Clone {
    use talkbank_model::model::{MediaFilename, MediaHeader, MediaStatus, MediaType};
    let field = select! { Token::MediaWord(text) => text, Token::MediaFilename(text) => text };
    let comma = select! { Token::Comma(_) => () };
    // grammar.js media_contents: filename, optional whitespace, comma,
    // REQUIRED whitespace, type, then optionally optional whitespace, a
    // comma, REQUIRED whitespace and a status. Whitespace before a comma is
    // extra whitespace, trimmed; a missing space after one (`name,audio`) is
    // refused (ruling of 2026-11-18).
    ws().ignore_then(field)
        .then_ignore(ws())
        .then_ignore(comma)
        .then_ignore(required_ws())
        .then(field)
        .then(
            ws().ignore_then(comma)
                .ignore_then(required_ws())
                .ignore_then(field)
                .or_not(),
        )
        .then_ignore(ws())
        .try_map(|((filename, media_type), status), _| {
            let filename =
                MediaFilename::parse(filename).map_err(|_| chumsky::error::EmptyErr::default())?;
            // A blank field is a malformed header (E316), never an
            // unsupported value named "": the same refusal as tree-sitter's.
            let media_type =
                MediaType::try_new(media_type).map_err(|_| chumsky::error::EmptyErr::default())?;
            let mut media = MediaHeader::new(filename, media_type);
            if let Some(status) = status {
                media = media.with_status(
                    MediaStatus::try_new(status)
                        .map_err(|_| chumsky::error::EmptyErr::default())?,
                );
            }
            Ok(media)
        })
}

// ═══════════════════════════════════════════════════════════
// @Participants header, comma-separated entries (SPK Name Role)
// ═══════════════════════════════════════════════════════════

/// A pending entry always has a first word; a separator belongs to the
/// completed entry before it. EOF can therefore distinguish an empty list
/// from a dangling separator without rescanning source text.
///
/// A comma must be followed by whitespace before the next entry (CHECK 92,
/// and the grammar's required space). `AfterComma` is the state before that
/// whitespace and `AfterSeparator` the state after it, so a word reached
/// straight from `AfterComma` is exactly the glued case.
enum ParticipantListState<'a> {
    Start,
    Entry {
        first: &'a str,
        rest: Vec<&'a str>,
        first_span: crate::lexer::LexerSpan,
    },
    AfterComma(crate::lexer::LexerSpan),
    AfterSeparator(crate::lexer::LexerSpan),
}

fn report_participant_syntax(
    span: crate::lexer::LexerSpan,
    code: talkbank_model::ErrorCode,
    message: &str,
    errors: &impl talkbank_model::ErrorSink,
) {
    errors.report(talkbank_model::ParseError::new(
        code,
        talkbank_model::DiagnosticLocation::from_offsets(span.start, span.end),
        None,
        message,
    ));
}

/// Report a gap in the list at the token `span` through the model's one
/// E506, the diagnostic the other backend gives the same gap.
fn report_participant_gap(
    span: &crate::lexer::LexerSpan,
    gap: talkbank_model::ParticipantListGap,
    errors: &impl talkbank_model::ErrorSink,
) {
    errors.report(gap.diagnostic(talkbank_model::Span::new(span.start, span.end)));
}

/// The lexical roles interpreted by a participant-list state transition.
enum ParticipantToken<'source> {
    Word(&'source str),
    Comma,
    Separator,
    LineEnd,
    Unexpected,
}

impl<'source> ParticipantToken<'source> {
    fn classify(token: &Token<'source>) -> Self {
        if let Token::ParticipantWord(word) = token {
            Self::Word(word)
        } else if matches!(token, Token::Comma(_)) {
            Self::Comma
        } else if super::whitespace::is_whitespace_token(token) {
            Self::Separator
        } else if matches!(token, Token::Newline(_)) {
            Self::LineEnd
        } else {
            Self::Unexpected
        }
    }
}

/// One participant-list parser for file and fragment entry points. Token
/// locations originate in their owning lexer run and survive token recovery.
pub(crate) fn parse_participants_tokens<'tokens, 'source: 'tokens>(
    tokens: impl Iterator<Item = (&'tokens Token<'source>, crate::lexer::LexerSpan)>,
    errors: &impl talkbank_model::ErrorSink,
) -> talkbank_model::model::ParticipantEntries {
    use ParticipantListState::{AfterComma, AfterSeparator, Entry, Start};
    use talkbank_model::ErrorCode;

    let mut state = Start;
    let mut entries = Vec::new();
    for (token, span) in tokens {
        match ParticipantToken::classify(token) {
            ParticipantToken::Word(word) => {
                state = match state {
                    Entry {
                        first,
                        mut rest,
                        first_span,
                    } => {
                        rest.push(word);
                        Entry {
                            first,
                            rest,
                            first_span,
                        }
                    }
                    AfterComma(_) => {
                        report_participant_gap(
                            &span,
                            talkbank_model::ParticipantListGap::SpaceAfterComma,
                            errors,
                        );
                        Entry {
                            first: word,
                            rest: Vec::new(),
                            first_span: span,
                        }
                    }
                    Start | AfterSeparator(_) => Entry {
                        first: word,
                        rest: Vec::new(),
                        first_span: span,
                    },
                };
            }
            ParticipantToken::Comma => {
                state = match state {
                    Entry {
                        first,
                        rest,
                        first_span,
                    } => {
                        entries.extend(finish_participant(first, rest, first_span, errors));
                        AfterComma(span)
                    }
                    Start => {
                        report_participant_gap(
                            &span,
                            talkbank_model::ParticipantListGap::FirstEntry,
                            errors,
                        );
                        Start
                    }
                    AfterComma(previous) | AfterSeparator(previous) => {
                        report_participant_gap(
                            &span,
                            talkbank_model::ParticipantListGap::EntryAfterComma,
                            errors,
                        );
                        AfterComma(previous.start..span.end)
                    }
                };
            }
            // Continuations are lexer-owned separators, not participant words
            // or recovery faults. Whitespace after a comma satisfies the
            // required separator; elsewhere it preserves the pending state.
            ParticipantToken::Separator => {
                state = match state {
                    AfterComma(comma) => AfterSeparator(comma),
                    unchanged @ (Start | Entry { .. } | AfterSeparator(_)) => unchanged,
                };
            }
            ParticipantToken::LineEnd => {}
            ParticipantToken::Unexpected => report_participant_syntax(
                span,
                ErrorCode::UnparsableContent,
                "Unexpected token in @Participants",
                errors,
            ),
        }
    }
    match state {
        Entry {
            first,
            rest,
            first_span,
        } => entries.extend(finish_participant(first, rest, first_span, errors)),
        AfterComma(span) | AfterSeparator(span) => {
            // Match the canonical parser's structural-recovery diagnostic and
            // the specific CHAT/CLAN trailing-separator rule.
            report_participant_syntax(
                span.clone(),
                ErrorCode::UnparsableContent,
                "Expected a participant after the comma",
                errors,
            );
            report_participant_syntax(
                span,
                ErrorCode::TrailingCommaInParticipants,
                "Commas at the end of the @Participants tier are not allowed",
                errors,
            );
        }
        Start => {}
    }
    talkbank_model::model::ParticipantEntries::new(entries)
}

/// Complete the observed declaration once; no empty-list or fabricated-role arm.
fn finish_participant(
    first: &str,
    rest: Vec<&str>,
    span: crate::lexer::LexerSpan,
    errors: &impl talkbank_model::ErrorSink,
) -> Option<talkbank_model::model::ParticipantEntry> {
    use talkbank_model::model::{ParticipantEntry, ParticipantWord, ParticipantWords, SpeakerCode};
    // Each lexer `ParticipantWord` token is one word by the same rule
    // `ParticipantWord::new` admits, so refusal means the lexer and the model
    // disagree: the entry is refused, not repaired.
    let Ok(words) = ParticipantWords::try_assign(rest.into_iter().map(ParticipantWord::new)) else {
        report_participant_syntax(
            span,
            talkbank_model::ErrorCode::UnparsableContent,
            "Participant entry has a word the model cannot hold",
            errors,
        );
        return None;
    };
    // Extra words are modeled as observed and reported by validation (E554).
    if let ParticipantWords::MissingRole = words {
        report_participant_syntax(
            span,
            talkbank_model::ErrorCode::EmptyParticipantRole,
            "Participant declaration has no role",
            errors,
        );
    }
    Some(ParticipantEntry::from_words(SpeakerCode::new(first), words))
}

/// A page body is one admitted numeric token, not arbitrary concatenated text.
pub(crate) fn page_header_parser<'tokens, 'a: 'tokens>()
-> impl Parser<'tokens, Tokens<'tokens, 'a>, talkbank_model::model::PageNumber> + Clone {
    select! { Token::HeaderContent(text) => text }.try_map(|text, _| {
        talkbank_model::model::PageNumber::new(text)
            .map_err(|_| chumsky::error::EmptyErr::default())
    })
}
