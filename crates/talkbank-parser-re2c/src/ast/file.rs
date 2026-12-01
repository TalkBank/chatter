//! File lines and dependent-tier entries retain source separator provenance.

use super::{DependentTierParsed, MainTier};
use serde::Serialize;
use talkbank_model::TierParse;

/// A parsed CHAT file with its original input and source-owning lines.
///
/// The source cannot be replaced independently of the parse:
///
/// ```text
/// use talkbank_parser_re2c::ast::ChatFile;
/// fn replace_source<'a>(file: &mut ChatFile<'a>, foreign: &'a str) {
///     file.source = foreign;
/// }
/// ```
///
/// Lowering consumes the parsed file and moves the lines with their source.
#[derive(Debug, Clone, Serialize)]
pub struct ChatFile<'a> {
    lines: Vec<Line<'a>>,
    /// Original source text, needed for lossless `raw_text` reconstruction via spans.
    source: &'a str,
}

impl<'a> ChatFile<'a> {
    pub(crate) const fn from_parsed(lines: Vec<Line<'a>>, source: &'a str) -> Self {
        Self { lines, source }
    }

    /// Lines produced by the parser, each retaining its source evidence.
    #[cfg(test)]
    #[must_use]
    pub fn lines(&self) -> &[Line<'a>] {
        &self.lines
    }

    /// Consume the parsed file to inspect its source-owning lines.
    #[must_use]
    pub fn into_lines(self) -> Vec<Line<'a>> {
        self.lines
    }
}

/// A line in a CHAT file.
#[derive(Debug, Clone, Serialize)]
pub enum Line<'a> {
    Header(Box<LocatedHeader<'a>>),
    Utterance(Box<Utterance<'a>>),
    /// A main tier the grammar refused, with the dependent tiers written
    /// under it, kept as written.
    Unreadable(talkbank_model::model::UnreadableLine),
}

/// A main tier and the dependent tiers attached by the native line machine.
///
/// The parser's grouping is retained through lowering; callers cannot splice
/// independently parsed tiers into an observed utterance:
///
/// ```text
/// use talkbank_parser_re2c::ast::{DependentTierEntryParsed, LocatedMainTier, Utterance};
/// fn assemble<'a>(main_tier: LocatedMainTier<'a>, dependent_tiers: Vec<DependentTierEntryParsed<'a>>) -> Utterance<'a> {
///     Utterance { main_tier, dependent_tiers }
/// }
/// ```
///
/// Even an owned parsed utterance exposes its tier sequence only for reading:
///
/// ```text
/// use talkbank_parser_re2c::ast::Utterance;
/// fn discard_observed_tiers(utterance: &mut Utterance<'_>) {
///     utterance.dependent_tiers().clear();
/// }
/// ```
#[derive(Debug, Clone, Serialize)]
pub struct Utterance<'a> {
    main_tier: LocatedMainTier<'a>,
    /// Whether parsing and recovering the main tier reported an error. Not
    /// part of the syntax tree's wire form; it feeds the model's parse health.
    #[serde(skip)]
    main_parse: TierParse,
    dependent_tiers: Vec<DependentTierEntryParsed<'a>>,
}

impl<'a> Utterance<'a> {
    /// Consume the main tier and following tiers from one line-machine pass.
    pub(crate) const fn from_parsed(
        main_tier: LocatedMainTier<'a>,
        main_parse: TierParse,
        dependent_tiers: Vec<DependentTierEntryParsed<'a>>,
    ) -> Self {
        Self {
            main_tier,
            main_parse,
            dependent_tiers,
        }
    }

    /// Move the tiers and the main tier's parse record into the model adapter.
    pub(crate) fn into_parts(
        self,
    ) -> (
        LocatedMainTier<'a>,
        TierParse,
        Vec<DependentTierEntryParsed<'a>>,
    ) {
        (self.main_tier, self.main_parse, self.dependent_tiers)
    }

    /// Main tier retained with its syntax, source and locations.
    #[cfg(test)]
    #[must_use]
    pub const fn main_tier(&self) -> &LocatedMainTier<'a> {
        &self.main_tier
    }

    /// Following dependent tiers in the order observed by the parser.
    #[must_use]
    pub fn dependent_tiers(&self) -> &[DependentTierEntryParsed<'a>] {
        &self.dependent_tiers
    }
}

