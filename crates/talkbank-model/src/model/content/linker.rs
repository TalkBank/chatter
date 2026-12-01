//! Utterance-linker tokens (`+<`, `++`, `+^`, ...).
//!
//! Linkers are modeled separately from terminators because they describe how a
//! turn connects to surrounding turns, not how it ends prosodically.
//!
//! A linker is a real source token, so it carries its byte [`Span`] like every
//! other token in the model. The classification (which linker) lives in
//! [`LinkerKind`]; [`Linker`] pairs that kind with its position. The span is
//! provenance only: it is skipped in serialization, JSON schema, and semantic
//! equality, so the wire format is unchanged and two linkers of the same kind
//! at different positions compare semantically equal.
//!
//! # CHAT Format References
//!
//! - [Utterance Linkers](https://talkbank.org/0info/manuals/CHAT.html#Utterance_Linkers)
//! - [Lazy Overlap Linker](https://talkbank.org/0info/manuals/CHAT.html#LazyOverlap_Linker)

use super::WriteChat;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talkbank_derive::{SemanticEq, SpanShift};

/// Which cross-utterance linker a token is (its classification, not its
/// position).
///
/// Linkers appear at the start of an utterance to indicate its relationship
/// to the previous utterance(s). The serialized form (`{"type": "..."}`) is
/// the stable wire contract; [`Linker`] is transparent over this type, so the
/// JSON of a linker is exactly this enum's tagged representation.
///
/// # CHAT Format Examples
///
/// ```text
/// *MOT: are you ready ?
/// *CHI: +< yes .          Lazy overlap (started before previous finished)
/// *MOT: what do you want ?
/// *CHI: ++ cookie !       Quick uptake (no gap)
/// *MOT: she said +".      Quotation follows
/// *CHI: I'm hungry +".
/// ```
///
/// # References
///
/// - [Utterance Linkers](https://talkbank.org/0info/manuals/CHAT.html#Utterance_Linkers)
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift,
)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LinkerKind {
    /// `+<` lazy-overlap-precedes linker.
    /// Reference: <https://talkbank.org/0info/manuals/CHAT.html#LazyOverlap_Linker>
    LazyOverlapPrecedes,
    /// `++` other-completion linker.
    /// Reference: <https://talkbank.org/0info/manuals/CHAT.html#OtherCompletion_Linker>
    OtherCompletion,
    /// `+^` quick-uptake-overlap linker.
    /// Reference: <https://talkbank.org/0info/manuals/CHAT.html#QuickUptake_Linker>
    QuickUptakeOverlap,
    /// `+"` quotation-follows linker.
    /// Reference: <https://talkbank.org/0info/manuals/CHAT.html#QuotationFollows_Linker>
    QuotationFollows,
    /// `+,` self-completion linker.
    /// Reference: <https://talkbank.org/0info/manuals/CHAT.html#SelfCompletion_Linker>
    SelfCompletion,
    /// `+≋` TCU continuation linker.
    /// Reference: <https://talkbank.org/0info/manuals/CHAT.html#TCU_Continuation_Linker>
    TcuContinuation,
    /// `+≈` no-break TCU continuation linker.
    /// Reference: <https://talkbank.org/0info/manuals/CHAT.html#TCU_NoBreak_Linker>
    NoBreakTcuContinuation,
}

impl WriteChat for LinkerKind {
    /// Serializes the canonical CHAT token for this linker kind.
    fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        match self {
            Self::LazyOverlapPrecedes => w.write_str("+<"),
            Self::OtherCompletion => w.write_str("++"),
            Self::QuickUptakeOverlap => w.write_str("+^"),
            Self::QuotationFollows => w.write_str("+\""),
            Self::SelfCompletion => w.write_str("+,"),
            Self::TcuContinuation => w.write_str("+\u{224B}"),
            Self::NoBreakTcuContinuation => w.write_str("+\u{2248}"),
        }
    }
}

