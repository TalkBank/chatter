//! Shared bracketed-content model used by groups, quotations, and related tiers.
//!
//! CHAT reference anchors:
//! - [Group](https://talkbank.org/0info/manuals/CHAT.html#Group)
//! - [Quotation](https://talkbank.org/0info/manuals/CHAT.html#Quotation)
//! - [Phonological coding](https://talkbank.org/0info/manuals/CHAT.html#Phonological_Coding)
//! - [Sign language coding](https://talkbank.org/0info/manuals/CHAT.html#SignLanguage)

use super::{
    Action, Annotated, Event, LongFeatureBegin, LongFeatureEnd, NonvocalBegin, NonvocalEnd,
    NonvocalSimple, OtherSpokenEvent, OverlapPoint, Pause, ReplacedWord, Separator,
    UnderlineMarker, Word, WriteChat,
};
use crate::model::NonEmptyVec;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::ops::Deref;
use talkbank_derive::{SemanticEq, SpanShift};

/// Token variants allowed inside bracketed constructs.
///
/// Shared across regular groups, phonological/sign groups, and quotations so
/// parsing and serialization logic can treat nested payloads consistently.
///
/// # CHAT Format Examples
///
/// **Regular group with retracing:**
/// ```text
/// *CHI: <I want> [/] I need cookie .
/// ```
///
/// **Phonological group:**
/// ```text
/// *CHI: hello ‹hɛloʊ› !
/// ```
///
/// **Sign group:**
/// ```text
/// *CHI: 〔wave goodbye〕 .
/// ```
///
/// **Quotation:**
/// ```text
/// *CHI: "I said hello" .
/// ```
///
/// **Nested structures:**
/// ```text
/// *CHI: <I <really> [/] really want it> [/] I need it .
/// ```
///
/// # Allowed Content
///
/// Unlike main tier content, bracketed content has some restrictions:
/// - Groups inside brackets MUST have scoped annotations (e.g., `[/]`, `[//]`)
/// - Bare actions (without annotations) are rare but allowed
/// - All CA markers (overlaps, separators) are allowed
///
/// # References
///
/// - [Group](https://talkbank.org/0info/manuals/CHAT.html#Group)
/// - [Phonological Coding](https://talkbank.org/0info/manuals/CHAT.html#Phonological_Coding)
/// - [Sign Language Coding](https://talkbank.org/0info/manuals/CHAT.html#Sign_Language)
/// - [Quotation](https://talkbank.org/0info/manuals/CHAT.html#Quotation)
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum BracketedItem {
    /// Bare word with NO brackets
    /// Boxed to keep enum size bounded.
    Word(Box<Word>),
    /// Word WITH scoped annotations (e.g., "hello [* m]", "hello [= greeting]")
    /// Boxed to reduce enum size (216 bytes → 8 bytes)
    #[serde(rename = "annotated_word")]
    AnnotatedWord(Box<Annotated<Word>>),
    /// Replaced word - word with [: replacement] (e.g., "hello [: world]")
    /// Boxed to reduce enum size (248 bytes → 8 bytes)
    #[serde(rename = "replaced_word")]
    ReplacedWord(Box<ReplacedWord>),
    /// Event (e.g., &=laughs)
    Event(Event),
    /// Event WITH scoped annotations
    #[serde(rename = "annotated_event")]
    AnnotatedEvent(Annotated<Event>),
    /// Pause (e.g., (.), (1.5))
    Pause(Pause),
    /// Action (e.g., 0) - bare action without annotations (rare)
    Action(Action),
    /// Action WITH scoped annotations (e.g., <0 [= ! whining]>)
    #[serde(rename = "annotated_action")]
    AnnotatedAction(Annotated<Action>),
    /// Group `<...>` with NO annotations, nested inside other bracketed
    /// content.
    ///
    /// The mirror of `UtteranceContent::Action`, missing for the same reason
    /// and found the same day: without it, an unannotated nested group had to
    /// become an `AnnotatedGroup` carrying an empty list, and the re2c
    /// converter said so in a comment rather than being able to fix it. With
    /// `AnnotatedContentAnnotations` non-empty by construction, that spelling
    /// no longer exists, so this variant has to.
    ///
    /// The two content enums are now symmetric: every annotatable construct
    /// has a bare and an annotated form on both sides.
    Group(super::Group),
    /// Nested regular group `<...>` WITH scoped annotations (non-retrace only).
    #[serde(rename = "annotated_group")]
    AnnotatedGroup(Annotated<super::Group>),
    /// Nested retraced content, words the speaker said then corrected.
    Retrace(Box<super::Retrace>),
    /// Retraced content carrying scoped annotations written AFTER its marker.
    ///
    /// See `UtteranceContent::AnnotatedRetrace`; the two enums mirror each
    /// other and a shape legal on the tier is legal inside brackets.
    #[serde(rename = "annotated_retrace")]
    AnnotatedRetrace(Box<Annotated<super::Retrace>>),
    /// Nested phonological group ‹...›
    #[serde(rename = "pho_group")]
    PhoGroup(super::PhoGroup),
    /// Nested sign group 〔...〕
    #[serde(rename = "sin_group")]
    SinGroup(super::SinGroup),
    /// Nested quotation "..."
    Quotation(super::Quotation),

    /// A quotation carrying its own scoped annotations.
    ///
    /// Parallel to `AnnotatedGroup` above, and required for the same reason:
    /// `content_item` admits a quotation with annotations since 2026-08-26,
    /// and `contents` is what a group encloses, so a quoted phrase retraced
    /// inside a group is representable in the CST. Without this variant its
    /// annotations would have nowhere to land and would be dropped on the way
    /// into the model.
    #[serde(rename = "annotated_quotation")]
    AnnotatedQuotation(Annotated<super::Quotation>),
    /// Overlap point marker (CA transcription: ⌊, ⌋, ⌈, ⌉)
    #[serde(rename = "overlap_point")]
    OverlapPoint(OverlapPoint),
    /// Separator (commas, etc. used in CA transcription)
    /// Canonicalized output always has a space before the separator
    Separator(Separator),
    /// Internal bullet/timestamp within group
    #[serde(rename = "internal_bullet")]
    InternalBullet(super::BulletState),
    /// Freecode - free-form inline annotation (e.g., `[^ comment]`)
    Freecode(super::Freecode),
    /// A stretch neither parser could read, kept as written (E316).
    /// Recovery-only: omitted from the valid-transcript schema.
    #[schemars(skip)]
    Unreadable(super::UnreadableContent),
    /// Annotation source with no preceding host inside this group.
    #[serde(rename = "orphan_annotation")]
    /// Recovery only: validation always refuses it, so the public schema,
    /// which describes valid transcripts, omits it.
    #[schemars(skip)]
    OrphanAnnotation(super::OrphanAnnotation),
    /// Long feature begin marker (&{l=LABEL)
    #[serde(rename = "long_feature_begin")]
    LongFeatureBegin(LongFeatureBegin),
    /// Long feature end marker (&}l=LABEL)
    #[serde(rename = "long_feature_end")]
    LongFeatureEnd(LongFeatureEnd),
    /// Underline begin marker (\u0002\u0001)
    #[serde(rename = "underline_begin")]
    UnderlineBegin(UnderlineMarker),
    /// Underline end marker (\u0002\u0002)
    #[serde(rename = "underline_end")]
    UnderlineEnd(UnderlineMarker),
    /// Nonvocal scope begin marker (&{n=LABEL)
    #[serde(rename = "nonvocal_begin")]
    NonvocalBegin(NonvocalBegin),
    /// Nonvocal scope end marker (&}n=LABEL)
    #[serde(rename = "nonvocal_end")]
    NonvocalEnd(NonvocalEnd),
    /// Nonvocal simple marker (&{n=LABEL})
    #[serde(rename = "nonvocal_simple")]
    NonvocalSimple(NonvocalSimple),
    /// Other spoken event (&*SPEAKER:word) - someone else speaking in background
    #[serde(rename = "other_spoken_event")]
    OtherSpokenEvent(OtherSpokenEvent),
}

