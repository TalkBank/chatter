//! Explicit preservation of a dependent-tier source line that could not be parsed.
//!
//! # One line, one label, one constructor
//!
//! Every recovery variant of [`DependentTier`](super::DependentTier) holds an
//! [`UnparsedTier`]: the complete observed tier line. A value exists only if
//! [`UnparsedTier::new`] admitted its text, from a parser or from JSON:
//!
//! - the text starts with `%` and a nonempty label, and
//! - it is ONE tier line of a CHAT file: its own line ending at most once,
//!   at the end, and every other line break a CHAT continuation.
//!
//! So writing a retained line back can never emit a second line of the file,
//! and a retained line always has a label to be known by.
//!
//! Which variant may hold a line follows from that label, by type:
//!
//! - a structured tier's variant (`UnparsedMor`, `UnparsedGra`, `UnparsedPho`,
//!   `UnparsedMod`, `UnparsedSin`, `UnparsedWor`) holds an
//!   [`UnparsedStructuredTier<L>`], which exists only for a line carrying
//!   `L`'s label;
//! - a Phon companion's variant holds a `RefusedPhonTier<K>`, which checks
//!   the same label the same way;
//!
//! A `%com` line therefore cannot be held, or read from JSON, as an unparsed
//! `%mod` tier. A free-text tier whose body cannot be read keeps no line at
//! all: it becomes an [`UnreadableTextTier`](super::UnreadableTextTier),
//! which records its label and location only.

use std::fmt;
use std::marker::PhantomData;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use smol_str::SmolStr;
use talkbank_derive::{SemanticEq, SpanShift};

use crate::generated::dependent_tier_labels::StandardDependentTierKind;
use crate::model::{NonEmptyStr, NonEmptyString};
use crate::{ErrorSink, Location, Span};

mod schema;
mod write;

use schema::any_tier_line_schema;
pub(crate) use schema::{capitalized, retained_line_schema};
// The tests hold the schema pattern to the admission it states.
#[cfg(test)]
pub(crate) use schema::retained_line_pattern;

/// Unparsed dependent-tier source, retained in its original dependent-tier position.
///
/// This is always unparsed data, including after JSON deserialization.
/// It contains the complete observed source line (prefix and ending included),
/// not invented words or a fallback terminator. Consumers needing parsed
/// content must use the corresponding parsed `DependentTier` variant instead.
///
/// The text is proved to be one labelled tier line ([`Self::new`]); see the
/// module documentation.
#[derive(
    Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift,
)]
#[serde(try_from = "UnparsedTierWire")]
pub struct UnparsedTier {
    /// The complete observed tier line.
    source: SmolStr,
    /// The line's own label, without its `%`, as the constructor read it
    /// from `source`. Kept beside the line so that reading it is total.
    #[serde(skip)]
    label: NonEmptyString,
    #[serde(skip)]
    location: Location,
}

/// Unparsed dependent-tier source, retained in its original dependent-tier position.
///
/// This is always unparsed data, including after JSON deserialization.
/// It contains the complete observed source line (prefix and ending included),
/// not invented words or a fallback terminator. Consumers needing parsed
/// content must use the corresponding parsed `DependentTier` variant instead.
// The JSON shape of an `UnparsedTier`, before its text is admitted. Its doc
// comment is the schema's description of the public type.
#[derive(Deserialize, JsonSchema)]
#[schemars(rename = "UnparsedTier")]
struct UnparsedTierWire {
    /// The complete observed tier line: `%`, its label, and the rest of one
    /// tier line (a line break inside it is a CHAT continuation, a line
    /// break followed by a tab), with at most one line ending.
    #[schemars(schema_with = "any_tier_line_schema")]
    source: SmolStr,
}

impl TryFrom<UnparsedTierWire> for UnparsedTier {
    type Error = UnparsedTierError;

    fn try_from(wire: UnparsedTierWire) -> Result<Self, UnparsedTierError> {
        Self::new(Location::Unlocated, wire.source)
    }
}

