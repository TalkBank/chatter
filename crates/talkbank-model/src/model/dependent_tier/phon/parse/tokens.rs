//! One body lexer drives nonempty grammar collection and constant-space coordinates.

use super::PhonBody;
use crate::model::{NonEmptyStr, NonEmptyVec};

/// A text separator rejected before any Phon word or token can be constructed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PhonWhitespaceError {
    /// Leading, trailing or repeated U+0020 would create an empty token.
    #[error("Phon tokens require exactly one ASCII space between them")]
    EmptyToken,
    /// CHAT continuation is a run of newlines followed by a tab and indentation.
    #[error("a Phon tier line break must use CHAT continuation indentation")]
    InvalidContinuation,
}

/// One token of a Phon companion body, borrowed from that body.
///
/// Minted only by [`phon_tokens`]: the text is nonempty and holds no U+0020,
/// carriage return or line feed. Every other inline character, a tab or a
/// no-break space included, stays inside the token for the owning lexical
/// grammar; it never becomes a separator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in super::super) struct PhonToken<'a>(NonEmptyStr<'a>);

/// Why a text is not exactly one Phon token.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PhonTokenError {
    /// The text is empty.
    #[error("a Phon token cannot be empty")]
    Empty,
    /// The text holds a separator, so it is several tokens or none.
    #[error("a Phon token cannot contain a space or a line break")]
    Separated,
}

impl<'a> PhonToken<'a> {
    /// Admit a text that must be one whole token: nonempty, with none of
    /// the characters [`phon_tokens`] separates on. This is the route for a
    /// value that arrives already separated, such as one element of a JSON
    /// array. It scans the text once and allocates nothing.
    pub(in super::super) fn single(text: &'a str) -> Result<Self, PhonTokenError> {
        let text = NonEmptyStr::new(text).map_err(|_| PhonTokenError::Empty)?;
        if text.as_str().contains(Self::SEPARATORS) {
            return Err(PhonTokenError::Separated);
        }
        Ok(Self(text))
    }

    /// The characters that end a token: U+0020 and the two line-break
    /// characters of a CHAT continuation. [`phon_tokens`] separates on
    /// exactly these.
    const SEPARATORS: [char; 3] = [' ', '\r', '\n'];

    /// The token text, for its original lifetime.
    pub(in super::super) const fn as_str(self) -> &'a str {
        self.0.as_str()
    }

    /// The nonemptiness this token already proved.
    pub(in super::super) const fn non_empty(self) -> NonEmptyStr<'a> {
        self.0
    }
}

struct TokenCollector;
struct CursorSelection {
    offset: usize,
}

trait TokenSink<'a> {
    type Started;
    fn start(&self, position: PhonTokenPosition<'a>) -> Self::Started;
    fn push(&self, output: &mut Self::Started, position: PhonTokenPosition<'a>);
}

impl<'a> TokenSink<'a> for TokenCollector {
    type Started = NonEmptyVec<PhonToken<'a>>;
    fn start(&self, position: PhonTokenPosition<'a>) -> Self::Started {
        NonEmptyVec::with_capacity(position.token, 4)
    }
    fn push(&self, output: &mut Self::Started, position: PhonTokenPosition<'a>) {
        output.push(position.token);
    }
}
impl<'a> TokenSink<'a> for CursorSelection {
    type Started = Option<PhonTokenPosition<'a>>;
    fn start(&self, position: PhonTokenPosition<'a>) -> Self::Started {
        let span = position.span;
        (self.offset >= span.start() && self.offset <= span.end()).then_some(position)
    }
    fn push(&self, output: &mut Self::Started, position: PhonTokenPosition<'a>) {
        if output.is_none() {
            *output = self.start(position);
        }
    }
}

/// Divide a logical Phon body into its tokens without copying it.
///
/// Tokens are separated by exactly one U+0020, or by a CHAT continuation (a
/// run of line breaks, one tab, then any indentation spaces), or by one space
/// followed by a continuation. A token never spans a separator, so each is a
/// slice of the body. A body is nonempty, so it holds at least one token or
/// is refused: a body of separators alone is an empty token.
///
/// A malformed continuation is reported in preference to an empty token,
/// wherever each occurs.
pub(in super::super) fn phon_tokens(
    body: PhonBody<'_>,
) -> Result<NonEmptyVec<PhonToken<'_>>, PhonWhitespaceError> {
    scan_phon_tokens(body, TokenCollector)
}

/// One source-owned lexical word admitted by the complete Phon body scanner.
/// Its index and body-relative geometry have one private producer.
#[derive(Clone, Copy, Debug)]
pub struct PhonTokenPosition<'body> {
    token: PhonToken<'body>,
    index: usize,
    span: crate::Span,
}

impl<'body> PhonTokenPosition<'body> {
    /// Position in this body's complete word sequence.
    #[must_use]
    pub const fn index(&self) -> usize {
        self.index
    }
    /// Exact byte geometry relative to the body start.
    #[must_use]
    pub const fn span(&self) -> crate::Span {
        self.span
    }
    /// The original lexical spelling.
    #[must_use]
    pub const fn as_str(&self) -> &'body str {
        self.token.as_str()
    }
}