impl WriteChat for BracketedItem {
    /// Serializes one bracket-internal item in its canonical CHAT surface form.
    fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        match self {
            Self::Word(word) => word.write_chat(w),
            Self::AnnotatedWord(ann) => ann.write_chat(w),
            Self::ReplacedWord(rw) => rw.write_chat(w),
            Self::Event(event) => event.write_chat(w),
            Self::AnnotatedEvent(ann) => ann.write_chat(w),
            Self::Pause(pause) => pause.write_chat(w),
            Self::Action(action) => action.write_chat(w),
            Self::AnnotatedAction(ann) => ann.write_chat(w),
            Self::Group(group) => group.write_chat(w),
            Self::AnnotatedGroup(ann) => ann.write_chat(w),
            Self::PhoGroup(pho) => pho.write_chat(w),
            Self::SinGroup(sin) => sin.write_chat(w),
            Self::Quotation(quot) => quot.write_chat(w),
            Self::AnnotatedQuotation(ann) => ann.write_chat(w),
            Self::OverlapPoint(marker) => marker.write_chat(w),
            Self::Separator(sep) => sep.write_chat(w),
            Self::InternalBullet(bullet) => bullet.write_chat(w),
            Self::Freecode(freecode) => freecode.write_chat(w),
            Self::OrphanAnnotation(raw) => raw.write_chat(w),
            Self::Unreadable(stretch) => stretch.write_chat(w),
            Self::LongFeatureBegin(marker) => marker.write_chat(w),
            Self::LongFeatureEnd(marker) => marker.write_chat(w),
            Self::UnderlineBegin(_) => {
                w.write_char('\u{0002}')?;
                w.write_char('\u{0001}')
            }
            Self::UnderlineEnd(_) => {
                w.write_char('\u{0002}')?;
                w.write_char('\u{0002}')
            }
            Self::NonvocalBegin(marker) => marker.write_chat(w),
            Self::NonvocalEnd(marker) => marker.write_chat(w),
            Self::NonvocalSimple(marker) => marker.write_chat(w),
            Self::Retrace(retrace) => retrace.write_chat(w),
            // `Annotated<T>` writes `inner` then each annotation, which IS the
            // post-marker position, so no special case is needed here.
            Self::AnnotatedRetrace(annotated) => annotated.write_chat(w),
            Self::OtherSpokenEvent(event) => event.write_chat(w),
        }
    }
}

