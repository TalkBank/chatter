//! Actual main/MOR producer and source-bound mismatch diagnostics.

use super::{MorAlignment, MorCardinality};
use crate::alignment::format::format_positional_mismatch;
use crate::alignment::helpers::{
    MorAlignableWordCount, MorItemCount, PositionalDomain, TierPosition, collect_tier_items,
    count_tier_positions, to_chat_display_string as to_string,
};
use crate::alignment::positional::{Correspondence, SourceCount, TargetCount};
use crate::model::{MainTier, MorTier, SemanticEq, Terminator};
use crate::{ErrorCode, ParseError};
use std::cell::OnceCell;

/// Align main tier to %mor tier.
///
/// Validates 1-1 alignment between main tier alignable words and %mor items,
/// including terminator presence and value matching.
/// The result includes placeholder pairs (`None` on one side) when lengths
/// differ so UI tools can still render positional mismatch tables.
#[must_use]
pub fn align_main_to_mor(main: &MainTier, mor: &MorTier) -> MorAlignment {
    MainMorphologyPositions::observe(main).align(mor)
}

/// The native MOR population of this exact main tier, shared with the unit
/// inventory before the completed result stores its counts.
#[derive(Clone, Copy)]
pub(crate) struct MainMorphologyPositions<'main> {
    main: &'main MainTier,
    count: MorAlignableWordCount,
}

impl<'main> MainMorphologyPositions<'main> {
    pub(crate) fn from_shared(
        observed: &crate::alignment::helpers::MorphologyAndSignPositions<'main>,
    ) -> Self {
        Self {
            main: observed.main(),
            count: observed.morphology(),
        }
    }

    pub(crate) fn observe(main: &'main MainTier) -> Self {
        let count = count_tier_positions(&main.content.content, PositionalDomain::Mor);
        Self {
            main,
            count: MorAlignableWordCount::new(count),
        }
    }

    pub(crate) const fn count(self) -> MorAlignableWordCount {
        self.count
    }

    pub(crate) fn align(self, mor: &MorTier) -> MorAlignment {
        MorAlignmentInput::observe(self, mor).finish()
    }
}

/// The observed populations belong to these exact tiers. Either diagnostic
/// may ask for their display rows, which are built and retained on demand.
struct MorAlignmentInput<'a> {
    main: &'a MainTier,
    mor: &'a MorTier,
    counts: MorCardinality,
    preview: OnceCell<MorPreview>,
}

struct MorPreview {
    main: Vec<TierPosition>,
    mor: Vec<TierPosition>,
}

impl<'a> MorAlignmentInput<'a> {
    fn observe(source: MainMorphologyPositions<'a>, mor: &'a MorTier) -> Self {
        Self {
            main: source.main,
            mor,
            counts: MorCardinality {
                main_words: source.count,
                mor_items: MorItemCount::new(mor.items.len()),
            },
            preview: OnceCell::new(),
        }
    }

    fn finish(self) -> MorAlignment {
        let mut errors = Vec::new();
        if let Some(mismatch) = self.terminator_mismatch() {
            errors.push(mismatch.into_error());
        }
        if let Some(error) = self.count_error() {
            errors.push(error);
        }
        MorAlignment {
            rows: Correspondence::computed(
                SourceCount::new(self.counts.main_words()),
                TargetCount::new(self.counts.mor_items()),
            ),
            errors,
        }
    }

    fn preview(&self) -> &MorPreview {
        self.preview.get_or_init(|| MorPreview {
            main: collect_tier_items(&self.main.content.content, PositionalDomain::Mor),
            mor: self
                .mor
                .items
                .iter()
                .map(|item| TierPosition {
                    text: to_string(item),
                    description: None,
                })
                .collect(),
        })
    }

    fn count_error(&self) -> Option<ParseError> {
        let (code, suggestion) = match self.counts.main_words().cmp(&self.counts.mor_items()) {
            std::cmp::Ordering::Equal => return None,
            std::cmp::Ordering::Greater => (
                ErrorCode::MorCountMismatchTooFew,
                "Each alignable word in main tier must have corresponding %mor item",
            ),
            std::cmp::Ordering::Less => (
                ErrorCode::MorCountMismatchTooMany,
                "Remove extra %mor items or add corresponding words to main tier",
            ),
        };
        let preview = self.preview();
        let message =
            format_positional_mismatch("Main tier", "%mor tier", &preview.main, &preview.mor);
        Some(
            ParseError::at_location(code, self.main.location, message)
                .with_label_at(self.main.location, "Main tier")
                .with_label_at(self.mor.location, "%mor tier")
                .with_suggestion(suggestion),
        )
    }

    fn terminator_mismatch(&self) -> Option<TerminatorMismatch<'_, 'a>> {
        let main = self.main.content.terminator.as_ref()?;
        // One canonical spelling per variant. Geometry is not spelling.
        (!main.semantic_eq(&self.mor.terminator))
            .then_some(TerminatorMismatch { input: self, main })
    }
}

/// Only a present, different main terminator admits this diagnostic. A main
/// tier with no terminator may carry no `%mor` at all: that is the
/// utterance's one E707 edge (`check_morphosyntax_needs_terminator`), not a
/// terminator comparison.
/// The borrowed alignment input still owns the exact pair and its preview.
struct TerminatorMismatch<'input, 'source> {
    input: &'input MorAlignmentInput<'source>,
    main: &'source Terminator,
}

impl TerminatorMismatch<'_, '_> {
    fn into_error(self) -> ParseError {
        let main_spelling = self.main.to_string();
        let mor_spelling = self.input.mor.terminator.to_string();
        let suggestion = format!(
            "The %mor tier terminator must match the main tier terminator exactly\n\nAlignment preview:\n{}",
            self.preview(&main_spelling, &mor_spelling),
        );
        ParseError::at_location(
            ErrorCode::MorTerminatorValueMismatch,
            self.input.mor.location,
            format!(
                "Main tier terminator \"{main_spelling}\" does not match %mor terminator \"{mor_spelling}\"",
            ),
        )
        .with_suggestion(suggestion)
        .with_label_at(self.input.main.location, "Main tier")
        .with_label_at(self.input.mor.location, "%mor tier")
    }

    fn preview(&self, main_spelling: &str, mor_spelling: &str) -> String {
        let preview = self.input.preview();
        let mut out = String::from("Alignment (index: main | mor)\n");
        for idx in 0..preview.main.len().max(preview.mor.len()) {
            let index = idx.to_string();
            for _ in index.len()..3 {
                out.push(' ');
            }
            out.push_str(&index);
            out.push_str(": ");
            out.push_str(preview.main.get(idx).map_or("<none>", |item| &item.text));
            out.push_str(" | ");
            out.push_str(preview.mor.get(idx).map_or("<none>", |item| &item.text));
            out.push('\n');
        }
        out.push_str("end: ");
        out.push_str(main_spelling);
        out.push_str(" | ");
        out.push_str(mor_spelling);
        out.push('\n');
        out
    }
}
