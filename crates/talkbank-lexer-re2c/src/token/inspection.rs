//! Token text access and lexical error reporting.

use super::Token;

impl<'a> Token<'a> {
    /// Check if this is an error token.
    #[must_use]
    pub const fn is_err(&self) -> bool {
        self.error_context().is_some()
    }

    /// Human-readable context description for error tokens.
    #[must_use]
    pub const fn error_context(&self) -> Option<&'static str> {
        // This is the positive lexical-error family. Ordinary tokens carry
        // no diagnostic context, including kinds added by other productions.
        macro_rules! lexical_errors {
            ($($variant:ident => $description:literal),+ $(,)?) => {
                $(
                    if let Self::$variant(_) = self {
                        return Some($description);
                    }
                )+
            };
        }
        lexical_errors! {
            ErrorUnrecognized => "unrecognized character",
            ErrorLine => "invalid line (expected @, *, or %)",
            ErrorHeaderAfterName => "expected colon+tab or newline after header name",
            ErrorHeaderTrailingSpace => "trailing whitespace after the header",
            ErrorSpeaker => "invalid speaker code",
            ErrorTierAfterLabel => "expected colon+tab after tier label",
            ErrorTierSep => "expected colon+tab after speaker",
            ErrorUnclosedParen => "unclosed parenthesis",
            ErrorInMainContent => "unexpected character in main tier",
            ErrorInMorContent => "unexpected character in %mor tier",
            ErrorInGraContent => "unexpected character in %gra tier",
            ErrorInPhoContent => "unexpected character in %pho tier",
            ErrorInSinContent => "unexpected character in %sin tier",
            ErrorInTierContent => "unexpected character in dependent tier",
            ErrorInHeaderContent => "unexpected character in header",
            ErrorInIdContent => "malformed @ID content (expected 10 pipe-delimited fields)",
            ErrorInTypesContent => "malformed @Types content (expected 3 comma-separated fields)",
            ErrorInLanguagesContent => "unexpected character in @Languages content",
            ErrorInParticipantsContent => "unexpected character in @Participants content",
            ErrorInMediaContent => "unexpected character in @Media content",
        }
        None
    }

    /// The token's content: the whole lexeme for a plain token, the payload
    /// (not the lexeme) for an `Extracted` one, the whole suffix for a word's
    /// `@s` suffix, the delimited raw text for a
    /// media bullet, the SPEAKER for an interposed-speaker prefix, and the leading
    /// field for the rich header and `%mor`/`%gra` tokens. Placement never
    /// goes through this; it reads the lexeme the token carries.
    #[must_use]
    pub const fn text(&self) -> &'a str {
        self.text_view().text()
    }

    /// The token's whole lexeme as written, for placing a stretch of
    /// main-tier tokens in the source: `None` only for the rich tokens of
    /// other line kinds (`%mor`, `%gra`, `@ID`, `@Types`), which carry fields
    /// rather than one lexeme.
    #[must_use]
    pub const fn lexeme(&self) -> Option<&'a str> {
        self.text_view().lexeme()
    }

    const fn text_view(&self) -> TokenText<'a> {
        match self {
            Token::Postcode(postcode) => TokenText::Payload {
                text: postcode.text(),
                lexeme: postcode.lexeme(),
            },
            Token::CodeSwitchExplicit(x)
            | Token::Freecode(x)
            | Token::ErrorMarkerAnnotation(x)
            | Token::OverlapPrecedes(x)
            | Token::OverlapFollows(x)
            | Token::ExplanationAnnotation(x)
            | Token::ParaAnnotation(x)
            | Token::AltAnnotation(x)
            | Token::PercentAnnotation(x)
            | Token::Langcode(x)
            | Token::Event(x)
            | Token::FormMarker(x)
            | Token::PosTag(x)
            | Token::LongFeatureBegin(x)
            | Token::LongFeatureEnd(x)
            | Token::NonvocalBegin(x)
            | Token::NonvocalEnd(x)
            | Token::NonvocalSimple(x)
            | Token::UnknownAnnotation(x)
            | Token::InlinePic(x) => TokenText::Payload {
                text: x.text(),
                lexeme: x.lexeme(),
            },
            Token::PauseLong(pause)
            | Token::PauseMedium(pause)
            | Token::PauseShort(pause)
            | Token::PauseTimed(pause) => TokenText::Plain(pause.text()),
            // Use a macro-like approach: every variant carries &str
            Token::BOM(s)
            | Token::Newline(s)
            | Token::Continuation(s)
            | Token::Whitespace(s)
            | Token::HeaderContent(s)
            | Token::HeaderUtf8(s)
            | Token::HeaderBegin(s)
            | Token::HeaderEnd(s)
            | Token::HeaderBlank(s)
            | Token::HeaderNewEpisode(s)
            | Token::Star(s)
            | Token::Speaker(s)
            | Token::IncompleteTierPrefix(s)
            | Token::Period(s)
            | Token::Question(s)
            | Token::Exclamation(s)
            | Token::TrailingOff(s)
            | Token::Interruption(s)
            | Token::SelfInterruption(s)
            | Token::InterruptedQuestion(s)
            | Token::BrokenQuestion(s)
            | Token::QuotedNewLine(s)
            | Token::QuotedPeriodSimple(s)
            | Token::SelfInterruptedQuestion(s)
            | Token::TrailingOffQuestion(s)
            | Token::BreakForCoding(s)
            | Token::CaNoBreak(s)
            | Token::CaTechnicalBreak(s)
            | Token::LinkerLazyOverlap(s)
            | Token::LinkerQuickUptake(s)
            | Token::LinkerQuickUptakeOverlap(s)
            | Token::LinkerQuotationFollows(s)
            | Token::LinkerSelfCompletion(s)
            | Token::CaNoBreakLinker(s)
            | Token::CaTechnicalBreakLinker(s)
            | Token::RetraceComplete(s)
            | Token::RetracePartial(s)
            | Token::RetraceMultiple(s)
            | Token::RetraceReformulation(s)
            | Token::ScopedStressing(s)
            | Token::ScopedContrastiveStressing(s)
            | Token::ScopedUncertain(s)
            | Token::ExcludeMarker(s)
            | Token::CodeSwitchShortcut(s)
            | Token::CaContinuationMarker(s)
            | Token::ReplacementBegin(s)
            | Token::Lengthening(s)
            | Token::OverlapTopBegin(s)
            | Token::OverlapTopEnd(s)
            | Token::OverlapBottomBegin(s)
            | Token::OverlapBottomEnd(s)
            | Token::SyllablePause(s)
            | Token::Tilde(s)
            | Token::CompoundMarker(s)
            | Token::UnderlineBegin(s)
            | Token::UnderlineEnd(s)
            | Token::PrefixFiller(s)
            | Token::PrefixNonword(s)
            | Token::PrefixFragment(s)
            | Token::Zero(s)
            | Token::Comma(s)
            | Token::Semicolon(s)
            | Token::Colon(s)
            | Token::TagMarker(s)
            | Token::VocativeMarker(s)
            | Token::UnmarkedEnding(s)
            | Token::UptakeSymbol(s)
            | Token::RisingToHigh(s)
            | Token::RisingToMid(s)
            | Token::LevelPitch(s)
            | Token::FallingToMid(s)
            | Token::FallingToLow(s)
            | Token::LessThan(s)
            | Token::GreaterThan(s)
            | Token::LeftDoubleQuote(s)
            | Token::RightDoubleQuote(s)
            | Token::IllegalCurlyQuote(s)
            | Token::PhoGroupBegin(s)
            | Token::PhoGroupEnd(s)
            | Token::SinGroupBegin(s)
            | Token::SinGroupEnd(s)
            | Token::Ampersand(s)
            | Token::LeftBracket(s)
            | Token::RightBracket(s)
            | Token::CaBlockedSegments(s)
            | Token::CaConstriction(s)
            | Token::CaHardening(s)
            | Token::CaHurriedStart(s)
            | Token::CaInhalation(s)
            | Token::CaLaughInWord(s)
            | Token::CaPitchDown(s)
            | Token::CaPitchReset(s)
            | Token::CaPitchUp(s)
            | Token::CaSuddenStop(s)
            | Token::CaUnsure(s)
            | Token::CaPrecise(s)
            | Token::CaCreaky(s)
            | Token::CaSofter(s)
            | Token::CaSegmentRepetition(s)
            | Token::CaFaster(s)
            | Token::CaSlower(s)
            | Token::CaWhisper(s)
            | Token::CaSinging(s)
            | Token::CaLowPitch(s)
            | Token::CaHighPitch(s)
            | Token::CaLouder(s)
            | Token::CaSmileVoice(s)
            | Token::CaBreathyVoice(s)
            | Token::CaYawn(s)
            | Token::MorTilde(s)
            | Token::PhoWord(s)
            | Token::SinWord(s)
            | Token::LanguageCode(s)
            | Token::ParticipantWord(s)
            | Token::MediaFilename(s)
            | Token::MediaWord(s)
            | Token::TextSegment(s)
            | Token::ErrorUnrecognized(s)
            | Token::ErrorLine(s)
            | Token::ErrorHeaderAfterName(s)
            | Token::ErrorHeaderTrailingSpace(s)
            | Token::ErrorSpeaker(s)
            | Token::ErrorTierAfterLabel(s)
            | Token::ErrorTierSep(s)
            | Token::ErrorUnclosedParen(s)
            | Token::ErrorInMainContent(s)
            | Token::ErrorInMorContent(s)
            | Token::ErrorInGraContent(s)
            | Token::ErrorInPhoContent(s)
            | Token::ErrorInSinContent(s)
            | Token::ErrorInTierContent(s)
            | Token::ErrorInHeaderContent(s)
            | Token::ErrorInIdContent(s)
            | Token::ErrorInTypesContent(s)
            | Token::ErrorInLanguagesContent(s)
            | Token::ErrorInParticipantsContent(s)
            | Token::ErrorInMediaContent(s) => TokenText::Plain(s),
            Token::Word { raw_text, .. } => TokenText::Plain(raw_text),
            Token::WordLangSuffix(suffix) => TokenText::Plain(suffix.lexeme()),
            Token::OtherSpokenPrefix(prefix) => TokenText::Payload {
                text: prefix.text(),
                lexeme: prefix.lexeme(),
            },
            Token::MediaBullet { bullet } => TokenText::Plain(bullet.text()),
            Token::HeaderPrefix(s) => TokenText::Plain(s.text()),
            Token::HeaderSep(s) | Token::TierSep(s) => TokenText::Plain(s.text()),
            Token::HeaderBirthOf(s) | Token::HeaderBirthplaceOf(s) | Token::HeaderL1Of(s) => {
                TokenText::Plain(s.text())
            }
            Token::TierPrefix(s) => TokenText::Plain(s.text()),
            Token::MorWord { pos, .. } => TokenText::Fields(pos),
            Token::GraRelation { index, .. } => TokenText::Fields(index),
            Token::IdFields { language, .. } => TokenText::Fields(language),
            Token::TypesFields { design, .. } => TokenText::Fields(design),
        }
    }
}