/// Shared payload container for bracketed constructs.
///
/// Keeps nested item ordering exactly as parsed so roundtrip serialization
/// preserves original grouping layout.
///
/// # CHAT Format Examples
///
/// **Regular group content:**
/// ```text
/// <I want>         → BracketedContent { content: [Word("I"), Word("want")] }
/// ```
///
/// **Phonological group content:**
/// ```text
/// ‹hɛloʊ›          → BracketedContent { content: [Word("hɛloʊ")] }
/// ```
///
/// **Quotation content:**
/// ```text
/// "hello there"    → BracketedContent { content: [Word("hello"), Word("there")] }
/// ```
///
/// **Complex nested content:**
/// ```text
/// <I <really> want it>  → BracketedContent with nested AnnotatedGroup
/// ```
///
/// # Usage
///
/// This type is used internally by `Group`, `PhoGroup`, `SinGroup`, and `Quotation`
/// to store their content. It provides methods for checking emptiness and length,
/// and implements `WriteChat` for CHAT format serialization.
///
/// # References
///
/// - [Group](https://talkbank.org/0info/manuals/CHAT.html#Group)
/// - [Phonological Coding](https://talkbank.org/0info/manuals/CHAT.html#Phonological_Coding)
/// - [Sign Language Coding](https://talkbank.org/0info/manuals/CHAT.html#Sign_Language)
/// - [Quotation](https://talkbank.org/0info/manuals/CHAT.html#Quotation)
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift)]
pub struct BracketedContent {
    /// Ordered bracket-internal items.
    pub content: BracketedItems,
}

impl BracketedContent {
    /// Wraps bracket-internal items as bracketed payload content. A
    /// bracketed construct encloses at least one item, so the items are
    /// nonempty by type: `<>`, `""` and an empty retrace group cannot be
    /// built.
    #[must_use]
    pub fn new(content: NonEmptyVec<BracketedItem>) -> Self {
        Self {
            content: BracketedItems(content),
        }
    }

    /// The first freecode of content that holds freecodes and nothing else.
    ///
    /// A freecode `[^ text]` is a note at the place it is written, so it may
    /// stand anywhere in a group, first included. It is not material: a
    /// group whose every item is a freecode encloses nothing. This is the
    /// one answer to "does this group hold anything", for the validation
    /// that reports such a group.
    #[must_use]
    pub fn only_freecodes(&self) -> Option<&super::Freecode> {
        let mut first = None;
        for item in &self.content {
            match item {
                BracketedItem::Freecode(code) => {
                    first.get_or_insert(code);
                }
                BracketedItem::Word(_)
                | BracketedItem::AnnotatedWord(_)
                | BracketedItem::ReplacedWord(_)
                | BracketedItem::Event(_)
                | BracketedItem::AnnotatedEvent(_)
                | BracketedItem::Pause(_)
                | BracketedItem::Action(_)
                | BracketedItem::AnnotatedAction(_)
                | BracketedItem::Group(_)
                | BracketedItem::AnnotatedGroup(_)
                | BracketedItem::Retrace(_)
                | BracketedItem::AnnotatedRetrace(_)
                | BracketedItem::PhoGroup(_)
                | BracketedItem::SinGroup(_)
                | BracketedItem::Quotation(_)
                | BracketedItem::AnnotatedQuotation(_)
                | BracketedItem::OverlapPoint(_)
                | BracketedItem::Separator(_)
                | BracketedItem::InternalBullet(_)
                | BracketedItem::Unreadable(_)
                | BracketedItem::OrphanAnnotation(_)
                | BracketedItem::LongFeatureBegin(_)
                | BracketedItem::LongFeatureEnd(_)
                | BracketedItem::UnderlineBegin(_)
                | BracketedItem::UnderlineEnd(_)
                | BracketedItem::NonvocalBegin(_)
                | BracketedItem::NonvocalEnd(_)
                | BracketedItem::NonvocalSimple(_)
                | BracketedItem::OtherSpokenEvent(_) => return None,
            }
        }
        first
    }