impl<'a> PhonBody<'a> {
    /// Select an actual source word through the canonical body lexer. The complete
    /// body is admitted before selection escapes, including errors after the cursor.
    /// Geometry selection retains at most one candidate and allocates no token vector.
    pub fn word_at(
        self,
        offset: usize,
    ) -> Result<Option<PhonTokenPosition<'a>>, PhonWhitespaceError> {
        scan_phon_tokens(self, CursorSelection { offset })
    }
}

/// The collected result exists only after a word. A refused prefix keeps
/// scanning for invalid continuations, which take diagnostic precedence.
enum ScanState<T> {
    Start,
    Word(Scanned<T>),
    Separator(Scanned<T>),
    EmptyToken,
}

struct Scanned<T> {
    output: T,
    next_index: usize,
}

fn scan_phon_tokens<'a, S: TokenSink<'a>>(
    body: PhonBody<'a>,
    sink: S,
) -> Result<S::Started, PhonWhitespaceError> {
    let raw = body.as_str();
    let mut rest = raw;
    let mut state = ScanState::Start;
    while let Ok(remaining) = NonEmptyStr::new(rest) {
        match rest.as_bytes()[0] {
            b' ' => {
                rest = &rest[1..];
                state = match state {
                    ScanState::Word(scanned) => ScanState::Separator(scanned),
                    ScanState::Start | ScanState::Separator(_) | ScanState::EmptyToken => {
                        ScanState::EmptyToken
                    }
                };
            }
            b'\r' | b'\n' => {
                rest = rest
                    .trim_start_matches(['\r', '\n'])
                    .strip_prefix('\t')
                    .ok_or(PhonWhitespaceError::InvalidContinuation)?
                    .trim_start_matches(' ');
                // A continuation may extend an existing separator.
                state = match state {
                    ScanState::Word(scanned) | ScanState::Separator(scanned) => {
                        ScanState::Separator(scanned)
                    }
                    ScanState::Start | ScanState::EmptyToken => ScanState::EmptyToken,
                };
            }
            _ => {
                let start = raw.len() - rest.len();
                let (text, suffix) = remaining
                    .split_before_later(|character| PhonToken::SEPARATORS.contains(&character));
                rest = suffix;
                let span = crate::Span::new(start, raw.len() - rest.len());
                let token = PhonToken(text);
                state = match state {
                    ScanState::Start => ScanState::Word(Scanned {
                        output: sink.start(PhonTokenPosition {
                            token,
                            index: 0,
                            span,
                        }),
                        next_index: 1,
                    }),
                    ScanState::Word(mut scanned) | ScanState::Separator(mut scanned) => {
                        sink.push(
                            &mut scanned.output,
                            PhonTokenPosition {
                                token,
                                index: scanned.next_index,
                                span,
                            },
                        );
                        scanned.next_index += 1;
                        ScanState::Word(scanned)
                    }
                    ScanState::EmptyToken => ScanState::EmptyToken,
                };
            }
        }
    }
    match state {
        ScanState::Word(scanned) => Ok(scanned.output),
        ScanState::Start | ScanState::Separator(_) | ScanState::EmptyToken => {
            Err(PhonWhitespaceError::EmptyToken)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(raw: &str) -> Result<PhonBody<'_>, Box<dyn std::error::Error>> {
        Ok(PhonBody::new(raw).map_err(|error| format!("a nonempty test body: {error:?}"))?)
    }

    /// The token texts of `raw`, or the tokenizer's own refusal (the inner
    /// result); the outer error is a fixture that is not a body.
    fn texts(
        raw: &str,
    ) -> Result<Result<Vec<&str>, PhonWhitespaceError>, Box<dyn std::error::Error>> {
        Ok(phon_tokens(body(raw)?)
            .map(|tokens| tokens.into_iter().map(PhonToken::as_str).collect()))
    }

    /// Guards: Tokens from spaces and continuation borrow the exact original body slices.
    /// Kind: measurement
    /// Not a type: `PhonBody` and `PhonToken` admit nonempty source slices and section grammars retain
    ///   nonempty results. The lifetime prevents dangling text while correct slice selection and
    ///   pointer reuse remain measured behavior. Selection must also preserve the actual word index
    ///   and body-relative byte range after the physical continuation bytes.
    /// State: none
    /// Concurrency: none
    #[test]
    fn tokens_are_slices_of_the_body() -> Result<(), Box<dyn std::error::Error>> {
        let body = String::from("ka ta\n\tpa");
        let tokens = phon_tokens(PhonBody::new(&body)?)?;
        assert_eq!(tokens.len(), 3);
        assert!(std::ptr::eq(tokens[0].as_str(), &raw const body[0..2]));
        assert!(std::ptr::eq(tokens[1].as_str(), &raw const body[3..5]));
        assert!(std::ptr::eq(tokens[2].as_str(), &raw const body[7..9]));
        for (index, expected) in [(0, 0..2), (1, 3..5), (2, 7..9)] {
            let selected = PhonBody::new(&body)?
                .word_at(expected.start)?
                .ok_or("`value` was None")?;
            assert_eq!(selected.index(), index);
            assert_eq!(selected.span().to_range(), expected);
            assert!(std::ptr::eq(selected.as_str(), &raw const body[expected]));
        }
        assert!(PhonBody::new(&body)?.word_at(usize::MAX)?.is_none());
        Ok(())
    }

    /// Guards: Logical tokenization accepts one space or CHAT continuation and retains other inline
    ///   whitespace. Cursor selection retains each second word after its continuation indentation.
    /// Kind: boundary
    /// Not a type: `PhonBody` and `PhonToken` admit nonempty source slices and section grammars retain
    ///   nonempty results. The physical external bytes must determine exact token boundaries.
    /// State: none
    /// Concurrency: none
    #[test]
    fn one_space_or_one_continuation_separates_tokens() -> Result<(), Box<dyn std::error::Error>> {
        assert_eq!(texts("a")?, Ok(vec!["a"]));
        assert_eq!(texts("a b")?, Ok(vec!["a", "b"]));
        // A continuation alone, after one space, with indentation, or doubled.
        for body in ["a\n\tb", "a \n\tb", "a\r\n\t  b", "a\n\n\tb", "a\n\t\n\tb"] {
            assert_eq!(texts(body)?, Ok(vec!["a", "b"]), "{body:?}");
            let selected = PhonBody::new(body)?
                .word_at(body.len() - 1)?
                .ok_or("`value` was None")?;
            assert_eq!(selected.index(), 1);
            assert_eq!(selected.as_str(), "b");
            assert_eq!(selected.span().to_range(), body.len() - 1..body.len());
        }
        // Other inline characters stay in their token.
        assert_eq!(texts("a\tb c\u{00a0}d")?, Ok(vec!["a\tb", "c\u{00a0}d"]));
        Ok(())
    }

    /// Guards: Empty tokens and invalid continuation sequences retain distinct lexical refusals.
    /// Kind: boundary
    /// Not a type: `PhonBody` and `PhonToken` admit nonempty source slices and section grammars retain
    ///   nonempty results. The admitted token type cannot classify unproved separator sequences or
    ///   choose failure precedence. Errors following an otherwise selected word must refuse the
    ///   complete body before any source position escapes.
    /// State: none
    /// Concurrency: none
    #[test]
    fn empty_tokens_and_bad_continuations_are_refused() -> Result<(), Box<dyn std::error::Error>> {
        assert_eq!(
            body("a  b")?
                .word_at(0)
                .err()
                .ok_or("expected an error, found a success")?,
            PhonWhitespaceError::EmptyToken
        );
        assert_eq!(
            body("a b\nc")?
                .word_at(0)
                .err()
                .ok_or("expected an error, found a success")?,
            PhonWhitespaceError::InvalidContinuation
        );
        for body in [" a", "a ", "a  b", " ", "\n\ta", "a\n\t", "a  \n\tb"] {
            assert_eq!(
                texts(body)?,
                Err(PhonWhitespaceError::EmptyToken),
                "{body:?}"
            );
        }
        for body in ["a\nb", "a\n b", "a\r", "a\n", "a  b\nc"] {
            assert_eq!(
                texts(body)?,
                Err(PhonWhitespaceError::InvalidContinuation),
                "{body:?}"
            );
        }
        Ok(())
    }

    /// Guards: Single-token admission agrees with body division and refuses separated raw text.
    /// Kind: contract
    /// Not a type: `PhonBody` and `PhonToken` admit nonempty source slices and section grammars retain
    ///   nonempty results. The two raw ingress adapters must agree on the exact separator alphabet.
    /// State: none
    /// Concurrency: none
    #[test]
    fn a_single_token_is_admitted_by_the_same_division() -> Result<(), Box<dyn std::error::Error>> {
        assert_eq!(PhonToken::single("ka").map(PhonToken::as_str), Ok("ka"));
        assert_eq!(PhonToken::single(""), Err(PhonTokenError::Empty));
        for text in ["k a", " ka", "ka ", "k\n\ta", "k\na", " ", "\r"] {
            assert_eq!(
                PhonToken::single(text),
                Err(PhonTokenError::Separated),
                "{text:?}"
            );
        }
        // A text is one token exactly when the body division makes it one.
        for text in ["ka", "k\ta", "k\u{00a0}a", "k a", "ka ", "k\n\ta"] {
            let divided = texts(text)?;
            assert_eq!(
                PhonToken::single(text).map(PhonToken::as_str).ok(),
                divided
                    .ok()
                    .filter(|tokens| tokens.len() == 1)
                    .map(|tokens| tokens[0]),
                "{text:?}"
            );
        }
        Ok(())
    }
}
