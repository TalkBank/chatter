//! Token classification functions, determine token categories for parser dispatch.
//!
//! These functions translate grammar.js rule membership (e.g., which tokens are
//! terminators, linkers, annotations) into Rust discriminant checks. They are
//! used by the parser to decide which production to enter.

use crate::ast::*;
use crate::token::{Token, TokenDiscriminants};
use talkbank_model::model::RetraceKind;

/// Convert an annotation token to a typed `ParsedAnnotation`, or `None`.
///
/// THE list of which token is an annotation. It used to end in a `panic!`,
/// defended by a comment asserting that `is_annotation`'s separate
/// seventeen-discriminant list exactly covered these eighteen arms. Nothing
/// bound the two, so an annotation token added to the lexer and missed in one
/// of them either panicked the parser or admitted a token the converters
/// mishandle. `Option` says the same thing without a panic in a parser, and
/// consumers use its result rather than repeating it.
pub(crate) fn token_to_parsed_annotation<'a>(
    tok: &Token<'a>,
    source: crate::source_text::SourceText<'a>,
) -> Option<ParsedAnnotation<'a>> {
    use talkbank_model::model::{
        CodeSwitchSpan, ContentAnnotation as A, ScopedAlternative, ScopedError, ScopedExplanation,
        ScopedOverlapFollows, ScopedOverlapPrecedes, ScopedParalinguistic, ScopedPercentComment,
    };
    let scoped = |annotation, lexeme| {
        ScopedAnnotationParsed::admit(annotation, source.bind_slice(lexeme)?)
            .map(ParsedAnnotation::Scoped)
    };
    let retrace = |kind, lexeme| {
        Some(ParsedAnnotation::Retrace(
            kind,
            crate::ast::RetraceMarker::new(source.bind_slice(lexeme)?),
        ))
    };
    macro_rules! select_annotation {
        ($token:expr; $($pattern:pat => $projection:expr),+ $(,)?) => {{
            $(
                if let $pattern = $token {
                    return Some($projection);
                }
            )+
            None
        }};
    }
    select_annotation! { tok;
        Token::RetracePartial(s) => retrace(RetraceKind::Repetition, s)?,
        Token::RetraceComplete(s) => retrace(RetraceKind::Retracing, s)?,
        Token::RetraceMultiple(s) => retrace(RetraceKind::Reformulation, s)?,
        Token::RetraceReformulation(s) => retrace(RetraceKind::FalseStart, s)?,
        Token::ScopedStressing(s) => scoped(A::Stressing, s)?,
        Token::ScopedContrastiveStressing(s) => scoped(A::ContrastiveStressing, s)?,
        Token::ScopedUncertain(s) => scoped(A::Uncertain, s)?,
        Token::ExcludeMarker(s) => scoped(A::Exclude, s)?,
        Token::CodeSwitchShortcut(s) => scoped(A::CodeSwitch(CodeSwitchSpan::Shortcut), s)?,
        Token::CodeSwitchExplicit(s) => {
            let Ok(code) = talkbank_model::LanguageCode::new(s.text()) else {
                return None;
            };
            scoped(A::CodeSwitch(CodeSwitchSpan::Explicit(code)), s.lexeme())?
        },
        Token::ErrorMarkerAnnotation(s) => scoped(
            A::Error(ScopedError {
                code: if s.text().is_empty() {
                    None
                } else {
                    Some(s.text().into())
                },
            }),
            s.lexeme(),
        )?,
        Token::OverlapPrecedes(s) => {
            let index = ScopedOverlapIndex::from_lexer(*s)?;
            scoped(
                A::OverlapPrecedes(ScopedOverlapPrecedes {
                    index: index.index(),
                }),
                index.lexeme(),
            )?
        },
        Token::OverlapFollows(s) => {
            let index = ScopedOverlapIndex::from_lexer(*s)?;
            scoped(
                A::OverlapFollows(ScopedOverlapFollows {
                    index: index.index(),
                }),
                index.lexeme(),
            )?
        },
        Token::ExplanationAnnotation(s) => scoped(
            A::Explanation(ScopedExplanation {
                text: s.text().into(),
            }),
            s.lexeme(),
        )?,
        Token::ParaAnnotation(s) => scoped(
            A::Paralinguistic(ScopedParalinguistic {
                text: s.text().into(),
            }),
            s.lexeme(),
        )?,
        Token::AltAnnotation(s) => scoped(
            A::Alternative(ScopedAlternative {
                text: s.text().into(),
            }),
            s.lexeme(),
        )?,
        Token::PercentAnnotation(s) => scoped(
            A::PercentComment(ScopedPercentComment {
                text: s.text().into(),
            }),
            s.lexeme(),
        )?,
        Token::Langcode(s) => ParsedAnnotation::Langcode(*s),
        Token::Postcode(s) => ParsedAnnotation::Postcode(s.clone()),
    }
}

/// Main-tier boundary tokens retain the action their lexer identity selects.
#[derive(Clone, Copy)]
pub(crate) enum MainTierMark {
    Terminator(fn(talkbank_model::Span) -> talkbank_model::Terminator),
    Linker(talkbank_model::LinkerKind),
}

