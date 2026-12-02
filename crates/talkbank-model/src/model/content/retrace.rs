//! Retrace content, words the speaker said then corrected.
//!
//! CHAT uses retrace markers (`[/]`, `[//]`, `[///]`, `[/-]`) to
//! indicate that the preceding content was spoken but then corrected or
//! repeated. Retrace content is excluded from %mor alignment but included
//! in %pho/%sin/%wor (because the material was phonologically produced).
//!
//! # CHAT Format Examples
//!
//! ```text
//! *CHI: <I want> [/] I need cookie .     ← group retrace: "I want" corrected to "I need"
//! *CHI: the [/] the dog .                ← word retrace: "the" repeated
//! *CHI: I [//] he wants it .             ← full retrace: "I" corrected to "he"
//! *CHI: <I go> [/-] I want to go .       ← `[/-]`, what chatter calls Reformulation
//! ```
//!
//! This block used to show `<I want> [///] [//] I need .` as a legal "multiple
//! retrace". It is not: Brian MacWhinney ruled two adjacent markers an error on
//! 2026-08-07 ("clearly a mistake ... It's an error"), and the example is gone
//! rather than corrected because there is no legal form of it.
//!
//! # Type Safety
//!
//! `Retrace` is a first-class `UtteranceContent` variant. This ensures that
//! every `match` on content must explicitly handle retraces, the compiler
//! prevents the bug class where retrace content is accidentally recursed
//! into during word extraction or retokenization.
//!
//! # References
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#Retracing_Scope>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Retracing_Scope>

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talkbank_derive::{SemanticEq, SpanShift};

use crate::model::NonEmptyVec;
use crate::model::content::bracketed::{BracketedContent, BracketedItem};

/// Content that was spoken but then corrected/repeated.
///
/// The type-level distinction from `AnnotatedGroup` ensures that alignment,
/// retokenization, and word extraction can branch on the enum variant
/// instead of inspecting annotation contents at runtime.
///
/// # Ownership
///
/// - `content`, the retraced words (what the speaker said before correcting)
/// - `kind`, what kind of retrace (repetition, correction, reformulation)
///
/// # Annotations are NOT a field here, deliberately
///
/// A content item followed by a run of scoped markers is a left-associative
/// chain: each marker scopes over everything to its left. So an annotation
/// BEFORE the marker annotates the retraced material and belongs inside
/// `content` (as an `Annotated<Group>`), while an annotation AFTER the marker
/// annotates the retrace and belongs on an `Annotated<Retrace>` wrapper.
///
/// A flat `annotations` field on this struct used to hold both, which made the
/// two indistinguishable and silently rewrote `dog [* p:w] [/]` into
/// `dog [/] [* p:w]`, a different claim about which stretch carried the error.
/// See `docs/design/2026-08-07-retrace-model-and-the-lost-marker-position.md`.
#[derive(Clone, Debug, PartialEq, Deserialize, SemanticEq, SpanShift)]
#[serde(try_from = "RetraceWire")]
pub struct Retrace {
    /// What the marker scopes over: one bare item, or a group in angle
    /// brackets. Which of the two is the content's shape, so a bare retrace
    /// of several items cannot be built.
    pub content: RetraceContent,
    /// The CHAT meaning of the written marker.
    pub kind: RetraceKind,
    /// Source span for diagnostics.
    #[semantic_eq(skip)]
    pub location: crate::Location,
    /// The marker's own bytes in the source (`[/]`, `[//]`, `[///]`,
    /// `[/-]`). `location` is the content through this marker, so it cannot
    /// say where the marker alone is; a diagnostic about the marker (E370)
    /// reports here. Unlocated for a retrace built without a source.
    #[semantic_eq(skip)]
    pub marker_location: crate::Location,
}

/// What a retrace marker scopes over: the two forms CHAT writes. Closed, so
/// group-ness is the content's shape rather than a flag beside it, and a
/// retrace of several items always wears its angle brackets.
#[derive(Clone, Debug, PartialEq, SemanticEq, SpanShift)]
pub enum RetraceContent {
    /// `dog [/]`, `<a b> [?] [/]`: the one item the marker scopes over,
    /// written without brackets of the retrace's own.
    Single(BracketedItem),
    /// `<a b> [/]`: the items inside the angle brackets the retrace wears.
    Group(BracketedContent),
}

impl RetraceContent {
    /// The retraced items, in order: one for [`Self::Single`].
    #[must_use]
    pub fn items(&self) -> &[BracketedItem] {
        match self {
            Self::Single(item) => std::slice::from_ref(item),
            Self::Group(content) => content.content.as_slice(),
        }
    }

    /// The first retraced item, which both forms have.
    #[must_use]
    pub fn first(&self) -> &BracketedItem {
        match self {
            Self::Single(item) => item,
            Self::Group(content) => content.content.first(),
        }
    }

