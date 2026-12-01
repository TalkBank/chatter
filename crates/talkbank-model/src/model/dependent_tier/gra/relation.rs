//! One dependency edge record from a `%gra` tier.
//!
//! Each entry stores the dependent index, head index, and relation label in the
//! canonical `index|head|relation` triple format.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#GrammaticalRelations_Tier>
//! - <https://universaldependencies.org/>

use super::super::WriteChat;
use super::relation_type::GrammaticalRelationType;
use crate::ErrorCode;
use crate::alignment::indices::{
    GraDigitRejection, GraHeadRef, GraIndexRejection, SemanticWordIndex1, SemanticWordIndexError,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talkbank_derive::{SemanticEq, SpanShift};

/// Single grammatical relation in Universal Dependencies format.
///
/// Represents one edge in the dependency tree, specifying how a word relates to
/// its syntactic parent (head). Each relation encodes the word's position, its
/// parent's position, and the type of dependency relationship.
///
/// # Format
///
/// The CHAT format is: `index|head|relation`
///
/// Where:
/// - **index**: Position of the dependent word (1-indexed)
/// - **head**: Position of the parent word (0 = ROOT)
/// - **relation**: Universal Dependencies relation type
///
/// # Index Numbering
///
/// Indices are **1-indexed** (not 0-indexed):
/// - First word = 1
/// - Second word = 2
/// - Third word = 3
/// - ROOT (sentence head) = 0
///
/// # CHAT Format Examples
///
/// Subject relation:
/// ```text
/// 1|2|NSUBJ
/// ```
/// Word 1 is the subject of word 2.
///
/// Root relation (head=0, virtual root node):
/// ```text
/// 2|0|ROOT
/// ```
/// Word 2 is the root of the sentence. Head=0 means it depends on the virtual root.
///
/// Object relation:
/// ```text
/// 3|2|OBJ
/// ```
/// Word 3 is the object of word 2.
///
/// Complete example:
/// ```text
/// *CHI: the dog barks .
/// %mor: det:art|the n|dog v|bark-3S .
/// %gra: 1|2|DET 2|3|NSUBJ 3|0|ROOT 4|3|PUNCT
/// ```
///
/// Dependency tree visualization:
/// ```text
///        barks (3, ROOT)
///       /           \
///      /             \
///   dog(2) NSUBJ     .(4) PUNCT
///    |
///  the(1) DET
/// ```
///
/// # References
///
/// - [Universal Dependencies](https://universaldependencies.org/)
/// - [CHAT Manual: Grammatical Relations](https://talkbank.org/0info/manuals/CHAT.html#GrammaticalRelations_Tier)
#[derive(
    Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift,
)]
pub struct GrammaticalRelation {
    /// Position of this word in the %mor tier chunks (1-indexed).
    ///
    /// Zero is unrepresentable: it is meaningful only as a ROOT head. The
    /// wire form is the plain positive integer.
    index: SemanticWordIndex1,

    /// The parent: the virtual ROOT (authored and serialized as `0`) or
    /// another word's 1-indexed position.
    head: GraHeadRef,

    /// Relation type (e.g., "NSUBJ", "OBJ", "ROOT", "DET", "PUNCT")
    ///
    /// Common Universal Dependencies relations:
    /// - ROOT: root of sentence
    /// - NSUBJ: nominal subject
    /// - OBJ: object
    /// - DET: determiner
    /// - PUNCT: punctuation
    /// - NMOD: nominal modifier
    ///
    /// The label is `HEAD` or `HEAD-SUBTYPE`. The model stores it as
    /// a checked lexical token; the closed head vocabulary is enforced by validation
    /// (`E761`), never at construction.
    relation: GrammaticalRelationType,
}

impl GrammaticalRelation {
    /// Creates a new grammatical relation (index|head|relation).
    ///
    /// Each field arrives already admitted: a positive dependent position, a
    /// ROOT-or-word head and a lexically checked label. Sequence and tree
    /// shape are tier-level facts, checked by the `%gra` validators where
    /// the full relation list is available.
    #[must_use]
    pub const fn new(
        index: SemanticWordIndex1,
        head: GraHeadRef,
        relation: GrammaticalRelationType,
    ) -> Self {
        Self {
            index,
            head,
            relation,
        }
    }

