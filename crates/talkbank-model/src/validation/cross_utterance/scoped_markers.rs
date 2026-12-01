//! Cross-utterance balance checks for scoped begin/end markers.
//!
//! This module validates:
//! - LongFeatureBegin/End markers (&{l=LABEL / &}l=LABEL)
//! - NonvocalBegin/End markers (&{n=LABEL / &}n=LABEL)
//!
//! Both types can span multiple utterances and must have matching labels.
//!
//! The third scoped family, underline (`␂␁`/`␂␂`, E356/E357), is NOT merged in
//! yet, and the honest reason is narrower than it first looks. Being
//! within-utterance rather than across-file, and carrying no label, are both
//! properties of the ACCUMULATOR, not of the traversal: one is where you reset
//! the stack, the other is `Vec<Span>` instead of `Vec<(&str, crate::Location)>`.
//!
//! The real obstacle is that underline markers can appear INSIDE a word, and
//! [`walk_content`] emits `ContentItem::Word` without descending into
//! `word.content()`, so word-internal markers are invisible to every consumer of
//! that walker. That is a gap in the walker rather than a property of
//! underline, and closing it (a `ContentItem` variant for word-internal
//! underline markers, plus descent into a replacement's words) would let all
//! three families share this one algorithm.
//!
//! Until then `validation::utterance::underline` keeps its own ~250-line
//! descent over the same seven containers, kept in step with this one by
//! inspection alone. That is exactly the arrangement that produced the spurious
//! E359 above, so it is a to-do and not a design. Nor is that copy fully
//! exhaustive: its word-content loop ends in `_ => {}`, which no ratchet
//! currently sees.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Group_Scopes>

#![deny(clippy::wildcard_enum_match_arm)]

use super::FileUtterances;
use crate::alignment::helpers::{ContentItem, walk_content};
use crate::{ErrorCode, ErrorSink, ParseError};

/// A family of labelled scoped markers whose begins and ends balance over a file.
///
/// Long features and nonvocals differ in exactly three things: which content
/// variants carry them, which two codes they report, and one letter in their
/// messages. Everything else, the LIFO-per-label matching, the traversal, the
/// unclosed-scope sweep, is common, so it is written once and selected by this
/// enum.
///
/// It is written once BECAUSE it was written twice. Until 2026-08-08 these were
/// two copies of one loop, and both copies carried the same defect: each walked
/// only the top level of the main tier and matched with `_ => {}`, so a begin
/// marker inside a group, retrace or quotation was never recorded. That failed
/// in both directions on valid CHAT. A nested begin paired with a top-level end
/// reported a SPURIOUS E359/E368 against a correct transcript, and a nested end
/// was silently missed. One algorithm cannot drift from itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ScopeFamily {
    /// `&{l=LABEL` ... `&}l=LABEL`, reported as E358 / E359.
    LongFeature,
    /// `&{n=LABEL` ... `&}n=LABEL`, reported as E367 / E368.
    Nonvocal,
}

struct ScopeDescription {
    noun: &'static str,
    sigil: char,
    unmatched_begin: ErrorCode,
    unmatched_end: ErrorCode,
}

impl ScopeFamily {
    const fn description(self) -> ScopeDescription {
        match self {
            Self::LongFeature => ScopeDescription {
                noun: "long feature",
                sigil: 'l',
                unmatched_begin: ErrorCode::UnmatchedLongFeatureBegin,
                unmatched_end: ErrorCode::UnmatchedLongFeatureEnd,
            },
            Self::Nonvocal => ScopeDescription {
                noun: "nonvocal",
                sigil: 'n',
                unmatched_begin: ErrorCode::UnmatchedNonvocalBegin,
                unmatched_end: ErrorCode::UnmatchedNonvocalEnd,
            },
        }
    }
}

/// An occurrence in the source that opens or closes a scope.
struct ScopePosition<'source> {
    label: &'source str,
    location: crate::Location,
}

enum ScopeEvent<'source> {
    Begin(ScopePosition<'source>),
    End(ScopePosition<'source>),
}

/// One scoped-marker occurrence, with its family already resolved.
struct ScopeMarker<'source> {
    family: ScopeFamily,
    event: ScopeEvent<'source>,
}