/// Why a text is not one labelled dependent-tier line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum UnparsedTierError {
    /// The text does not start with `%` and a label.
    #[error("retained dependent-tier source must start with '%' and a tier label")]
    NoLabel,
    /// The text is more than one line of a CHAT file.
    #[error(
        "retained dependent-tier source must be one tier line: a line break inside it must be a CHAT continuation (a line break followed by a tab)"
    )]
    SeveralLines,
}

/// A dependent-tier line split at its label: `%label`, then whatever follows.
///
/// Shared with the free-text judgment
/// ([`UnreadableTextTier::judge_line`](super::UnreadableTextTier::judge_line)),
/// so a retained line and a judged line are split the same way.
pub(super) struct LineEnvelope<'a> {
    /// The label, without its `%`: the run before the first `:` or
    /// whitespace character.
    pub(super) label: &'a str,
    /// The text after `:<TAB>`, without the line's own ending, when the
    /// separator directly follows the label. Internal continuation breaks
    /// stay in the body.
    pub(super) body: Option<&'a str>,
}

/// `line` without its own line ending, when it has one.
fn without_line_ending(line: &str) -> &str {
    line.strip_suffix("\r\n")
        .or_else(|| line.strip_suffix('\n'))
        .or_else(|| line.strip_suffix('\r'))
        .unwrap_or(line)
}

impl<'a> LineEnvelope<'a> {
    /// `None` when the line does not start with `%`.
    pub(super) fn of(line: &'a str) -> Option<Self> {
        let labelled = without_line_ending(line).strip_prefix('%')?;
        let label_end = labelled
            .find([':', ' ', '\t', '\r', '\n'])
            .unwrap_or(labelled.len());
        let (label, rest) = labelled.split_at(label_end);
        Some(Self {
            label,
            body: rest.strip_prefix(":\t"),
        })
    }
}

/// Whether `source` is one tier line of a CHAT file, as a parser retains
/// it: its own line ending at most once, at the end, and every other line
/// break a CHAT continuation, which is a run of line breaks followed by a
/// tab.
///
/// A parser cannot retain anything else, because a line break followed by
/// any other character starts the next line of the file. From JSON such a
/// text would be written back as two lines, the second read as a tier or a
/// main line of its own. The schema states the same rule
/// ([`retained_line_pattern`]).
fn is_one_tier_line(source: &str) -> bool {
    let mut characters = without_line_ending(source).chars().peekable();
    while let Some(character) = characters.next() {
        if matches!(character, '\r' | '\n') {
            // One line ending (a CRLF pair is one), then the tab: a second
            // ending would be a blank line, which no continuation spans.
            if character == '\r' {
                characters.next_if_eq(&'\n');
            }
            if characters.next_if_eq(&'\t').is_none() {
                return false;
            }
        }
    }
    true
}

/// One observed dependent-tier line with its exact label and body borrowed.
/// Parsers can lower it before acquiring ownership of the complete source.
#[must_use]
pub struct ObservedTierLine<'source> {
    source: &'source str,
    label: NonEmptyStr<'source>,
    body: Option<&'source str>,
    location: Location,
}

impl<'source> ObservedTierLine<'source> {
    /// Admit a complete tier line, including its original ending if present.
    ///
    /// # Errors
    /// Returns an error when the source lacks a label or contains a second
    /// line that is not a CHAT continuation.
    pub fn new(
        location: impl Into<Location>,
        source: &'source str,
    ) -> Result<Self, UnparsedTierError> {
        let envelope = LineEnvelope::of(source).ok_or(UnparsedTierError::NoLabel)?;
        let label = NonEmptyStr::new(envelope.label).map_err(|_| UnparsedTierError::NoLabel)?;
        if !is_one_tier_line(source) {
            return Err(UnparsedTierError::SeveralLines);
        }
        Ok(Self {
            source,
            label,
            body: envelope.body,
            location: location.into(),
        })
    }

