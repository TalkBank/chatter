//! Source-bound alignment selection and domain-indexed display.

use super::super::AlignmentView;
use crate::cli::AlignmentTier;
use crate::exit_codes::{CommandResult, CommandStop};
use std::ops::ControlFlow;
use talkbank_model::ParseError;
use talkbank_model::alignment::{
    GraPairing, GraPairingUnavailable, NativePairing, PhoPairing, PositionalRow, SinPairing,
};
use talkbank_model::model::WriteChat;
use talkbank_model::{AlignmentSet, Utterance};

mod mor;
use mor::MorDisplay;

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
            AlignmentTier::Mor => Tier::Mor(MorDisplay::of(self)?),
            AlignmentTier::Pho => Tier::Pho(self.utterance.pho_pairing()?),
            AlignmentTier::Sin => Tier::Sin(self.utterance.sin_pairing()?),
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
    Mor(MorDisplay<'u>),
    Gra(Result<GraPairing<'u>, GraPairingUnavailable>),
    Pho(NativePairing<'u, PhoPairing<'u>>),
    Sin(NativePairing<'u, SinPairing<'u>>),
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
            Tier::Pho(pairing) => {
                render_native(pairing, ordinal, view, "Pho", "%pho", |pairing, output| {
                    pairing.try_visit_rows(&mut |row| {
                        output.write_positional(row, |main| main.alignment_text())
                    })?;
                    ControlFlow::Continue(pairing.findings())
                })
            }
            Tier::Sin(pairing) => {
                render_native(pairing, ordinal, view, "Sin", "%sin", |pairing, output| {
                    pairing.try_visit_rows(&mut |row| {
                        output.write_positional(row, |main| main.alignment_text())
                    })?;
                    ControlFlow::Continue(pairing.findings())
                })
            }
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

fn render_native<'a, P>(
    pairing: NativePairing<'a, P>,
    ordinal: usize,
    view: AlignmentView,
    name: &str,
    prefix: &str,
    visit: impl FnOnce(P, &mut MainRows) -> ControlFlow<CommandStop, &'a [ParseError]>,
) -> CommandResult<(usize, usize)> {
    let mut output = MainRows::start(ordinal, view, name, prefix)?;
    let findings = match pairing {
        NativePairing::Computed(pairing) => match visit(pairing, &mut output) {
            ControlFlow::Continue(findings) => findings,
            ControlFlow::Break(error) => return Err(error),
        },
        NativePairing::Blocked(findings) => findings,
    };
    output.finish(findings)
}

/// Main-tier table output owns the row separator and any fallible write.
struct MainRows {
    view: AlignmentView,
    separator: &'static str,
}

impl MainRows {
    fn start(ordinal: usize, view: AlignmentView, name: &str, prefix: &str) -> CommandResult<Self> {
        match view {
            AlignmentView::Compact => out!("Utt#{} Main→{name}: ", ordinal + 1),
            AlignmentView::Full => outln!("Main → {prefix} alignment:"),
        }
        Ok(Self {
            view,
            separator: "",
        })
    }

    fn write_positional<S, T: WriteChat, D: WriteChat>(
        &mut self,
        row: PositionalRow<S, T>,
        text: impl FnOnce(S) -> D,
    ) -> ControlFlow<CommandStop> {
        self.write(match row {
            PositionalRow::Matched(main, item) => RowText(Some(text(main)), Some(item)),
            PositionalRow::MainOnly(main) => RowText(Some(text(main)), None),
            PositionalRow::TierOnly(item) => RowText(None, Some(item)),
        })
    }

    fn write(&mut self, row: impl std::fmt::Display) -> ControlFlow<CommandStop> {
        let result = match self.view {
            AlignmentView::Compact => crate::stdout::write(format_args!("{}{row}", self.separator)),
            AlignmentView::Full => crate::stdout::write(format_args!("  {row}\n")),
        };
        match result {
            Ok(()) => {
                self.separator = ", ";
                ControlFlow::Continue(())
            }
            Err(error) => ControlFlow::Break(error),
        }
    }

    fn finish(self, findings: &[ParseError]) -> CommandResult<(usize, usize)> {
        if let AlignmentView::Compact = self.view {
            outln!();
        }
        Ok((1, render_errors(findings, self.view)?))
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
            out!("{}", RowText(row.source(), row.relation()));
        }
        outln!();
    } else {
        outln!("%mor → %gra alignment:");
        for row in table.rows() {
            outln!("  {}", RowText(row.source(), row.relation()));
        }
    }
    Ok((1, render_errors(table.errors(), view)?))
}

/// Borrowed aligned sides with explicit display spelling for absence.
struct RowText<S, T>(Option<S>, Option<T>);
impl<S: WriteChat, T: WriteChat> std::fmt::Display for RowText<S, T> {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str("\"")?;
        write_side(self.0.as_ref(), out)?;
        out.write_str("\" → \"")?;
        write_side(self.1.as_ref(), out)?;
        out.write_str("\"")
    }
}

fn write_side(
    value: Option<&impl WriteChat>,
    out: &mut std::fmt::Formatter<'_>,
) -> std::fmt::Result {
    match value {
        Some(value) => value.write_chat(out),
        None => out.write_str("???"),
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
