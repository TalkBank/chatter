//! Source spacing at main-tier leaf boundaries, bracketed codes and terminators.

#![deny(clippy::wildcard_enum_match_arm)]

mod adjacent;

use crate::model::{BracketedContent, BracketedItem, Utterance, UtteranceContent, Word};
use crate::{ErrorCode, ErrorSink, ParseError};

/// The byte offset where a located closing code ends. Only a located item
/// produces one, so an unlocated constructed node is never diagnosed for
/// adjacency; `Location` carries that distinction, and nothing about the
/// offset's value (zero included) has to stand in for it.
#[derive(Clone, Copy)]
struct CodeEnd(usize);

impl CodeEnd {
    /// The end of a located item; an unlocated item cannot be glued to.
    fn from_location(location: crate::Location) -> Option<Self> {
        location.span().map(|span| Self(span.end()))
    }

    fn check_following(self, word: &Word, errors: &impl ErrorSink) {
        let end = self.0;
        if word.location.span().is_some_and(|span| span.start() == end) {
            let location = crate::Span::new(end, end);
            errors.report(
                ParseError::at_span(
                    ErrorCode::CodeGluedToFollowingContent,
                    location,
                    "Bracketed code must be separated from the following word by a space",
                )
                .with_suggestion("Add a space after the closing bracket"),
            );
        }
    }
}

/// One item's spacing evidence and enclosed sequence, projected together from
/// that item. Private producers prevent pairing another item's boundary with
/// its children. A word may also end in an annotation; these are separate axes.
struct CodeSpacing<'a> {
    word: Option<&'a Word>,
    end: Option<CodeEnd>,
    /// Where a freecode starts: a freecode also takes a space after a
    /// preceding code (`[: chirp][^ c]`).
    freecode_start: Option<usize>,
    enclosed: Option<&'a BracketedContent>,
}

trait CodeSpacingSource {
    fn code_spacing(&self) -> CodeSpacing<'_>;
}

// The two content enums share the same spacing policy. One exhaustive mapping
// generates both projections; adding a variant to either requires a decision.
macro_rules! impl_code_spacing {
    ($content:ty) => {
        impl CodeSpacingSource for $content {
            fn code_spacing(&self) -> CodeSpacing<'_> {
                let (word, end, freecode_start) = match self {
                    Self::Word(word) => (Some(word.as_ref()), None, None),
                    Self::AnnotatedWord(annotated) => (
                        Some(&annotated.inner),
                        CodeEnd::from_location(annotated.location),
                        None,
                    ),
                    // The source wrapper includes the replacement and any
                    // trailing scoped annotations, not just the spoken word.
                    Self::ReplacedWord(replaced) => (
                        Some(&replaced.word),
                        CodeEnd::from_location(replaced.location),
                        None,
                    ),
                    Self::Retrace(retrace) => {
                        (None, CodeEnd::from_location(retrace.location), None)
                    }
                    Self::AnnotatedRetrace(annotated) => {
                        (None, CodeEnd::from_location(annotated.location), None)
                    }
                    Self::AnnotatedGroup(annotated) => {
                        (None, CodeEnd::from_location(annotated.location), None)
                    }
                    Self::AnnotatedEvent(annotated) => {
                        (None, CodeEnd::from_location(annotated.location), None)
                    }
                    Self::AnnotatedAction(annotated) => {
                        (None, CodeEnd::from_location(annotated.location), None)
                    }
                    Self::AnnotatedQuotation(annotated) => {
                        (None, CodeEnd::from_location(annotated.location), None)
                    }
                    // A freecode is a bracketed code like an annotation:
                    // the word after it takes a space.
                    Self::Freecode(freecode) => (
                        None,
                        CodeEnd::from_location(freecode.location),
                        freecode.location.span().map(|span| span.start()),
                    ),
                    Self::Action(_)
                    | Self::Event(_)
                    | Self::Pause(_)
                    | Self::Group(_)
                    | Self::PhoGroup(_)
                    | Self::SinGroup(_)
                    | Self::Quotation(_)
                    | Self::OrphanAnnotation(_)
                    | Self::Unreadable(_)
                    | Self::Separator(_)
                    | Self::OverlapPoint(_)
                    | Self::InternalBullet(_)
                    | Self::LongFeatureBegin(_)
                    | Self::LongFeatureEnd(_)
                    | Self::UnderlineBegin(_)
                    | Self::UnderlineEnd(_)
                    | Self::NonvocalBegin(_)
                    | Self::NonvocalEnd(_)
                    | Self::NonvocalSimple(_)
                    | Self::OtherSpokenEvent(_) => (None, None, None),
                };
                CodeSpacing {
                    word,
                    end,
                    freecode_start,
                    enclosed: self.structure().enclosed(),
                }
            }
        }
    };
}