    /// Admit a line delimited by a parser and report a producer defect when
    /// the supplied source cannot be a single dependent-tier line.
    ///
    /// # Errors
    ///
    /// The finding of the reported tool failure when the source is not one
    /// tier line: what a parser drops the line with
    /// ([`crate::model::DependentLowering::Dropped`]), so the loss is
    /// recorded on the utterance, never silent.
    pub fn for_parser(
        location: impl Into<Location>,
        source: &'source str,
        errors: &(impl ErrorSink + ?Sized),
    ) -> Result<Self, crate::RecoveryFinding> {
        let location = location.into();
        Self::new(location, source).map_err(|error| {
            crate::RecoveryFinding::report_tool_failure(
                errors,
                location,
                format!("a parser retained text that is not a dependent-tier line: {error}"),
            )
        })
    }

    /// The original tier's location.
    #[must_use]
    pub const fn location(&self) -> Location {
        self.location
    }

    pub(crate) const fn label(&self) -> NonEmptyStr<'source> {
        self.label
    }

    pub(crate) const fn body(&self) -> Option<&'source str> {
        self.body
    }

    /// Retain the line and label with their completed source admission.
    pub(crate) fn into_owned(self) -> UnparsedTier {
        UnparsedTier {
            source: self.source.into(),
            label: self.label.into_owned(),
            location: self.location,
        }
    }
}

impl UnparsedTier {
    /// Retain observed source as unparsed data, never as parsed content.
    ///
    /// The one validating constructor of a retained tier line, for a parser
    /// and for JSON alike: `source` must start with `%` and a nonempty
    /// label, and be one tier line.
    pub fn new(
        location: impl Into<Location>,
        source: impl Into<SmolStr>,
    ) -> Result<Self, UnparsedTierError> {
        let location = location.into();
        let source = source.into();
        let label = ObservedTierLine::new(location, &source)?.label.into_owned();
        Ok(Self {
            source,
            label,
            location,
        })
    }

    /// Retain the exact line a parser could not read.
    ///
    /// # Errors
    ///
    /// As [`ObservedTierLine::for_parser`].
    pub fn retain(
        location: impl Into<Location>,
        source: &str,
        errors: &(impl ErrorSink + ?Sized),
    ) -> Result<Self, crate::RecoveryFinding> {
        ObservedTierLine::for_parser(location, source, errors).map(ObservedTierLine::into_owned)
    }

    /// Complete observed tier source, including its prefix and line ending.
    #[must_use]
    pub fn source(&self) -> &str {
        &self.source
    }

    /// The line's own label, without its `%`: `mor` for a `%mor` line.
    /// Never empty.
    #[must_use]
    pub fn label(&self) -> &str {
        self.label.as_str()
    }

    /// The text after `:<TAB>`, without the line's own ending, when the
    /// separator directly follows the label. `None` for a line with no
    /// separator there.
    pub(crate) fn body(&self) -> Option<&str> {
        LineEnvelope::of(&self.source).and_then(|envelope| envelope.body)
    }

    /// Location of the retained source, if known.
    #[must_use]
    pub const fn location(&self) -> Location {
        self.location
    }

    /// Re-express the retained line's location without changing its contents.
    #[must_use]
    pub fn map_location(mut self, project: impl FnOnce(Span) -> Span) -> Self {
        self.location = self.location.map(project);
        self
    }
}

// ---------------------------------------------------------------------------
// A structured tier's retained line
// ---------------------------------------------------------------------------

mod sealed {
    /// The structured-tier labels are a closed set owned by this module.
    pub trait Sealed {}
}

/// The label of a structured tier that has a recovery variant of its own,
/// as a type.
///
/// Sealed: the six labels declared below are the only implementations.
pub trait StructuredTierLabel: sealed::Sealed + Copy + fmt::Debug + PartialEq + 'static {
    /// The tier the label names.
    const KIND: StandardDependentTierKind;
}