/// A token's content and lexeme arise from one exhaustive observation.
/// Rich field tokens supply only a field projection through this API.
enum TokenText<'a> {
    Plain(&'a str),
    Payload { text: &'a str, lexeme: &'a str },
    Fields(&'a str),
}

impl<'a> TokenText<'a> {
    const fn text(self) -> &'a str {
        match self {
            Self::Plain(text) | Self::Payload { text, .. } | Self::Fields(text) => text,
        }
    }

    const fn lexeme(self) -> Option<&'a str> {
        match self {
            Self::Plain(lexeme) | Self::Payload { lexeme, .. } => Some(lexeme),
            Self::Fields(_) => None,
        }
    }
}

/// Source-bound result of lexing a line, with read-only tokens and error reports.
///
/// Reports cannot take a different source:
/// ```compile_fail
/// let result = talkbank_lexer_re2c::lex("");
/// result.error_report("unrelated");
/// ```
/// Token ranges cannot be replaced after lexing:
/// ```compile_fail
/// let mut result = talkbank_lexer_re2c::lex("");
/// result.tokens()[0].1 = 0..1;
/// ```
#[derive(Debug)]
pub struct LexResult<'a> {
    source: &'a str,
    tokens: Vec<(Token<'a>, std::ops::Range<usize>)>,
}