/// A cross-utterance linker token with explicit source-location metadata.
///
/// Pairs the linker [`LinkerKind`] with its [`crate::Location`]. Parsed linkers
/// carry a source span; programmatic values and JSON readback may be unlocated.
/// Location is provenance only (`#[serde(skip)]`, `#[schemars(skip)]`,
/// `#[semantic_eq(skip)]`): the serialized form is transparently that of
/// [`LinkerKind`], and semantic equality ignores location.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift,
)]
#[serde(transparent)]
#[schemars(transparent)]
pub struct Linker {
    /// Which linker this token is.
    pub kind: LinkerKind,
    /// Source location of the linker token. Provenance only: skipped in
    /// serialization, schema, and semantic equality. Used to point
    /// diagnostics at the linker.
    #[serde(skip, default = "crate::Location::unlocated")]
    #[schemars(skip)]
    #[semantic_eq(skip)]
    pub location: crate::Location,
}

impl Linker {
    /// Builds a linker of `kind` at `location`.
    pub fn new(location: impl Into<crate::Location>, kind: LinkerKind) -> Self {
        Self {
            kind,
            location: location.into(),
        }
    }
}

impl WriteChat for Linker {
    /// Serializes the canonical CHAT token for this linker.
    fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        self.kind.write_chat(w)
    }
}

impl std::fmt::Display for Linker {
    /// Formats this linker using its CHAT token.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.write_chat(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Guards: `OtherCompletion` has one JSON tag and rejects `quick_uptake`.
    /// Kind: wire
    /// Not a type: The closed `LinkerKind` vocabulary and generated renderer carry linker identity
    ///   independently of source spans. Untrusted JSON tag bytes require exact vocabulary
    ///   admission.
    /// State: none
    /// Concurrency: none
    #[test]
    fn other_completion_has_one_wire_name() -> Result<(), Box<dyn std::error::Error>> {
        let value = serde_json::to_value(LinkerKind::OtherCompletion)
            .map_err(|error| format!("serialize linker: {error:?}"))?;
        assert_eq!(value, serde_json::json!({"type": "other_completion"}));
        assert!(
            serde_json::from_value::<LinkerKind>(serde_json::json!({"type": "quick_uptake"}))
                .is_err()
        );
        Ok(())
    }

    /// Round-trips the lazy-overlap-precedes linker (`+<`).
    /// Guards: Lazy overlap writes its plus-less-than marker.
    /// Kind: wire
    /// Not a type: The closed `LinkerKind` vocabulary and generated renderer carry linker identity
    ///   independently of source spans. The closed variant cannot establish the exact marker bytes.
    /// State: none
    /// Concurrency: none
    #[test]
    fn linker_lazy_overlap_precedes_roundtrip() {
        let linker = Linker::new(crate::Location::Unlocated, LinkerKind::LazyOverlapPrecedes);
        assert_eq!(linker.to_string(), "+<", "Linker +< roundtrip failed");
    }

    /// Round-trips the quick-uptake-overlap linker (`+^`).
    /// Guards: Quick uptake overlap writes plus-caret.
    /// Kind: wire
    /// Not a type: The closed `LinkerKind` vocabulary and generated renderer carry linker identity
    ///   independently of source spans. The concrete marker spelling is an output contract.
    /// State: none
    /// Concurrency: none
    #[test]
    fn linker_quick_uptake_overlap_roundtrip() {
        let linker = Linker::new(crate::Location::Unlocated, LinkerKind::QuickUptakeOverlap);
        assert_eq!(linker.to_string(), "+^", "Linker +^ roundtrip failed");
    }

    /// The span is provenance only: two linkers of the same kind at different
    /// positions are semantically equal.
    /// Guards: Moving a self-completion linker preserves semantic equality.
    /// Kind: policy
    /// Not a type: The closed `LinkerKind` vocabulary and generated renderer carry linker identity
    ///   independently of source spans. Ignoring source position is the chosen equality policy.
    /// State: none
    /// Concurrency: none
    #[test]
    fn span_is_not_semantic() {
        use crate::model::SemanticEq;
        let a = Linker::new(crate::Span::new(3, 5), LinkerKind::SelfCompletion);
        let b = Linker::new(crate::Span::new(40, 42), LinkerKind::SelfCompletion);
        assert!(a.semantic_eq(&b), "linker span must not affect semantic eq");
    }
}