/// Declares the structured-tier labels from one table: the marker type and
/// the standard tier it names.
macro_rules! structured_tier_labels {
    ($( $(#[$doc:meta])* $name:ident => $kind:ident, )+) => {
        $(
            $(#[$doc])*
            #[derive(Clone, Copy, Debug, PartialEq, Eq)]
            pub enum $name {}

            impl sealed::Sealed for $name {}

            impl StructuredTierLabel for $name {
                const KIND: StandardDependentTierKind = StandardDependentTierKind::$kind;
            }
        )+
    };
}

structured_tier_labels! {
    /// The `%mor` label.
    MorLine => Mor,
    /// The `%gra` label.
    GraLine => Gra,
    /// The `%pho` label.
    PhoLine => Pho,
    /// The `%mod` label.
    ModLine => Mod,
    /// The `%sin` label.
    SinLine => Sin,
    /// The `%wor` label.
    WorLine => Wor,
}

/// A retained line whose label is not the label of the tier it was offered
/// as. The line is handed back so the caller keeps it.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("a %{expected} line was expected, but the retained line is labelled %{}", .line.label())]
pub struct UnparsedLabelMismatch {
    expected: &'static str,
    line: UnparsedTier,
}

impl UnparsedLabelMismatch {
    /// The label the line was offered under, without its `%`.
    #[must_use]
    pub const fn expected(&self) -> &'static str {
        self.expected
    }

    /// The line, returned to the caller unchanged.
    #[must_use]
    pub fn into_line(self) -> UnparsedTier {
        self.line
    }
}

impl UnparsedTier {
    /// This line, proved to carry `expected` as its label. The one label
    /// check every typed recovery payload makes.
    pub(crate) fn labelled(self, expected: &'static str) -> Result<Self, UnparsedLabelMismatch> {
        if self.label() == expected {
            Ok(self)
        } else {
            Err(UnparsedLabelMismatch {
                expected,
                line: self,
            })
        }
    }
}

/// The retained line of a structured tier (`%mor`, `%gra`, `%pho`, `%mod`,
/// `%sin`, `%wor`) whose body could not be read, proved to carry the label
/// `L`.
///
/// A value comes from [`TryFrom<UnparsedTier>`], which checks the label, so
/// the `UnparsedMod` variant cannot hold a `%com` line, from a parser or
/// from JSON. On the wire it is exactly an [`UnparsedTier`]. It reads as
/// one too (`Deref`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(try_from = "UnparsedTier", bound(deserialize = ""))]
pub struct UnparsedStructuredTier<L: StructuredTierLabel> {
    raw: UnparsedTier,
    label: PhantomData<fn() -> L>,
}

impl<L: StructuredTierLabel> TryFrom<UnparsedTier> for UnparsedStructuredTier<L> {
    type Error = UnparsedLabelMismatch;

    fn try_from(raw: UnparsedTier) -> Result<Self, UnparsedLabelMismatch> {
        Ok(Self {
            raw: raw.labelled(L::KIND.key())?,
            label: PhantomData,
        })
    }
}

impl<L: StructuredTierLabel> UnparsedStructuredTier<L> {
    /// For a parser: retain a line of this tier whose body it could not
    /// read.
    ///
    /// # Errors
    ///
    /// The finding of the reported internal error when the text is not one
    /// line of this tier: a defect of the calling parser, which chose the
    /// tier from the line's own label, and what it drops the line with.
    pub fn retain(
        location: impl Into<Location>,
        source: &str,
        errors: &(impl ErrorSink + ?Sized),
    ) -> Result<Self, crate::RecoveryFinding> {
        let line = UnparsedTier::retain(location, source, errors)?;
        Self::try_from(line).map_err(|mismatch| {
            crate::RecoveryFinding::report_tool_failure(
                errors,
                mismatch.line.location(),
                mismatch.to_string(),
            )
        })
    }

    /// The retained line.
    #[must_use]
    pub const fn raw(&self) -> &UnparsedTier {
        &self.raw
    }

    /// Re-express the retained line's location without changing its contents.
    #[must_use]
    pub fn map_location(self, project: impl FnOnce(Span) -> Span) -> Self {
        Self {
            raw: self.raw.map_location(project),
            label: PhantomData,
        }
    }

    /// The recovery this retained line is: it withdraws the alignment trust
    /// of its own tier, named by the label type.
    pub(crate) const fn recovery(&self) -> UnparsedRecovery<'_> {
        UnparsedRecovery::Aligned(L::KIND, &self.raw)
    }
}

impl<L: StructuredTierLabel> std::ops::Deref for UnparsedStructuredTier<L> {
    type Target = UnparsedTier;

    fn deref(&self) -> &UnparsedTier {
        &self.raw
    }
}

/// Written as the retained line and nothing else.
impl<L: StructuredTierLabel> Serialize for UnparsedStructuredTier<L> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.raw.serialize(serializer)
    }
}