impl_code_spacing!(UtteranceContent);
impl_code_spacing!(BracketedItem);

/// Check neighbors within one owning sequence. Recursive calls start a fresh
/// predecessor state: an outer wrapper is never adjacent to its own first word.
fn check_code_sequence(items: &[impl CodeSpacingSource], errors: &impl ErrorSink) {
    let mut previous: Option<CodeEnd> = None;
    for item in items {
        let spacing = item.code_spacing();
        if let (Some(end), Some(word)) = (previous, spacing.word) {
            end.check_following(word, errors);
        }
        if let (Some(CodeEnd(end)), Some(start)) = (previous, spacing.freecode_start)
            && end == start
        {
            errors.report(
                ParseError::at_span(
                    ErrorCode::CodeGluedToFollowingContent,
                    crate::Span::new(end, end),
                    "Bracketed code must be separated from the following code by a space",
                )
                .with_suggestion("Add a space after the closing bracket"),
            );
        }
        if let Some(enclosed) = spacing.enclosed {
            check_code_sequence(enclosed.content.as_slice(), errors);
        }
        previous = spacing.end;
    }
}

/// Validate leaf spacing and punctuation, bracket-code spacing, and
/// plus-terminator adjacency in the established reporting order.
pub(crate) fn check_spacing(utterance: &Utterance, errors: &impl ErrorSink) {
    adjacent::observe(utterance).report(errors);
}

/// E776: a `+` terminator (`+/.`, `+...`, ...) must not touch the word
/// before it (`tower+/.`). Fires when the terminator's span starts where the
/// utterance's last item, a word, ends. Only that item can touch the
/// terminator: any other last item (a pause, a bullet, a group, quotation
/// or retrace, whose closing delimiter or annotation comes last) breaks the
/// adjacency, so nothing is walked. The plain `.`, `?`, `!` may touch a
/// word ([`crate::model::TerminatorSpacing`]). Unlocated terminators and words
/// are never diagnosed.
fn check_plus_terminator_glued_to_word(utterance: &Utterance, errors: &impl ErrorSink) {
    let content = &utterance.main.content;
    let Some(terminator) = &content.terminator else {
        return;
    };
    match terminator.spacing() {
        crate::model::TerminatorSpacing::MayTouchWord => return,
        crate::model::TerminatorSpacing::NeedsSpaceBeforeIt => {}
    }
    let Some(terminator_span) = terminator.location().span() else {
        return;
    };
    use crate::model::UtteranceContent as C;
    let last_word = content.content.last().and_then(|item| match item {
        C::Word(word) => word.location.span(),
        // The original word's span: the replacement follows it.
        C::ReplacedWord(replaced) => replaced.word.location.span(),
        // Each of these ends with something other than a word: an
        // annotation, a closing delimiter, or no word at all.
        C::AnnotatedWord(_)
        | C::Event(_)
        | C::AnnotatedEvent(_)
        | C::Pause(_)
        | C::Group(_)
        | C::AnnotatedGroup(_)
        | C::AnnotatedQuotation(_)
        | C::Retrace(_)
        | C::AnnotatedRetrace(_)
        | C::PhoGroup(_)
        | C::SinGroup(_)
        | C::Quotation(_)
        | C::Action(_)
        | C::AnnotatedAction(_)
        | C::Freecode(_)
        | C::OrphanAnnotation(_)
        | C::Unreadable(_)
        | C::Separator(_)
        | C::OverlapPoint(_)
        | C::InternalBullet(_)
        | C::LongFeatureBegin(_)
        | C::LongFeatureEnd(_)
        | C::UnderlineBegin(_)
        | C::UnderlineEnd(_)
        | C::NonvocalBegin(_)
        | C::NonvocalEnd(_)
        | C::NonvocalSimple(_)
        | C::OtherSpokenEvent(_) => None,
    });
    if last_word.map(|span| span.end()) == Some(terminator_span.start()) {
        errors.report(
            ParseError::at_span(
                ErrorCode::PlusTerminatorGluedToWord,
                terminator_span,
                "A terminator that begins with '+' must be separated from the word before it by a space",
            )
            .with_suggestion("Add a space before the terminator"),
        );
    }
}