impl<'a> LexResult<'a> {
    /// Produce tokens and their source together at the lexer boundary.
    pub(crate) fn lex(source: &'a str, condition: crate::lexer::StartCondition) -> Self {
        Self {
            source,
            tokens: crate::lexer::Lexer::new(source, condition).collect(),
        }
    }

    /// Borrow tokens and their byte ranges in the original source.
    #[must_use]
    pub fn tokens(&self) -> &[(Token<'a>, std::ops::Range<usize>)] {
        &self.tokens
    }

    fn error_tokens(
        &self,
    ) -> impl Iterator<Item = (&Token<'a>, &std::ops::Range<usize>, &'static str)> {
        self.tokens
            .iter()
            .filter_map(|(token, span)| Some((token, span, token.error_context()?)))
    }

    /// Returns all error tokens with their positions and context.
    #[must_use]
    pub fn errors(&self) -> Vec<LexError<'a>> {
        self.error_tokens()
            .map(|(token, span, context)| LexError {
                context,
                token: *token,
                span: span.clone(),
            })
            .collect()
    }

    /// True if the token stream contains no error tokens.
    #[must_use]
    pub fn is_clean(&self) -> bool {
        self.error_tokens().next().is_none()
    }

    /// Human-readable error report.
    #[must_use]
    pub fn error_report(&self) -> String {
        let mut report = String::new();
        for (token, span, context) in self.error_tokens() {
            use std::fmt::Write as _;
            let escaped = self.source[span.clone()].escape_debug();
            let _ = writeln!(
                report,
                "  [{}-{}] {context}: {token:?} (text: \"{escaped}\")",
                span.start, span.end,
            );
        }
        report
    }
}