    /// Return whether this relation should be treated as sentence root.
    ///
    /// A relation is considered a root if ANY of these conditions hold:
    /// 1. **Self-referential**: head == index (structural root, any label)
    /// 2. **ROOT label**: Relation labeled "ROOT" (standard UD)
    /// 3. **INCROOT label**: the retired TalkBank "incomplete root" label
    ///
    /// ## Rationale
    ///
    /// Real corpus data shows diverse root conventions:
    /// - Standard UD: `2|0|ROOT` (head=0, labeled ROOT)
    /// - TalkBank variant: `2|2|ROOT` (head=self, labeled ROOT)
    /// - Structural root: `6|6|FLAT` (head=self, any label)
    ///
    /// We accept all patterns. Self-referential structure (head == index) is
    /// the most reliable indicator of root status.
    ///
    /// This is a question about TREE SHAPE, not about label legality, and the
    /// two must not be conflated. `INCROOT` is extinct in the corpora (zero
    /// occurrences in 138,565,864 relation instances, full-corpus survey
    /// 2026-07-26) and validation now rejects it as a non-UD head (`E761`).
    /// It is still honored here deliberately: a file that carries one should
    /// report exactly that one label defect, not a cascade of "and also this
    /// tier has no root". Recognizing the label costs nothing and keeps the
    /// diagnostic pointed at the thing the transcriber has to fix.
    #[must_use]
    pub fn is_root(&self) -> bool {
        // Structural root: head points to self
        self.head == GraHeadRef::Word(self.index)
            // OR labeled as ROOT/INCROOT (even if head != self)
            || matches!(self.relation.as_str(), "ROOT" | "INCROOT")
    }

    /// Checked construction from authored numbers, `0` as a head meaning ROOT.
    ///
    /// For producers that hold plain numbers (a tagger's output, a test
    /// table). A zero dependent index is refused; it cannot be represented.
    pub fn from_numbers(
        index: u32,
        head: u32,
        relation: GrammaticalRelationType,
    ) -> Result<Self, SemanticWordIndexError> {
        Ok(Self::new(
            SemanticWordIndex1::new(index)?,
            GraHeadRef::from_raw(head),
            relation,
        ))
    }

    /// The dependent's 1-indexed position.
    #[inline]
    #[must_use]
    pub const fn index(&self) -> SemanticWordIndex1 {
        self.index
    }

    /// The parent: ROOT or another word's position.
    #[inline]
    #[must_use]
    pub const fn head(&self) -> GraHeadRef {
        self.head
    }

    /// The relation label.
    #[inline]
    #[must_use]
    pub const fn relation(&self) -> &GrammaticalRelationType {
        &self.relation
    }

    /// Take the label, consuming the relation.
    #[inline]
    #[must_use]
    pub fn into_relation(self) -> GrammaticalRelationType {
        self.relation
    }
}

/// One `%gra` numeric field was not admitted.
///
/// Both parser backends admit the two numeric fields through
/// [`GraNumberFields::admit`] and report this rejection at their own source
/// location, so the code, message and numeric range are the same for both.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GraFieldRejection {
    /// The dependent index.
    Index(GraIndexRejection),
    /// The head; zero is ROOT, so only unreadable digits are refused.
    Head(GraDigitRejection),
}

impl GraFieldRejection {
    /// The diagnostic code: a zero index is `InvalidGrammarIndex` (E709), an
    /// unreadable index `MalformedGrammarRelation` (E708) and an unreadable
    /// head `UnexpectedGrammarNode` (E710).
    #[must_use]
    pub const fn code(self) -> ErrorCode {
        match self {
            Self::Index(GraIndexRejection::Zero) => ErrorCode::InvalidGrammarIndex,
            Self::Index(GraIndexRejection::Digits(_)) => ErrorCode::MalformedGrammarRelation,
            Self::Head(GraDigitRejection::NotDigits | GraDigitRejection::Overflow) => {
                ErrorCode::UnexpectedGrammarNode
            }
        }
    }

    /// The refused field's text, of the relation's `index` and `head`.
    #[must_use]
    pub const fn field_text<'text>(self, index: &'text str, head: &'text str) -> &'text str {
        match self {
            Self::Index(_) => index,
            Self::Head(_) => head,
        }
    }

