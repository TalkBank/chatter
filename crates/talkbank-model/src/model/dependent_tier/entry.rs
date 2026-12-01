//! Line wrapper pairing a [`DependentTier`] with its source content geometry.
//!
//! Mirrors the [`Linker`](crate::model::Linker) pattern: the tier's
//! classification and payload live in [`DependentTier`], and
//! [`DependentTierEntry`] pairs it with the span of its content in the source,
//! which is provenance only (`#[serde(skip)]` / `#[schemars(skip)]` /
//! `#[semantic_eq(skip)]`), so the serialized form stays exactly that of
//! [`DependentTier`].
//!
//! # CHAT Format References
//!
//! - [Dependent Tiers](https://talkbank.org/0info/manuals/CHAT.html#DependentTiers)

use super::DependentTier;
use crate::model::WriteChat;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talkbank_derive::{SemanticEq, SpanShift};

/// A producer's exact body range, checked against its containing source tier.
///
/// This records source geometry, not syntax validity or the spelling of a
/// subsequently modified model. A known empty body has a zero-width range.
#[derive(Clone, Copy, Debug, PartialEq, Eq, SpanShift)]
pub struct DependentTierContentSpan(crate::Span);

/// The supplied body range is not contained in the supplied tier range.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("dependent-tier content range must lie inside its source tier")]
pub struct InvalidDependentTierContentSpan;

impl DependentTierContentSpan {
    /// Admit body bounds selected by a parser from the same source tier.
    ///
    /// The bounds arrive raw because they come from two different tokens (a
    /// separator's end and a line ending), whose order the producer cannot
    /// prove; this is the one place that checks both order and containment.
    /// The producer owns the evidence that the boundaries really are its
    /// separator and line ending.
    pub const fn try_new(
        tier: crate::Span,
        body_start: usize,
        body_end: usize,
    ) -> Result<Self, InvalidDependentTierContentSpan> {
        match crate::Span::try_new(body_start, body_end) {
            Ok(body) if tier.contains_span(body) => Ok(Self(body)),
            Ok(_) | Err(_) => Err(InvalidDependentTierContentSpan),
        }
    }
}

/// One dependent-tier source line: a [`DependentTier`] plus the source
/// geometry of its content.
///
/// The serialized form (JSON wire and schema) is exactly that of
/// [`DependentTier`] (`#[serde(transparent)]`); the content span is
/// provenance that no wire payload can supply. Deliberately no `Deref` to `DependentTier`:
/// callers access `.tier` explicitly, and pattern-matching a dependent tier
/// kind always needs the concrete enum regardless.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift)]
#[serde(transparent)]
#[schemars(transparent)]
pub struct DependentTierEntry {
    /// The dependent tier's classification and payload.
    pub tier: DependentTier,
    // No wire payload can manufacture parser-produced source geometry.
    #[serde(skip)]
    #[schemars(skip)]
    #[semantic_eq(skip)]
    source_content: Option<DependentTierContentSpan>,
    /// The parser's record of what it recovered from in this tier: private,
    /// so it travels with every copy and move of the entry, and an
    /// assignment to `tier` keeps it. The utterance writes it, joined with
    /// its other tiers' records, as `recovered`.
    #[serde(skip, default = "crate::model::TierRecord::none")]
    #[schemars(skip)]
    #[semantic_eq(skip)]
    #[span_shift(skip)]
    recovery: crate::model::TierRecord,
}

impl DependentTierEntry {
    /// The tier's label, without the `%` or the colon (`"mor"`, `"xfoo"`).
    ///
    /// Forwards to [`DependentTier::kind`]. Added because callers iterating
    /// `Utterance::dependent_tiers` reach for the kind far more often than they
    /// match on the entry, so `entry.tier.kind()` was the common spelling of a
    /// question about the entry (upstream request, rustling, 2026-07-31).
    ///
    /// Deliberately an inherent forward rather than a `Deref` to
    /// [`DependentTier`]: matching on a tier needs the concrete enum, so the
    /// type keeps making callers say `.tier` when they mean the tier itself.
    #[must_use]
    pub fn kind(&self) -> &str {
        self.tier.kind()
    }

