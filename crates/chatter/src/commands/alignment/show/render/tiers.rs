//! Source-bound alignment selection and domain-indexed display.

use super::super::AlignmentView;
use crate::cli::AlignmentTier;
use std::marker::PhantomData;
use talkbank_model::ParseError;
use talkbank_model::alignment::helpers::{PositionalDomain, TierPosition, collect_tier_items};
use talkbank_model::alignment::{
    AlignmentPair, GraPairing, GraPairingUnavailable, MainTierAlignment, MainWordIndex,
    MorAlignment, MorItemIndex, PhoAlignment, PhoItemIndex, SinAlignment, SinItemIndex,
    TierAlignmentResult,
};
use talkbank_model::model::{Mor, PhoItem, SinItem, WriteChat};
use talkbank_model::{AlignmentSet, Utterance};

/// One actual utterance and its attached completed relationship inventory.
struct AlignmentInput<'u> {
    utterance: &'u Utterance,
    alignments: &'u AlignmentSet,
}
impl<'u> AlignmentInput<'u> {
    fn of(utterance: &'u Utterance) -> Option<Self> {
        Some(Self {
            utterance,
            alignments: utterance.alignments()?,
        })
    }
    fn select(&self, tier: AlignmentTier) -> Option<SelectedTier<'u>> {
        let selected = match tier {
            AlignmentTier::Mor => Tier::Mor(MainAlignment::<MorItemIndex>::of(self)?),
            AlignmentTier::Pho => Tier::Pho(MainAlignment::<PhoItemIndex>::of(self)?),
            AlignmentTier::Sin => Tier::Sin(MainAlignment::<SinItemIndex>::of(self)?),
            AlignmentTier::Gra => {
                self.alignments.gra.as_ref()?;
                Tier::Gra(self.utterance.gra_pairing())
            }
        };
        Some(SelectedTier(selected))
    }
}

/// A selected domain carries its required relationship, so rendering cannot
/// repeat presence checks or independently pair source and metadata.
struct SelectedTier<'u>(Tier<'u>);
enum Tier<'u> {
    Mor(MainAlignment<'u, MorItemIndex>),
    Gra(Result<GraPairing<'u>, GraPairingUnavailable>),
    Pho(MainAlignment<'u, PhoItemIndex>),
    Sin(MainAlignment<'u, SinItemIndex>),
}
impl SelectedTier<'_> {
    fn render(
        self,
        ordinal: usize,
        view: AlignmentView,
    ) -> crate::exit_codes::CommandResult<(usize, usize)> {
        match self.0 {
            Tier::Mor(table) => table.render(ordinal, view),
            Tier::Gra(pairing) => render_gra(pairing, ordinal, view),
            Tier::Pho(table) => table.render(ordinal, view),
            Tier::Sin(table) => table.render(ordinal, view),
        }
    }
}

enum Selection<'u> {
    All,
    One(SelectedTier<'u>),
}
/// Admission retains the exact source owner through filtered or complete output.
pub(super) struct UtteranceDisplay<'u> {
    input: AlignmentInput<'u>,
    selection: Selection<'u>,
}
impl<'u> UtteranceDisplay<'u> {
    pub(super) fn admit(utterance: &'u Utterance, filter: Option<AlignmentTier>) -> Option<Self> {
        let input = AlignmentInput::of(utterance)?;
        let selection = match filter {
            None => Selection::All,
            Some(tier) => Selection::One(input.select(tier)?),
        };
        Some(Self { input, selection })
    }
    pub(super) fn render(
        self,
        ordinal: usize,
        view: AlignmentView,
    ) -> crate::exit_codes::CommandResult<(usize, usize)> {
        if let AlignmentView::Full = view {
            super::header::render_utterance_header(
                ordinal,
                self.input.utterance.main.speaker.as_str(),
                &self.input.utterance.main.content.to_content_string(),
            )?;
        }
        let (shown, errors) = match self.selection {
            Selection::One(tier) => tier.render(ordinal, view)?,
            Selection::All => {
                let mut shown = 0;
                let mut errors = 0;
                for kind in [
                    AlignmentTier::Mor,
                    AlignmentTier::Gra,
                    AlignmentTier::Pho,
                    AlignmentTier::Sin,
                ] {
                    if let Some(tier) = self.input.select(kind) {
                        let (count, findings) = tier.render(ordinal, view)?;
                        shown += count;
                        errors += findings;
                    }
                }
                (shown, errors)
            }
        };
        if shown == 0 && matches!(view, AlignmentView::Full) {
            outln!("  (No alignments for selected tier type)");
        }
        Ok((shown, errors))
    }
}

trait MainDomain: Sized + Copy + From<usize> + Into<usize> + PartialEq {
    type Alignment: MainTierAlignment<Target = Self, Pair = AlignmentPair<MainWordIndex, Self>>;
    type Item: WriteChat;
    const DOMAIN: PositionalDomain;
    const NAME: &'static str;
    const PREFIX: &'static str;
    fn alignment(set: &AlignmentSet) -> Option<&Self::Alignment>;
    fn item(utterance: &Utterance, index: Self) -> Option<&Self::Item>;
}
impl MainDomain for MorItemIndex {
    type Alignment = MorAlignment;
    type Item = Mor;
    const DOMAIN: PositionalDomain = PositionalDomain::Mor;
    const NAME: &'static str = "Mor";
    const PREFIX: &'static str = "%mor";
    fn alignment(set: &AlignmentSet) -> Option<&Self::Alignment> {
        set.mor.as_ref()
    }
    fn item(utterance: &Utterance, index: Self) -> Option<&Self::Item> {
        utterance.mor_tier()?.item(index)
    }
}
impl MainDomain for PhoItemIndex {
    type Alignment = PhoAlignment;
    type Item = PhoItem;
    const DOMAIN: PositionalDomain = PositionalDomain::Pho;
    const NAME: &'static str = "Pho";
    const PREFIX: &'static str = "%pho";
    fn alignment(set: &AlignmentSet) -> Option<&Self::Alignment> {
        set.pho.as_ref()
    }
    fn item(utterance: &Utterance, index: Self) -> Option<&Self::Item> {
        utterance.pho_item(index)
    }
}
impl MainDomain for SinItemIndex {
    type Alignment = SinAlignment;
    type Item = SinItem;
    const DOMAIN: PositionalDomain = PositionalDomain::Sin;
    const NAME: &'static str = "Sin";
    const PREFIX: &'static str = "%sin";
    fn alignment(set: &AlignmentSet) -> Option<&Self::Alignment> {
        set.sin.as_ref()
    }
    fn item(utterance: &Utterance, index: Self) -> Option<&Self::Item> {
        utterance.sin_tier()?.item(index)
    }
}
struct MainAlignment<'u, D: MainDomain> {
    utterance: &'u Utterance,
    alignment: &'u D::Alignment,
}
impl<'u, D: MainDomain> MainAlignment<'u, D> {
    fn of(input: &AlignmentInput<'u>) -> Option<Self> {
        Some(Self {
            utterance: input.utterance,
            alignment: D::alignment(input.alignments)?,
        })
    }
    fn render(
        self,
        ordinal: usize,
        view: AlignmentView,
    ) -> crate::exit_codes::CommandResult<(usize, usize)> {
        let main = MainDisplay::<D>::new(&self.utterance.main);
        match view {
            AlignmentView::Compact => {
                out!("Utt#{} Main→{}: ", ordinal + 1, D::NAME);
                for (index, pair) in self.alignment.pairs().enumerate() {
                    if index > 0 {
                        out!(", ");
                    }
                    let target = self.target_text(pair.target_index);
                    out!("\"{}\" → \"{}\"", main.for_pair(&pair), target);
                }
                outln!();
            }
            AlignmentView::Full => {
                outln!("Main → {} alignment:", D::PREFIX);
                for pair in self.alignment.pairs() {
                    let target = self.target_text(pair.target_index);
                    outln!("  \"{}\" → \"{}\"", main.for_pair(&pair), target);
                }
            }
        }
        Ok((1, render_errors(self.alignment.errors(), view)?))
    }
    fn target_text(&self, index: Option<D>) -> String {
        index
            .and_then(|index| D::item(self.utterance, index))
            .map(WriteChat::to_chat_string)
            .unwrap_or_else(|| "???".to_owned())
    }
}

