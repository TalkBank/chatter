//! Whole-file lexical findings produced in one walk of admitted tokens.

use crate::lexer::LexerSpan;
use crate::parser::LexedSource;
use crate::source_text::SourceText;
use crate::token::{MediaBulletToken, Token};
use talkbank_model::{DiagnosticLocation, ErrorCode, ErrorSink, ParseError};

/// The original token and its location stay associated while reporting both
/// spellings and rejected numeric values.
#[derive(Clone, Copy)]
struct LocatedBullet<'source> {
    token: MediaBulletToken<'source>,
    location: DiagnosticLocation,
}

impl<'source> LocatedBullet<'source> {
    const fn of(token: &Token<'source>, location: &LexerSpan) -> Option<Self> {
        let Token::MediaBullet { bullet } = token else {
            return None;
        };
        Some(Self {
            token: *bullet,
            location: DiagnosticLocation::from_offsets(location.start, location.end),
        })
    }

    fn report_leading_zeroes(self, errors: &impl ErrorSink) {
        for (component, which) in self.token.spellings() {
            if component.len() > 1 && component.starts_with('0') {
                errors.report(ParseError::new(
                    ErrorCode::LeadingZeroBulletTime,
                    self.location,
                    None,
                    format!(
                        "Bullet {which} time '{component}' has a leading zero; \
                         bullet times are plain millisecond integers"
                    ),
                ));
            }
        }
    }

    fn overflow_findings(self) -> impl Iterator<Item = ParseError> + use<'source> {
        self.token.overflows().map(move |(component, which)| {
            ParseError::new(
                ErrorCode::InvalidMediaBullet,
                self.location,
                None,
                format!(
                    "Invalid media bullet: the {which} time '{component}' is \
                         numeric but too large to read as milliseconds"
                ),
            )
        })
    }
}

/// Preserve the order of the complete diagnostic batches when using a
/// single token walk. The clean path allocates no diagnostic buffers.
#[derive(Default)]
struct DeferredFindings {
    overflow: Vec<ParseError>,
    spacing: Vec<ParseError>,
}

impl DeferredFindings {
    fn report(self, errors: &impl ErrorSink) {
        errors.report_all(self.overflow);
        errors.report_all(self.spacing);
    }
}

pub(in crate::parser) fn report_lexical_findings(lexed: &LexedSource<'_>, errors: &impl ErrorSink) {
    let source = lexed.source_text();
    let mut deferred = DeferredFindings::default();
    let mut previous = None;
    for (token, span) in lexed.located() {
        if let Some(bullet) = LocatedBullet::of(token, &span) {
            bullet.report_leading_zeroes(errors);
            deferred.overflow.extend(bullet.overflow_findings());
        }
        let current = (token, span);
        if let Some(left) = previous.as_ref()
            && let Some(finding) = spacing_finding(source, left, &current)
        {
            deferred.spacing.push(finding);
        }
        previous = Some(current);
    }
    deferred.report(errors);
}

type LocatedToken<'token, 'source> = (&'token Token<'source>, LexerSpan);

fn spacing_finding(
    source: SourceText<'_>,
    (left, left_span): &LocatedToken<'_, '_>,
    (right, span): &LocatedToken<'_, '_>,
) -> Option<ParseError> {
    // E370. Only main-tier and WOR whitespace tokens take tabs. The shared
    // whitespace judge owns which tab in a run is misplaced.
    if let Token::Whitespace(run) = left
        && run.contains('\t')
    {
        let source = source.whole_slice().text();
        return talkbank_model::TierWhitespace::judge(run, left_span.start).diagnostic(source);
    }
    // E375: the right token must be an admitted annotation touching a host.
    // Its independent leading/trailing semantic checks belong to the model.
    if matches!(
        left,
        Token::Word { .. } | Token::GreaterThan(_) | Token::RightDoubleQuote(_) | Token::Zero(_)
    ) && (matches!(right, Token::ReplacementBegin(_))
        || crate::parser::classify::token_to_parsed_annotation(right, source).is_some())
    {
        return Some(ParseError::new(
            ErrorCode::ContentAnnotationParseError,
            DiagnosticLocation::from_offsets(span.start, span.end),
            None,
            "Annotation must be separated from its preceding content by whitespace",
        ));
    }
    None
}

/// The standalone WOR reader shares the numeric refusal and keeps its own
/// reporting policy.
pub(crate) fn report_unrepresentable_bullet_times(
    lexed: &LexedSource<'_>,
    errors: &impl ErrorSink,
) {
    for (token, span) in lexed.located() {
        if let Some(bullet) = LocatedBullet::of(token, &span) {
            for finding in bullet.overflow_findings() {
                errors.report(finding);
            }
        }
    }
}