    /// The tier's source location, including its `%label:` prefix when located.
    ///
    /// Forwards to [`DependentTier::location`], with the same reasoning as
    /// [`Self::kind`]. For the content without the prefix, see
    /// [`Self::content_span`].
    #[must_use]
    pub fn location(&self) -> crate::Location {
        self.tier.location()
    }

    /// The span of the tier's CONTENT: no `%label:`, no separator, no newline.
    ///
    /// Recorded by the owning parser, never inferred from the label, payload
    /// or a presumed one-byte newline. It preserves continuation and trailing
    /// body whitespace while excluding the actual LF, CRLF or CR ending.
    /// `Some` may describe an empty body and does not certify valid syntax.
    /// Constructed and JSON-imported entries have unknown evidence (`None`),
    /// even when their payload happens to carry a nonempty source span.
    /// This locates the original source, not newly rendered model text.
    #[must_use]
    pub fn content_span(&self) -> Option<crate::Span> {
        self.source_content.map(|body| body.0)
    }

    /// Admit a lowered tier together with the geometry of its original source.
    #[must_use]
    pub const fn from_source(
        tier: DependentTier,
        content: Option<DependentTierContentSpan>,
    ) -> Self {
        Self {
            tier,
            source_content: content,
            recovery: crate::model::TierRecord::NONE,
        }
    }

    /// The parser's recovery record for this tier, when it recorded one.
    ///
    /// The record travels with every move and copy of this value. A tier
    /// value built anew (from copied content, say) or read from JSON on its
    /// own carries none, as any newly constructed value carries none: only an
    /// utterance's wire carries the record, and reading an utterance places
    /// it back on its tiers.
    #[must_use]
    pub const fn recovery(&self) -> Option<crate::model::RecoveryRecord> {
        self.recovery.get()
    }

    /// Add `record` to this tier's recovery record: never lowered.
    pub(crate) fn record(&mut self, record: crate::model::RecoveryRecord) {
        self.recovery.add(record);
    }

    /// Record what a parser's lowering of this tier reported (`parse`): a
    /// damaged tier records a recovery in its own alignment domain, or with
    /// none when no relationship reads it (`%com`, a user-defined or
    /// unsupported tier), so damage in one tier never withdraws another's.
    pub fn record_parse(&mut self, parse: crate::TierParse) {
        match parse {
            crate::TierParse::Damaged(_) => {
                self.record(crate::model::RecoveryRecord::of_domain(self.health_tier()));
            }
            crate::TierParse::Clean => {}
        }
    }

    /// The alignment domain this tier belongs to, when a relationship
    /// reads it: none for `%com`, a user-defined or an unsupported tier.
    pub(crate) fn health_tier(&self) -> Option<crate::model::ParseHealthTier> {
        crate::generated::dependent_tier_labels::StandardDependentTierKind::from_label(self.kind())
            .and_then(
                crate::generated::dependent_tier_labels::StandardDependentTierKind::health_tier,
            )
    }

    /// Wraps `tier`, with no recorded source geometry.
    #[must_use]
    pub const fn new(tier: DependentTier) -> Self {
        Self::from_source(tier, None)
    }
}

impl From<DependentTier> for DependentTierEntry {
    /// Wraps `tier`, for programmatic construction (tests, builders) where
    /// no source geometry exists.
    fn from(tier: DependentTier) -> Self {
        Self::new(tier)
    }
}

impl WriteChat for DependentTierEntry {
    /// Serializes this entry's tier line. Parsed tiers canonicalize separators;
    /// unparsed recovery retains the observed source instead of rewriting it.
    fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        self.tier.write_chat(w)
    }
}

impl std::fmt::Display for DependentTierEntry {
    /// Formats this entry's tier line using its canonical CHAT serialization.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.write_chat(f)
    }
}
