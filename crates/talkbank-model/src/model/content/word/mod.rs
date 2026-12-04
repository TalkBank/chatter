//! Word-level CHAT content models.
//!
//! This subtree contains the typed building blocks for lexical tokens on the
//! main tier, including internal prosody markers and language/form suffixes.
//! The `Word` type in `types.rs` composes these pieces into one canonical unit.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Word_Tier>
//! - <https://talkbank.org/0info/manuals/CHAT.html#SecondLanguage_Marker>
//! - <https://talkbank.org/0info/manuals/CHAT.html#PrimaryStress_Element>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Lengthening_Marker>
//! - <https://talkbank.org/0info/manuals/CHAT.html#WordInternalPause_Marker>

mod authored_role;
pub(crate) mod body;

/// Conversation Analysis (CA) prosodic markers within words.
pub mod ca;
/// Word category prefixes (omission, filler, fragment, nonword).
pub mod category;
/// Internal word content elements (text, shortening, stress, lengthening, etc.).
pub mod content;
mod counting;
/// Special form markers (`@a`..`@z:label`).
pub mod form;
mod form_label;
/// Language override markers (`@s`, `@s:code`).
pub mod language;
mod lexical;
mod lexical_key;
/// Core [`Word`] struct and methods.
/// A word's lexical parts and the joins between them.
mod parts;
pub(crate) use parts::{NoSpelling, PartEdge, PartPosition, PartSlot, part_slots};
mod pos_tag;
mod spelling;
/// The one proof that a word stands for an untranscribed stretch.
mod stretch;
mod suffix;
/// Untranscribed word status (`xxx`, `yyy`, `www`).
pub mod untranscribed;
/// [`WordContents`], ordered sequence of content elements.
mod word_contents;
/// Serialization and display implementations for [`Word`].
mod word_serialize;
mod word_type;
/// [`Validate`] implementations for [`Word`] and [`WordContents`].
mod word_validate;
mod word_wire;
mod written_body;

pub use authored_role::{
    AuthoredWordRole, LexicalSpelling, OmissionKind, RecoveredWordRole, VocalizationKind,
    WordRecoveryKind,
};
pub use ca::{CADelimiter, CADelimiterType, CAElement, CAElementType, NotationFamily};
pub(crate) use category::WordRole;
pub use category::{PrefixCategory, WordCategory, WordMaterial};
pub use content::{
    ShorteningItem, ShorteningMarker, UnderlineMarker, WordCliticBoundary, WordCompoundMarker,
    WordContent, WordLengthening, WordLinkageMarker, WordPhonetic, WordShortening,
    WordStressMarker, WordStressMarkerType, WordSyllablePause, WordText, WordTextLiteral,
    WordTextRefusal,
};
pub use counting::{CountingPolicy, ReplacementCounting, RetraceCounting, WordInclusion};
pub use form::{FormMarkerPayload, FormType, UndeclaredFormMarker};
pub use form_label::{FormLabel, InvalidFormLabel};
pub use language::{LanguageSlot, LanguageSlotRefusal, WordLanguageMarker};
pub use lexical::{LexicalContribution, WordLeaf, WordLexicalPart, WordLexicalParts};
pub use lexical_key::{LexicalKey, NoLexicalKey};
pub use parts::{
    EmptyWordPart, Join, Linkage, PartIndex, PartMaterial, WordComposition, WordPart, WordParts,
    WordPartsRefusal,
};
pub use pos_tag::{InvalidWordPosTag, WordPosTag};
pub use stretch::UntranscribedStretch;
pub use suffix::{ConflictingWordSuffixes, WordSuffix};
pub use untranscribed::{MarkerSpelling, UntranscribedStatus};
pub(crate) use word_contents::TextAndJoins;
pub use word_contents::{
    AdjacentRunLeaves, CaOmissionNotOneSpan, GlueFreeContents, IndexDigitAfterPoint, LeafRun,
    WordContents, WrittenWordRefusal,
};
pub use word_type::{LeadingText, Word};
pub use written_body::{
    WrittenBodyWithoutText, WrittenSegment, WrittenWordBody, WrittenWordBodyBuilder,
    WrittenWordText,
};