    /// Returns number of bracket-internal items.
    #[must_use]
    pub fn len(&self) -> std::num::NonZeroUsize {
        self.content.len()
    }
}

impl WriteChat for BracketedContent {
    /// Serializes bracket-internal content only (without surrounding bracket chars).
    fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        // The container owns separators. A first item has no predecessor,
        // including when it is a timing bullet on an invalid main tier.
        self.content.first().write_chat(w)?;
        for item in self.content.rest() {
            w.write_char(' ')?;
            item.write_chat(w)?;
        }
        Ok(())
    }
}

/// Collection of items inside a bracketed construct.
///
/// References:
/// - <https://talkbank.org/0info/manuals/CHAT.html#Group_Scopes>
/// - <https://talkbank.org/0info/manuals/CHAT.html#QuotationFollows_Linker>
///
/// Nonempty by type: every bracketed construct encloses at least one item.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift)]
#[serde(transparent)]
#[schemars(transparent)]
pub struct BracketedItems(NonEmptyVec<BracketedItem>);

impl BracketedItems {
    /// Wraps a nonempty run of bracket items.
    #[must_use]
    pub const fn new(items: NonEmptyVec<BracketedItem>) -> Self {
        Self(items)
    }

    /// Borrows the items.
    #[must_use]
    pub fn as_slice(&self) -> &[BracketedItem] {
        self.0.as_slice()
    }

    /// The first item, which every bracketed construct has.
    #[must_use]
    pub fn first(&self) -> &BracketedItem {
        self.0.first()
    }

    /// How many items there are: at least one.
    #[must_use]
    pub const fn len(&self) -> std::num::NonZeroUsize {
        self.0.nonzero_len()
    }

    /// Every item after the first.
    #[must_use]
    pub fn rest(&self) -> &[BracketedItem] {
        &self.0.as_slice()[1..]
    }

    /// Borrows the items for element mutation. A slice, so the run cannot
    /// be emptied through it.
    pub fn as_mut_slice(&mut self) -> &mut [BracketedItem] {
        self.0.as_mut_slice()
    }

    /// Replace the items with `rewrite` of them, in place, keeping them
    /// nonempty.
    pub(crate) fn rewrite(
        &mut self,
        rewrite: impl FnOnce(NonEmptyVec<BracketedItem>) -> NonEmptyVec<BracketedItem>,
    ) {
        self.0.rewrite(rewrite);
    }

    /// Consumes the wrapper and returns the nonempty items.
    #[must_use]
    pub fn into_non_empty(self) -> NonEmptyVec<BracketedItem> {
        self.0
    }

    /// Consumes the wrapper and returns the owned items.
    #[must_use]
    pub fn into_vec(self) -> Vec<BracketedItem> {
        self.0.into_vec()
    }
}

impl Deref for BracketedItems {
    type Target = [BracketedItem];

    /// Borrows the items as a slice.
    fn deref(&self) -> &Self::Target {
        self.0.as_slice()
    }
}

impl From<NonEmptyVec<BracketedItem>> for BracketedItems {
    /// Wraps nonempty bracketed items without copying.
    fn from(items: NonEmptyVec<BracketedItem>) -> Self {
        Self(items)
    }
}

impl<'a> IntoIterator for &'a BracketedItems {
    type Item = &'a BracketedItem;
    type IntoIter = std::slice::Iter<'a, BracketedItem>;

    /// Iterates immutably over bracketed items.
    fn into_iter(self) -> Self::IntoIter {
        self.0.as_slice().iter()
    }
}

impl<'a> IntoIterator for &'a mut BracketedItems {
    type Item = &'a mut BracketedItem;
    type IntoIter = std::slice::IterMut<'a, BracketedItem>;

    /// Iterates mutably over bracketed items.
    fn into_iter(self) -> Self::IntoIter {
        self.0.as_mut_slice().iter_mut()
    }
}

impl IntoIterator for BracketedItems {
    type Item = BracketedItem;
    type IntoIter = std::vec::IntoIter<BracketedItem>;

    /// Consumes the wrapper and yields owned bracketed items.
    fn into_iter(self) -> Self::IntoIter {
        self.0.into_vec().into_iter()
    }
}

impl crate::validation::Validate for BracketedItems {
    /// Bracket-structure validation runs at enclosing group/utterance boundaries.
    fn validate(
        &self,
        _context: &crate::validation::ValidationContext,
        _errors: &impl crate::ErrorSink,
    ) {
    }
}