/// Classify a walked content item as a scoped marker, or as not one.
///
/// Exhaustive on purpose, and this module denies wildcard match arms: adding a
/// scoped-marker variant to [`ContentItem`] without classifying it here is a
/// hard error. Authored CHAT demonstrates which written spellings are
/// paired within each family.
///
/// Note where that guarantee lives. `wildcard_enum_match_arm` is a CLIPPY lint,
/// so it fires in CI's clippy pass and NOT under `cargo test`; a local green
/// test run says nothing about it. Verified by replacing the arms below with a
/// bare `_ => None` and watching clippy fail, because a guard nobody has seen
/// fail is a guard nobody knows runs.
///
/// `NonvocalSimple` (`&{n=LABEL}`) is listed with the non-markers deliberately:
/// it opens and closes in one token, so it must NOT push a scope. Treating it
/// as a begin would report every one of them as unclosed.
fn classify<'a>(item: &ContentItem<'a>) -> Option<ScopeMarker<'a>> {
    match item {
        ContentItem::LongFeatureBegin(begin) => Some(ScopeMarker {
            family: ScopeFamily::LongFeature,
            event: ScopeEvent::Begin(ScopePosition {
                label: begin.label.as_str(),
                location: begin.location,
            }),
        }),
        ContentItem::LongFeatureEnd(end) => Some(ScopeMarker {
            family: ScopeFamily::LongFeature,
            event: ScopeEvent::End(ScopePosition {
                label: end.label.as_str(),
                location: end.location,
            }),
        }),
        ContentItem::NonvocalBegin(begin) => Some(ScopeMarker {
            family: ScopeFamily::Nonvocal,
            event: ScopeEvent::Begin(ScopePosition {
                label: begin.label.as_str(),
                location: begin.location,
            }),
        }),
        ContentItem::NonvocalEnd(end) => Some(ScopeMarker {
            family: ScopeFamily::Nonvocal,
            event: ScopeEvent::End(ScopePosition {
                label: end.label.as_str(),
                location: end.location,
            }),
        }),
        ContentItem::Word(_)
        | ContentItem::ReplacedWord(_)
        | ContentItem::Separator(_)
        | ContentItem::Event(_)
        | ContentItem::Pause(_)
        | ContentItem::Action(_)
        | ContentItem::OverlapPoint(_)
        | ContentItem::OtherSpokenEvent(_)
        | ContentItem::OrphanAnnotation(_)
        | ContentItem::Unreadable(_)
        | ContentItem::Freecode(_)
        | ContentItem::InternalBullet(_)
        | ContentItem::UnderlineBegin(_)
        | ContentItem::UnderlineEnd(_)
        | ContentItem::NonvocalSimple(_) => None,
    }
}

/// Balance state belongs to one kind of marker. A close consumes the most
/// recent opening with its label or becomes a retained stray closing.
struct ScopeBalance<'source> {
    family: ScopeFamily,
    openings: Vec<ScopePosition<'source>>,
    stray_closings: Vec<ScopePosition<'source>>,
}

impl<'source> ScopeBalance<'source> {
    const fn new(family: ScopeFamily) -> Self {
        Self {
            family,
            openings: Vec::new(),
            stray_closings: Vec::new(),
        }
    }
    fn observe(&mut self, event: ScopeEvent<'source>) {
        match event {
            ScopeEvent::Begin(position) => self.openings.push(position),
            ScopeEvent::End(position) => {
                if let Some(opening) = self
                    .openings
                    .iter()
                    .rposition(|open| open.label == position.label)
                {
                    self.openings.remove(opening);
                } else {
                    self.stray_closings.push(position);
                }
            }
        }
    }

    fn report(self, errors: &impl ErrorSink) {
        let ScopeDescription {
            noun,
            sigil,
            unmatched_begin,
            unmatched_end,
        } = self.family.description();
        for ScopePosition { label, location } in self.stray_closings {
            errors.report(
                ParseError::at_location(
                    unmatched_end,
                    location,
                    format!("Unmatched {noun} end marker for label '{label}'"),
                )
                .with_suggestion(format!(
                    "Add a matching &{{{sigil}={label} marker before this &}}{sigil}={label} marker"
                )),
            );
        }

        for ScopePosition { label, location } in self.openings {
            errors.report(
                ParseError::at_location(
                    unmatched_begin,
                    location,
                    format!(
                        "Unmatched {noun} begin marker: &{{{sigil}={label} without matching &}}{sigil}={label}"
                    ),
                )
                .with_suggestion(format!("Add a matching &}}{sigil}={label} marker")),
            );
        }
    }
}

/// Observe both scope families in one recursive traversal. Only unresolved
/// occurrences survive to the reporting phase, in each family's source order.
pub(super) fn check_scope_balance(utterances: &FileUtterances<'_>, errors: &impl ErrorSink) {
    let mut long_features = ScopeBalance::new(ScopeFamily::LongFeature);
    let mut nonvocal = ScopeBalance::new(ScopeFamily::Nonvocal);

    for utterance in utterances.iter() {
        walk_content(&utterance.main.content.content, None, &mut |item| {
            if let Some(ScopeMarker { family, event }) = classify(&item) {
                match family {
                    ScopeFamily::LongFeature => long_features.observe(event),
                    ScopeFamily::Nonvocal => nonvocal.observe(event),
                }
            }
        });
    }

    long_features.report(errors);
    nonvocal.report(errors);
}