/// An error token, source span and context admitted together by [`LexResult`].
///
/// Consumers cannot replace the admitted token with a successful token:
/// ```compile_fail
/// use talkbank_lexer_re2c::{lex, token::Token};
/// let mut error = lex("oops\n").errors().remove(0);
/// error.token = Token::Zero("0");
/// ```
#[derive(Debug, Clone)]
pub struct LexError<'a> {
    token: Token<'a>,
    span: std::ops::Range<usize>,
    context: &'static str,
}

impl<'a> LexError<'a> {
    /// The error token emitted by the lexer.
    #[must_use]
    pub const fn token(&self) -> &Token<'a> {
        &self.token
    }

    /// Byte range in the lexed source.
    #[must_use]
    pub fn span(&self) -> std::ops::Range<usize> {
        self.span.clone()
    }

    /// Context admitted by the token's error classification.
    #[must_use]
    pub const fn context(&self) -> &'static str {
        self.context
    }
}

#[cfg(test)]
mod source_binding_tests {
    /// Guards: Lexical error rendering retains Unicode text byte extent and context.
    /// Kind: wire
    /// Not a type: `LexResult` retains its original source and admitted token geometry before
    ///   deriving error views and rendering context. The emoji-prefixed unsupported line must
    ///   render original text and its zero-to-eight byte error range.
    /// State: none
    /// Concurrency: none
    #[test]
    fn report_uses_original_unicode_source() {
        let source = "😀oops\n";
        let result = crate::lex(source);
        assert!(!result.is_clean());
        assert_eq!(
            result.error_report(),
            "  [0-8] invalid line (expected @, *, or %): ErrorLine(\"😀oops\") (text: \"😀oops\")\n"
        );
        let errors = result.errors();
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].span(), 0..8);
        assert_eq!(errors[0].context(), "invalid line (expected @, *, or %)");
        assert!(matches!(
            errors[0].token(),
            super::Token::ErrorLine("😀oops")
        ));
    }
}