    /// The retraced items after the first: none for [`Self::Single`].
    #[must_use]
    pub fn rest(&self) -> &[BracketedItem] {
        match self {
            Self::Single(_) => &[],
            Self::Group(content) => content.content.rest(),
        }
    }

    /// The retraced items for element mutation; a slice, so neither form
    /// can change its number of items through it.
    pub fn items_mut(&mut self) -> &mut [BracketedItem] {
        match self {
            Self::Single(item) => std::slice::from_mut(item),
            Self::Group(content) => content.content.as_mut_slice(),
        }
    }

    /// The retraced items, owned: nonempty in both forms.
    #[must_use]
    pub fn into_items(self) -> NonEmptyVec<BracketedItem> {
        match self {
            Self::Single(item) => NonEmptyVec::new(item, []),
            Self::Group(content) => content.content.into_non_empty(),
        }
    }
}

impl crate::model::WriteChat for RetraceContent {
    fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        match self {
            Self::Single(item) => item.write_chat(w),
            Self::Group(content) => {
                w.write_char('<')?;
                content.write_chat(w)?;
                w.write_char('>')
            }
        }
    }
}

/// Content that was spoken, then corrected or repeated: the retraced items,
/// and `is_group` for the angle brackets around them. A retrace without angle
/// brackets scopes over exactly one item; reading one with more is refused.
// The read side and the schema. Writing borrows the retrace instead
// ([`RetraceWireRef`]), so a write copies nothing.
#[derive(Deserialize, JsonSchema)]
#[schemars(rename = "Retrace")]
struct RetraceWire {
    /// The retraced items (words the speaker corrected).
    content: BracketedContent,
    /// The CHAT meaning of the written marker.
    ///
    /// The wire property distinguishes this vocabulary from the former
    /// `kind`, where `reformulation` referred to a different marker.
    #[serde(rename = "retrace_kind")]
    kind: RetraceKind,
    /// Whether the original CHAT had angle brackets around the content:
    /// `<word> [/]` is true, `word [/]` false. A retrace of several items
    /// always has them.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    is_group: bool,
}

/// Why a JSON retrace is not a retrace.
#[derive(Debug, thiserror::Error)]
#[error("a retrace without angle brackets scopes over exactly one item, not {0}")]
pub struct BareRetraceOfSeveralItems(std::num::NonZeroUsize);

impl TryFrom<RetraceWire> for Retrace {
    type Error = BareRetraceOfSeveralItems;

    fn try_from(wire: RetraceWire) -> Result<Self, Self::Error> {
        let content = if wire.is_group {
            RetraceContent::Group(wire.content)
        } else {
            match wire.content.content.into_non_empty().into_single() {
                Ok(only) => RetraceContent::Single(only),
                Err(several) => return Err(BareRetraceOfSeveralItems(several.nonzero_len())),
            }
        };
        Ok(Self {
            content,
            kind: wire.kind,
            location: crate::Location::Unlocated,
            marker_location: crate::Location::Unlocated,
        })
    }
}

/// [`RetraceWire`]'s JSON form, borrowed from a retrace: the same keys in
/// the same order, written without copying the retraced items.
#[derive(Serialize)]
struct RetraceWireRef<'a> {
    /// The retraced items, shaped as a [`BracketedContent`].
    content: BracketedItemsRef<'a>,
    /// The CHAT meaning of the written marker.
    #[serde(rename = "retrace_kind")]
    kind: &'a RetraceKind,
    /// Whether the original CHAT had angle brackets around the content.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    is_group: bool,
}

/// A [`BracketedContent`]'s JSON form over borrowed items.
#[derive(Serialize)]
struct BracketedItemsRef<'a> {
    content: &'a [BracketedItem],
}

impl Serialize for Retrace {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let is_group = match &self.content {
            RetraceContent::Single(_) => false,
            RetraceContent::Group(_) => true,
        };
        RetraceWireRef {
            content: BracketedItemsRef {
                content: self.content.items(),
            },
            kind: &self.kind,
            is_group,
        }
        .serialize(serializer)
    }
}

/// The schema is the wire's.
impl JsonSchema for Retrace {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        RetraceWire::schema_name()
    }
    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        RetraceWire::json_schema(generator)
    }
}

impl Retrace {
    /// Create a new retrace over `content`, of kind `kind`.
    ///
    /// `location` is the whole retrace (content and marker); `marker_location`
    /// is the `[/]`-style marker alone. A programmatic retrace passes
    /// `Location::Unlocated` for both.
    pub fn new(
        location: impl Into<crate::Location>,
        marker_location: impl Into<crate::Location>,
        content: RetraceContent,
        kind: RetraceKind,
    ) -> Self {
        Self {
            content,
            kind,
            location: location.into(),
            marker_location: marker_location.into(),
        }
    }
}