    /// How to repair the refused field.
    #[must_use]
    pub const fn suggestion(self) -> &'static str {
        match self {
            Self::Index(GraIndexRejection::Zero) => "Index must start at 1 for the first word",
            Self::Index(GraIndexRejection::Digits(_)) => "Index must be 1, 2, 3, ... (1-indexed)",
            Self::Head(GraDigitRejection::NotDigits | GraDigitRejection::Overflow) => {
                "Head must be 0 (ROOT) or a valid word index"
            }
        }
    }

    /// The diagnostic message for the refused field's `text`.
    #[must_use]
    pub fn message(self, text: &str) -> String {
        match self {
            Self::Index(GraIndexRejection::Zero) => {
                "Index cannot be 0 (indices are 1-indexed)".to_string()
            }
            Self::Index(GraIndexRejection::Digits(digits)) => {
                format!("Invalid index '{text}': must be a positive integer ({digits})")
            }
            Self::Head(digits) => {
                format!("Invalid head '{text}': must be a non-negative integer ({digits})")
            }
        }
    }
}

/// The admitted numeric fields of one `index|head|LABEL` relation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GraNumberFields {
    /// The dependent position.
    pub index: SemanticWordIndex1,
    /// The parent.
    pub head: GraHeadRef,
}

impl GraNumberFields {
    /// Admit the index and head digits, index first.
    pub fn admit(index: &str, head: &str) -> Result<Self, GraFieldRejection> {
        let index = SemanticWordIndex1::admit_digits(index).map_err(GraFieldRejection::Index)?;
        let head = GraHeadRef::admit_digits(head).map_err(GraFieldRejection::Head)?;
        Ok(Self { index, head })
    }

    /// The relation these fields head, with its admitted `relation` label.
    #[must_use]
    pub const fn with_relation(self, relation: GrammaticalRelationType) -> GrammaticalRelation {
        GrammaticalRelation::new(self.index, self.head, relation)
    }
}

impl WriteChat for GrammaticalRelation {
    /// Write to CHAT format: `index|head|relation`
    ///
    /// Serialization is intentionally lossless and does not normalize labels or
    /// rebase indices.
    fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        {
            crate::model::WriteChat::write_chat(&self.index.get(), w)?;
            w.write_str("|")?;
            crate::model::WriteChat::write_chat(&self.head.as_raw(), w)?;
            w.write_str("|")?;
            crate::model::WriteChat::write_chat(&self.relation, w)
        }
    }
}

impl std::fmt::Display for GrammaticalRelation {
    /// Formats this dependency triple as `index|head|relation`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.write_chat(f)
    }
}

/// Build a relation from authored numbers for in-crate test setup.
///
/// Fails on a zero index or a non-lexical label: both are fixture mistakes.
#[cfg(test)]
pub fn test_relation(
    index: u32,
    head: u32,
    label: &str,
) -> Result<GrammaticalRelation, Box<dyn std::error::Error>> {
    Ok(GrammaticalRelation::from_numbers(
        index,
        head,
        label
            .try_into()
            .map_err(|error| format!("lexical label: {error:?}"))?,
    )
    .map_err(|error| format!("test index is positive: {error:?}"))?)
}

#[cfg(test)]
mod tests {
    use super::test_relation as relation;

    /// Guards: Root classification covers a head-zero ROOT, the retired INCROOT label (so a file
    ///   carrying it reports one label defect rather than also "no ROOT"), a self-headed FLAT
    ///   structural root, and leaves an ordinary NSUBJ edge a non-root.
    /// Kind: policy
    /// Not a type: Indices and head are typed; which labels and shapes count as a tree root is a
    ///   corpus convention chosen here, not a representational fact.
    /// State: none
    /// Concurrency: none
    #[test]
    fn root_classification_policy() -> Result<(), Box<dyn std::error::Error>> {
        assert!(relation(2, 0, "ROOT")?.is_root());
        assert!(relation(1, 0, "INCROOT")?.is_root());
        assert!(relation(6, 6, "FLAT")?.is_root());
        assert!(!relation(1, 2, "NSUBJ")?.is_root());
        Ok(())
    }

    /// Guards: An edge emits the exact `index|head|LABEL` triple, with ROOT written as `0`.
    /// Kind: wire
    /// Not a type: The CHAT byte form of a typed head is an external format; ROOT's `0`
    ///   spelling exists only on the wire.
    /// State: none
    /// Concurrency: none
    #[test]
    fn chat_format_writes_root_as_zero() -> Result<(), Box<dyn std::error::Error>> {
        use crate::model::WriteChat;
        assert_eq!(relation(3, 2, "OBJ")?.to_chat_string(), "3|2|OBJ");
        assert_eq!(relation(2, 0, "ROOT")?.to_chat_string(), "2|0|ROOT");
        Ok(())
    }
}