fn render_gra(
    pairing: Result<GraPairing<'_>, GraPairingUnavailable>,
    ordinal: usize,
    view: AlignmentView,
) -> crate::exit_codes::CommandResult<(usize, usize)> {
    let table = match pairing {
        Ok(pairing) => pairing.into_table(),
        Err(_) => return Ok((0, 0)),
    };
    if let AlignmentView::Compact = view {
        out!("Utt#{} Mor→Gra: ", ordinal + 1);
        for (index, row) in table.rows().enumerate() {
            if index > 0 {
                out!(", ");
            }
            out!(
                "\"{}\" → \"{}\"",
                RowText(row.source()),
                RowText(row.relation())
            );
        }
        outln!();
    } else {
        outln!("%mor → %gra alignment:");
        for row in table.rows() {
            outln!(
                "  \"{}\" → \"{}\"",
                RowText(row.source()),
                RowText(row.relation())
            );
        }
    }
    Ok((1, render_errors(table.errors(), view)?))
}

/// A display sequence can only consume alignment pairs from its own domain.
struct MainDisplay<T> {
    positions: Vec<TierPosition>,
    domain: PhantomData<T>,
}
impl<T: MainDomain> MainDisplay<T> {
    fn new(main: &talkbank_model::MainTier) -> Self {
        Self {
            positions: collect_tier_items(&main.content.content, T::DOMAIN),
            domain: PhantomData,
        }
    }
    fn for_pair(&self, pair: &AlignmentPair<MainWordIndex, T>) -> &str {
        pair.source_index
            .and_then(|index| self.positions.get(index.as_usize()))
            .map(|position| position.text.as_str())
            .unwrap_or("???")
    }
}

/// A missing display side has explicit presentation spelling.
struct RowText<T>(Option<T>);
impl<T: std::fmt::Display> std::fmt::Display for RowText<T> {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.0 {
            Some(value) => value.fmt(out),
            None => out.write_str("???"),
        }
    }
}

/// Print alignment errors for a tier pair and return the count.
fn render_errors(
    errors: &[ParseError],
    view: AlignmentView,
) -> crate::exit_codes::CommandResult<usize> {
    if errors.is_empty() {
        return Ok(0);
    }

    if let AlignmentView::Compact = view {
        outln!("  ⚠ {} error(s)", errors.len());
    } else {
        outln!("  Errors:");
        for err in errors {
            outln!("    • {}", err.message);
        }
    }

    Ok(errors.len())
}