/// A main tier together with the locations the line machine measured for
/// it. The chumsky main-tier grammar sees tokens only, and after recovery it
/// may see a filtered stream whose indices no longer match the lexer's, so
/// only the line machine, which owns tokens and spans together, can place the
/// line, its speaker and its content. Constructed there and nowhere else.
#[derive(Debug, Clone, Serialize)]
pub struct LocatedMainTier<'a> {
    #[serde(flatten)]
    tier: MainTier<'a>,
    #[serde(skip)]
    locations: talkbank_model::MainTierLocations,
    #[serde(skip)]
    source: crate::source_text::SourceSlice<'a>,
}

impl<'a> LocatedMainTier<'a> {
    pub(crate) const fn new(
        tier: MainTier<'a>,
        locations: talkbank_model::MainTierLocations,
        source: crate::source_text::SourceSlice<'a>,
    ) -> Self {
        Self {
            tier,
            locations,
            source,
        }
    }

    /// Original source of the line used by native fragment contracts.
    #[cfg(test)]
    pub(crate) const fn source(&self) -> crate::source_text::SourceText<'a> {
        self.source.source()
    }

    #[cfg(test)]
    #[must_use]
    pub const fn tier(&self) -> &MainTier<'a> {
        &self.tier
    }

    /// Move the parsed tier together with its admitted geometry and source.
    pub(crate) fn into_parts(
        self,
    ) -> (
        MainTier<'a>,
        talkbank_model::MainTierLocations,
        crate::source_text::SourceText<'a>,
    ) {
        (self.tier, self.locations, self.source.source())
    }
}

/// A parsed dependent tier retains its payload and source as one admitted unit.
///
/// A caller cannot substitute a payload while retaining another tier's source:
///
/// ```text
/// use talkbank_parser_re2c::ast::{DependentTierEntryParsed, DependentTierParsed};
/// fn replace_payload<'a>(entry: &mut DependentTierEntryParsed<'a>, tier: DependentTierParsed<'a>) {
///     entry.tier = tier;
/// }
/// ```
#[derive(Debug, Clone, Serialize)]
pub struct DependentTierEntryParsed<'a> {
    tier: DependentTierParsed<'a>,
    #[serde(skip)]
    content_range: Option<talkbank_model::model::dependent_tier::DependentTierContentSpan>,
    /// The complete original tier line, including its selected ending.
    #[serde(skip)]
    source: crate::source_text::SourceSlice<'a>,
}

impl<'a> DependentTierEntryParsed<'a> {
    pub(crate) const fn from_lexed(
        tier: DependentTierParsed<'a>,
        content_range: Option<talkbank_model::model::dependent_tier::DependentTierContentSpan>,
        source: crate::source_text::SourceSlice<'a>,
    ) -> Self {
        Self {
            tier,
            content_range,
            source,
        }
    }

    /// The parsed payload cannot be replaced independently of its source.
    #[cfg(test)]
    pub const fn tier(&self) -> &DependentTierParsed<'a> {
        &self.tier
    }

    /// Move the admitted payload with its source and content geometry.
    pub(crate) fn into_parts(
        self,
    ) -> (
        DependentTierParsed<'a>,
        Option<talkbank_model::model::dependent_tier::DependentTierContentSpan>,
        crate::source_text::SourceSlice<'a>,
    ) {
        (self.tier, self.content_range, self.source)
    }
}

/// A header lowered to the shared model by the line machine, with its
/// original source. Fields cannot be replaced independently after admission.
#[derive(Debug, Clone, Serialize)]
pub struct LocatedHeader<'a> {
    header: talkbank_model::model::Header,
    #[serde(skip)]
    source: crate::source_text::SourceSlice<'a>,
}

impl<'a> LocatedHeader<'a> {
    pub(crate) const fn from_lexed(
        header: talkbank_model::model::Header,
        source: crate::source_text::SourceSlice<'a>,
    ) -> Self {
        Self { header, source }
    }

    /// Lowering transfers the header already built by the line machine.
    pub(crate) fn into_parts(self) -> (talkbank_model::Span, talkbank_model::model::Header) {
        (self.source.span(), self.header)
    }
}
