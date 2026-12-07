//! Main-tier to `%sin` alignment.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Sign_Tier>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

use super::helpers::{PositionalDomain, TierPosition, to_chat_display_string as to_string};
use super::indices::{MainWordIndex, SinItemIndex};
use super::positional::{Correspondence, SourceCount};
use super::traits::{AlignableTier, PositionAdmission, TierAlignmentResult, positional_rows};
use super::types::AlignmentPair;
use super::{NativePairing, SinPairing};
use crate::model::{MainTier, SinTier, Utterance};
use crate::{ErrorCode, ParseError};
use schemars::JsonSchema;
use talkbank_derive::SpanShift;

/// Typed pair for main↔`%sin` alignment.
pub type SinAlignmentPair = AlignmentPair<MainWordIndex, SinItemIndex>;

/// Result of aligning main tier words to %sin tier gesture/sign tokens.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, JsonSchema, SpanShift)]
pub struct SinAlignment {
    /// Alignment pairs ([`MainWordIndex`]↔[`SinItemIndex`])
    #[serde(rename = "pairs")]
    #[schemars(with = "Vec<SinAlignmentPair>")]
    rows: Correspondence<SinItemIndex>,

    /// Errors produced while checking `%sin` count/position alignment.
    errors: Vec<ParseError>,
}

impl Utterance {
    /// Borrow the attached native main-to-`%sin` rows or blocked findings.
    /// Returns `None` when there is no native computation to present.
    #[must_use]
    pub fn sin_pairing(&self) -> Option<NativePairing<'_, SinPairing<'_>>> {
        let alignment = self.alignments()?.sin.as_ref()?;
        NativePairing::from_native(&alignment.rows, alignment.errors(), || {
            Some(SinPairing::bind(
                &self.main.content.content,
                self.sin_tier()?.items.as_slice(),
                alignment.errors(),
            ))
        })
    }
}

impl SinAlignment {
    /// A refused native relationship carries its actual warning and no rows.
    pub(crate) fn blocked(warning: ParseError) -> Self {
        Self {
            rows: Correspondence::Blocked,
            errors: vec![warning],
        }
    }
    /// Stream retained native or explicit wire rows.
    pub fn pairs(&self) -> impl ExactSizeIterator<Item = SinAlignmentPair> + '_ {
        self.rows.pairs()
    }
    /// Findings owned by this computation or decoded wire observation.
    #[must_use]
    pub fn errors(&self) -> &[ParseError] {
        &self.errors
    }
    /// Whether the retained finding batch is empty.
    #[must_use]
    pub const fn is_error_free(&self) -> bool {
        self.errors.is_empty()
    }
}
impl PartialEq for SinAlignment {
    fn eq(&self, other: &Self) -> bool {
        self.pairs().eq(other.pairs()) && self.errors == other.errors
    }
}
impl TierAlignmentResult for SinAlignment {
    type Pair = SinAlignmentPair;
    fn pairs(&self) -> impl ExactSizeIterator<Item = Self::Pair> + '_ {
        self.pairs()
    }
    fn errors(&self) -> &[ParseError] {
        self.errors()
    }
}
impl super::MainTierAlignment for SinAlignment {
    type Target = SinItemIndex;
    fn source_for_target(&self, target: SinItemIndex) -> Option<MainWordIndex> {
        self.rows.source_for_target(target)
    }
    fn target_for_source(&self, source: MainWordIndex) -> Option<SinItemIndex> {
        self.rows.target_for_source(source)
    }
}

impl AlignableTier for SinTier {
    type Target = SinItemIndex;
    const DOMAIN: PositionalDomain = PositionalDomain::Sin;

    fn tier_name(&self) -> &'static str {
        "%sin tier"
    }

    fn target_count(&self) -> usize {
        self.item_count()
    }

    fn extract_target_items(&self) -> Vec<TierPosition> {
        self.items
            .iter()
            .map(|token| TierPosition {
                text: to_string(token),
                description: None,
            })
            .collect()
    }

    fn location(&self) -> crate::Location {
        self.location
    }

    fn error_code_too_few(&self) -> ErrorCode {
        ErrorCode::SinCountMismatchTooFew
    }

    fn error_code_too_many(&self) -> ErrorCode {
        ErrorCode::SinCountMismatchTooMany
    }

    fn suggestion_too_few(&self) -> &'static str {
        "Add gesture/sign tokens to %sin tier to match main tier words"
    }

    fn suggestion_too_many(&self) -> &'static str {
        "Remove extra gesture/sign tokens from %sin tier"
    }
}

/// Align main-tier content to `%sin` tokens using 1:1 positional pairing.
///
/// Count admission retains streamed correspondence through [`AlignableTier`].
#[must_use]
pub fn align_main_to_sin(main: &MainTier, sin: &SinTier) -> SinAlignment {
    MainSignPositions::observe(main).align(sin)
}

/// A source-bound inventory. A SIN alignment and its unit list read
/// the same count from the producing tier.
#[derive(Clone, Copy)]
pub(crate) struct MainSignPositions<'main> {
    main: &'main MainTier,
    count: SourceCount<SinItemIndex>,
}

impl<'main> MainSignPositions<'main> {
    pub(crate) fn from_shared(
        observed: &crate::alignment::helpers::MorphologyAndSignPositions<'main>,
    ) -> Self {
        Self {
            main: observed.main(),
            count: SourceCount::new(observed.signs()),
        }
    }

    pub(crate) fn observe(main: &'main MainTier) -> Self {
        let count =
            super::helpers::count_tier_positions(&main.content.content, PositionalDomain::Sin);
        Self {
            main,
            count: SourceCount::new(count),
        }
    }

    pub(crate) const fn count(self) -> usize {
        self.count.get()
    }

    pub(crate) fn align(self, sin: &SinTier) -> SinAlignment {
        match positional_rows(self.main, sin, self.count, || {
            super::helpers::collect_tier_items(&self.main.content.content, PositionalDomain::Sin)
        }) {
            PositionAdmission::Equal(rows) => SinAlignment {
                rows: rows.into_rows(),
                errors: Vec::new(),
            },
            PositionAdmission::Unequal { rows, error } => SinAlignment {
                rows,
                errors: vec![*error],
            },
        }
    }
}