impl MainTierMark {
    pub(crate) fn of(token: &Token<'_>) -> Option<Self> {
        // The compiler assigns the discriminant indices. Each row is a
        // named lexer token, and no separately maintained ordinal is used.
        use TokenDiscriminants as D;
        use strum::EnumCount as _;
        use talkbank_model::{LinkerKind, Terminator};

        const MARKS: [Option<MainTierMark>; D::COUNT] = {
            let mut marks = [None; D::COUNT];
            macro_rules! terminators {
                ($($token:ident => $kind:ident),+ $(,)?) => {
                    $(marks[D::$token as usize] = Some(MainTierMark::Terminator(
                        |span| Terminator::$kind { location: span.into() }
                    ));)+
                };
            }
            macro_rules! linkers {
                ($($token:ident => $kind:ident),+ $(,)?) => {
                    $(marks[D::$token as usize] = Some(MainTierMark::Linker(
                        LinkerKind::$kind
                    ));)+
                };
            }
            terminators! {
                Period => Period,
                Question => Question,
                Exclamation => Exclamation,
                TrailingOff => TrailingOff,
                Interruption => Interruption,
                SelfInterruption => SelfInterruption,
                InterruptedQuestion => InterruptedQuestion,
                BrokenQuestion => BrokenQuestion,
                QuotedNewLine => QuotedNewLine,
                QuotedPeriodSimple => QuotedPeriodSimple,
                SelfInterruptedQuestion => SelfInterruptedQuestion,
                TrailingOffQuestion => TrailingOffQuestion,
                BreakForCoding => BreakForCoding,
            }
            linkers! {
                LinkerLazyOverlap => LazyOverlapPrecedes,
                LinkerQuickUptake => OtherCompletion,
                LinkerQuickUptakeOverlap => QuickUptakeOverlap,
                LinkerQuotationFollows => QuotationFollows,
                LinkerSelfCompletion => SelfCompletion,
                CaNoBreakLinker => NoBreakTcuContinuation,
                CaTechnicalBreakLinker => TcuContinuation,
            }
            marks
        };
        MARKS[D::from(token) as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source_text::SourceText;
    use talkbank_model::Span;

    /// Guards: All four retrace kinds retain source geometry and reject foreign lexical
    ///   allocations.
    /// Kind: wire
    /// Not a type: Parsed annotation variants retain source-owned lexical proof before semantic
    ///   projection and keep foreign-source reads fallible. The slash double-slash triple-slash and
    ///   reformulation spellings exercise native annotation conversion and wire shape.
    /// State: none
    /// Concurrency: none
    #[test]
    fn retrace_admission_retains_coordinates_and_rejects_foreign_bytes()
    -> Result<(), Box<dyn std::error::Error>> {
        fn token(kind: RetraceKind, text: &str) -> Token<'_> {
            match kind {
                RetraceKind::Repetition => Token::RetracePartial(text),
                RetraceKind::Retracing => Token::RetraceComplete(text),
                RetraceKind::Reformulation => Token::RetraceMultiple(text),
                RetraceKind::FalseStart => Token::RetraceReformulation(text),
            }
        }
        let cases = [
            ("[/]", RetraceKind::Repetition),
            ("[//]", RetraceKind::Retracing),
            ("[///]", RetraceKind::Reformulation),
            ("[/-]", RetraceKind::FalseStart),
        ];
        for (text, kind) in cases {
            let input = format!("prefix {text}");
            let source = SourceText::new(&input);
            let lexeme = &input[7..];
            let parsed = token_to_parsed_annotation(&token(kind, lexeme), source)
                .ok_or("expected a source-owned retrace")?;
            let ParsedAnnotation::Retrace(_, marker) = &parsed else {
                return Err(format!("expected retrace, got {parsed:?}").into());
            };
            assert_eq!(marker.span(), Span::new(7, input.len()));
            assert_eq!(marker.lexeme(), text);
            assert_eq!(parsed.source_text(source), Some(lexeme));
            assert_eq!(parsed.chat_text(), text);
            let foreign = String::from(text);
            assert!(token_to_parsed_annotation(&token(kind, &foreign), source).is_none());
            assert_eq!(parsed.span_in(SourceText::new(&foreign)), None);
            assert_eq!(parsed.source_text(SourceText::new(&foreign)), None);
            let encoded = serde_json::to_value(&parsed)?;
            assert_eq!(encoded["Retrace"][1], text);
        }
        Ok(())
    }

    /// Guards: Scoped stress annotation retains source geometry and its semantic wire payload.
    /// Kind: wire
    /// Not a type: Parsed annotation variants retain source-owned lexical proof before semantic
    ///   projection and keep foreign-source reads fallible. The exact stressing bytes and
    ///   equal-content foreign allocation exercise ownership admission.
    /// State: none
    /// Concurrency: none
    #[test]
    fn scoped_admission_retains_coordinates_and_rejects_foreign_bytes()
    -> Result<(), Box<dyn std::error::Error>> {
        let input = String::from("prefix [!]");
        let source = SourceText::new(&input);
        let lexeme = &input[7..];
        let parsed = token_to_parsed_annotation(&Token::ScopedStressing(lexeme), source)
            .ok_or("expected a source-owned annotation")?;
        let scoped = parsed.scoped().ok_or("expected a scoped annotation")?;
        assert_eq!(scoped.span(), Span::new(7, 10));
        assert_eq!(scoped.lexeme(), "[!]");
        assert_eq!(parsed.span_in(source), Some(scoped.span()));
        assert_eq!(parsed.source_text(source), Some(lexeme));

        let foreign = String::from(lexeme);
        assert!(token_to_parsed_annotation(&Token::ScopedStressing(&foreign), source).is_none());
        assert_eq!(parsed.span_in(SourceText::new(&foreign)), None);
        assert_eq!(parsed.source_text(SourceText::new(&foreign)), None);

        let encoded = serde_json::to_value(scoped)?;
        assert_eq!(encoded["lexeme"], "[!]");
        assert_eq!(
            encoded
                .as_object()
                .ok_or("expected an annotation object")?
                .len(),
            2
        );
        assert_eq!(
            encoded["annotation"],
            serde_json::to_value(talkbank_model::ContentAnnotation::Stressing)?
        );
        Ok(())
    }
}