impl<L: StructuredTierLabel> crate::model::SemanticEq for UnparsedStructuredTier<L> {
    fn semantic_eq(&self, other: &Self) -> bool {
        self.raw.semantic_eq(&other.raw)
    }
}

impl<L: StructuredTierLabel> crate::model::SemanticDiff for UnparsedStructuredTier<L> {
    fn semantic_diff_into(
        &self,
        other: &Self,
        path: &mut crate::model::SemanticPath,
        report: &mut crate::model::SemanticDiffReport,
        ctx: &mut crate::model::SemanticDiffContext,
    ) {
        // The retained line is the whole semantic content.
        self.raw.semantic_diff_into(&other.raw, path, report, ctx);
    }
}

impl<L: StructuredTierLabel> crate::SpanShift for UnparsedStructuredTier<L> {
    fn try_map_spans<E>(self, map: &mut impl FnMut(Span) -> Result<Span, E>) -> Result<Self, E> {
        Ok(Self {
            raw: self.raw.try_map_spans(map)?,
            label: PhantomData,
        })
    }
}

/// Whether retained recovery withdraws a particular alignment guarantee.
pub(crate) enum UnparsedRecovery<'a> {
    /// A structured tier kept as source. It is named by its standard kind;
    /// the alignment domain it withdraws is the model's one table from kind
    /// to domain, the same a parser records explicit damage through.
    Aligned(
        crate::generated::dependent_tier_labels::StandardDependentTierKind,
        &'a UnparsedTier,
    ),
    /// A refused Phon companion. It withdraws its own alignment guarantee like
    /// any aligned tier, but its diagnostic belongs to the Phon admission
    /// edge, which reports presence, group pause or grammar, exactly one.
    PhonCompanion(crate::model::ParseHealthTier),
    /// An unreadable free-text tier. Its one diagnostic was reported when it
    /// was judged, and it has no alignment domain; it still withdraws the
    /// utterance's parse-clean standing, so validation cannot certify it.
    UnreadableText,
}