/// Exhaustive retrace classification.
///
/// Adding a variant here is a compile error at every `match` site on
/// `RetraceKind`, the type system enforces handling all retrace types.
///
/// # References
///
/// - [Retracing](https://talkbank.org/0info/manuals/CHAT.html#Retracing_Scope)
/// - [Correction](https://talkbank.org/0info/manuals/CHAT.html#Retracing_Scope)
#[talkbank_derive::chat_model(construct(
    "Retracing_Scope",
    "retrace_partial",
    "retrace_complete",
    "retrace_multiple",
    "retrace_reformulation"
))]
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema, SemanticEq,
)]
#[serde(rename_all = "lowercase")]
pub enum RetraceKind {
    /// Repetition, written `[/]`.
    Repetition,
    /// Retracing, written `[//]`.
    Retracing,
    /// Reformulation, written `[///]`.
    Reformulation,
    /// False start, written `[/-]`.
    #[serde(rename = "false_start")]
    FalseStart,
}

impl RetraceKind {
    /// The authored CHAT marker for this kind.
    #[must_use]
    pub const fn as_chat(self) -> &'static str {
        match self {
            Self::Repetition => "[/]",
            Self::Retracing => "[//]",
            Self::Reformulation => "[///]",
            Self::FalseStart => "[/-]",
        }
    }
}

impl std::fmt::Display for RetraceKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_chat())
    }
}

impl crate::SpanShift for RetraceKind {
    fn try_map_spans<E>(
        self,
        _map: &mut impl FnMut(crate::Span) -> Result<crate::Span, E>,
    ) -> Result<Self, E> {
        Ok(self)
    }
}

impl crate::model::WriteChat for RetraceKind {
    fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        w.write_str(self.as_chat())
    }
}

impl crate::model::WriteChat for Retrace {
    fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        self.content.write_chat(w)?;
        // Write retrace marker
        w.write_char(' ')?;
        self.kind.write_chat(w)?;
        // Annotations are NOT written here. One that followed the marker lives
        // on an `Annotated<Retrace>` wrapper, which writes it; one that
        // preceded the marker lives inside `content`, which has already
        // written it. See the type doc above.
        Ok(())
    }
}

use crate::ErrorSink;
use crate::validation::{Validate, ValidationContext};

impl Validate for Retrace {
    fn validate(&self, _context: &ValidationContext, _errors: &impl ErrorSink) {
        // Retrace content validation is performed at the utterance level
        // by the cross-utterance retrace checker.
    }
}

impl Validate for RetraceKind {
    fn validate(&self, _context: &ValidationContext, _errors: &impl ErrorSink) {
        // Marker-level validation is performed at retrace-structure validation time.
    }
}

#[cfg(test)]
mod wire_tests {
    use super::{Retrace, RetraceContent, RetraceKind};
    use crate::model::{BracketedContent, BracketedItem, NonEmptyVec, Word};

    fn word(text: crate::WordTextLiteral) -> BracketedItem {
        BracketedItem::Word(Box::new(Word::new(
            crate::Location::Unlocated,
            crate::WordText::from(text),
        )))
    }

    /// Guards: JSON keeps its `content` plus `is_group` shape, reads each retrace form back as
    ///   written, and refuses a bare retrace of several items, which the writer would have
    ///   emitted as a retrace of its last item.
    /// Kind: wire
    /// Not a type: `RetraceContent` makes the bad pairing unrepresentable in Rust; the JSON
    ///   bytes still arrive as two independent fields and are paired at this admission.
    /// State: none
    /// Concurrency: none
    #[test]
    fn json_reads_each_form_and_refuses_a_bare_retrace_of_several_items()
    -> Result<(), serde_json::Error> {
        let unlocated = crate::Location::Unlocated;
        let group = Retrace::new(
            unlocated,
            unlocated,
            RetraceContent::Group(BracketedContent::new(NonEmptyVec::new(
                word(crate::word_text!("a")),
                [word(crate::word_text!("b"))],
            ))),
            RetraceKind::Repetition,
        );
        let single = Retrace::new(
            unlocated,
            unlocated,
            RetraceContent::Single(word(crate::word_text!("a"))),
            RetraceKind::Repetition,
        );
        for retrace in [&group, &single] {
            let wire = serde_json::to_value(retrace)?;
            assert_eq!(
                wire.get("is_group").is_some(),
                matches!(retrace.content, RetraceContent::Group(_))
            );
            assert_eq!(&serde_json::from_value::<Retrace>(wire)?, retrace);
        }
        let mut bare_pair = serde_json::to_value(&group)?;
        bare_pair["is_group"] = false.into();
        assert!(serde_json::from_value::<Retrace>(bare_pair).is_err());
        Ok(())
    }
}