impl UnparsedRecovery<'_> {
    /// The generic "source is unparsed" diagnostic location, for the recovery
    /// kinds that have no more specific owner.
    pub(crate) const fn generic_diagnostic_location(&self) -> Option<crate::Location> {
        match self {
            Self::Aligned(_, raw) => Some(raw.location()),
            Self::PhonCompanion(_) | Self::UnreadableText => None,
        }
    }

    pub(crate) const fn taint(&self, health: &mut crate::model::ParseHealthState) {
        match self {
            Self::Aligned(kind, _) => health.mark_dependent_tier(*kind),
            Self::PhonCompanion(tier) => health.mark(*tier),
            Self::UnreadableText => health.record_recovery_without_domain(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::dependent_tier::DependentTier;

    /// The six structured recovery variants and the label each holds.
    const STRUCTURED: [(&str, &str); 6] = [
        ("UnparsedMor", "mor"),
        ("UnparsedGra", "gra"),
        ("UnparsedPho", "pho"),
        ("UnparsedMod", "mod"),
        ("UnparsedSin", "sin"),
        ("UnparsedWor", "wor"),
    ];

    /// The four Phon recovery variants and the label each holds.
    const COMPANIONS: [(&str, &str); 4] = [
        ("UnparsedModsyl", "modsyl"),
        ("UnparsedPhosyl", "phosyl"),
        ("UnparsedPhoaln", "phoaln"),
        ("UnparsedPhoint", "phoint"),
    ];

    fn read(variant: &str, source: &str) -> Result<DependentTier, serde_json::Error> {
        serde_json::from_value(serde_json::json!({"type": variant, "data": {"source": source}}))
    }

    /// Guards: Retained-tier admission preserves one logical line and rejects injected lines.
    /// Kind: boundary
    /// Not a type: Checked retained lines own one labelled logical tier and phantom label states
    ///   restrict structured recovery payloads. Raw label LF CRLF and continuation spellings
    ///   require lexical admission before line ownership.
    /// State: none
    /// Concurrency: none
    #[test]
    fn a_retained_line_is_one_labelled_tier_line() -> Result<(), Box<dyn std::error::Error>> {
        for admitted in [
            "%com:\tx\n",
            "%com:\tx",
            "%com:\tx\r\n",
            "%com:\tx\n\ty\n",
            "%com:\tx\r\n\ty\r\n",
            "%com:\tx\r\ty\r",
            "%mor foo\n",
            "%xfoo\n",
        ] {
            let line = UnparsedTier::new(Location::Unlocated, admitted)
                .map_err(|error| format!("{admitted}: {error:?}"))?;
            assert_eq!(line.source(), admitted);
        }
        for (refused, why) in [
            ("", UnparsedTierError::NoLabel),
            ("com:\tx\n", UnparsedTierError::NoLabel),
            ("%:\tx\n", UnparsedTierError::NoLabel),
            ("% com:\tx\n", UnparsedTierError::NoLabel),
            ("*MOT:\thi .\n", UnparsedTierError::NoLabel),
            (
                "%com:\tx\n*MOT:\tinjected .\n",
                UnparsedTierError::SeveralLines,
            ),
            ("%com:\tx\n%mor:\ty\n", UnparsedTierError::SeveralLines),
            ("%com:\tx\n\n", UnparsedTierError::SeveralLines),
            // A blank line before a tab-led line is no continuation: a
            // continuation is one line ending and its tab.
            ("%com:\tx\n\n\ty\n", UnparsedTierError::SeveralLines),
            ("%com:\tx\r\n\r\n\ty\r\n", UnparsedTierError::SeveralLines),
            ("%com:\tx\r\r\ty\r", UnparsedTierError::SeveralLines),
        ] {
            assert_eq!(
                UnparsedTier::new(Location::Unlocated, refused),
                Err(why),
                "{refused:?}"
            );
        }
        let line = UnparsedTier::new(Location::Unlocated, "%xfoo:\ta\n\tb\n")
            .map_err(|error| format!("a line: {error:?}"))?;
        assert_eq!(line.label(), "xfoo");
        assert_eq!(line.body(), Some("a\n\tb"));
        assert_eq!(
            UnparsedTier::new(Location::Unlocated, "%mor foo\n")
                .map_err(|error| format!("a line: {error:?}"))?
                .body(),
            None
        );
        Ok(())
    }

    /// Every recovery variant reads only one line of its own tier, and its
    /// schema pattern states the same refusals.
    /// Guards: All structured recovery variants enforce their own label and one-line schema.
    /// Kind: wire
    /// Not a type: Checked retained lines own one labelled logical tier and phantom label states
    ///   restrict structured recovery payloads. Ten JSON variant tags and independent regular
    ///   expressions must reject prefix collisions and second physical tier lines.
    /// State: none
    /// Concurrency: none
    #[test]
    fn every_recovery_variant_refuses_another_line_and_a_second_line()
    -> Result<(), Box<dyn std::error::Error>> {
        for (variant, label) in STRUCTURED.into_iter().chain(COMPANIONS) {
            let own = format!("%{label}:\tx\n");
            let pattern = regex::Regex::new(&retained_line_pattern(label))
                .map_err(|error| format!("a pattern: {error:?}"))?;
            for (source, admitted) in [
                (own.clone(), true),
                (format!("%{label}:\tx\n\ty\n"), true),
                (format!("%{label}"), true),
                // Another tier's label, and a longer label that begins alike.
                ("%com:\tx\n".to_owned(), false),
                (format!("%{label}x:\tx\n"), false),
                (format!("{label}:\tx\n"), false),
                // A second line of the file.
                (format!("{own}*MOT:\tinjected .\n"), false),
                (format!("{own}%com:\tx\n"), false),
                ("%com:\tx\n*MOT:\tinjected .\n".to_owned(), false),
            ] {
                assert_eq!(
                    read(variant, &source).is_ok(),
                    admitted,
                    "{variant} {source:?}"
                );
                assert_eq!(pattern.is_match(&source), admitted, "{variant} {source:?}");
            }
            // What is read is written back as the same single line.
            let tier = read(variant, &own).map_err(|error| format!("its own line: {error:?}"))?;
            assert_eq!(tier.kind(), label);
            assert_eq!(
                serde_json::to_value(&tier).map_err(|error| format!("json: {error:?}"))?,
                serde_json::json!({"type": variant, "data": {"source": own}})
            );
        }
        Ok(())
    }

    /// Guards: Structured recovery conversion preserves mismatches and reports internal retention
    ///   defects.
    /// Kind: boundary
    /// Not a type: Checked retained lines own one labelled logical tier and phantom label states
    ///   restrict structured recovery payloads. Raw Com-to-Mod and Gra-to-Mor attempts must fail
    ///   before phantom labelled payloads can be created.
    /// State: none
    /// Concurrency: none
    #[test]
    fn a_structured_payload_exists_only_for_its_own_label() -> Result<(), Box<dyn std::error::Error>>
    {
        let line = |text: &str| -> Result<_, Box<dyn std::error::Error>> {
            Ok(UnparsedTier::new(Location::Unlocated, text)
                .map_err(|error| format!("a line: {error:?}"))?)
        };
        assert!(UnparsedStructuredTier::<ModLine>::try_from(line("%mod:\tx\n")?).is_ok());
        let mismatch = UnparsedStructuredTier::<ModLine>::try_from(line("%com:\tx\n")?)
            .err()
            .ok_or("a %com line is not a %mod line")?;
        assert_eq!(mismatch.expected(), "mod");
        assert_eq!(mismatch.into_line().source(), "%com:\tx\n");
        // A parser's defect is reported, and nothing is retained.
        let errors = crate::ErrorCollector::new();
        assert!(
            UnparsedStructuredTier::<MorLine>::retain(
                Location::Unlocated,
                "%gra:\t1|0|ROOT\n",
                &errors
            )
            .is_err()
        );
        assert!(UnparsedTier::retain(Location::Unlocated, "no label\n", &errors).is_err());
        let reported = errors.into_vec();
        assert_eq!(reported.len(), 2);
        assert!(
            reported
                .iter()
                .all(|error| error.code == crate::ErrorCode::InternalError)
        );
        // Each label has its own schema definition and pattern.
        assert_eq!(
            UnparsedStructuredTier::<WorLine>::schema_name(),
            "RetainedWorLine"
        );
        Ok(())
    }

    /// The schema of a retained line whose label it does not know still
    /// states the one-line rule.
    /// Guards: Unknown-label schemas still constrain retained source to one labelled line.
    /// Kind: wire
    /// Not a type: Checked retained lines own one labelled logical tier and phantom label states
    ///   restrict structured recovery payloads. The emitted regular expression must reject missing
    ///   labels and injected main-tier bytes.
    /// State: none
    /// Concurrency: none
    #[test]
    fn an_unknown_label_line_schema_states_the_one_line_rule()
    -> Result<(), Box<dyn std::error::Error>> {
        let schema = serde_json::to_value(schemars::schema_for!(UnparsedTier))
            .map_err(|error| format!("schema: {error:?}"))?;
        let pattern = schema["properties"]["source"]["pattern"]
            .as_str()
            .ok_or("a pattern")?;
        let pattern = regex::Regex::new(pattern).map_err(|error| format!("a regex: {error:?}"))?;
        assert!(pattern.is_match("%xnote:\tbroken\n"));
        assert!(!pattern.is_match("%xnote:\ta\n*MOT:\tb .\n"));
        assert!(!pattern.is_match("xnote:\ta\n"));
        assert!(!pattern.is_match("%:\ta\n"));
        Ok(())
    }
}
