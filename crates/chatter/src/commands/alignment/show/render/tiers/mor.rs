//! Stream MOR rows from the native utterance's selected source positions.

use std::ops::ControlFlow;

use talkbank_model::ParseError;
use talkbank_model::alignment::helpers::{MorPosition, MorPositionPayload};
use talkbank_model::alignment::{MorPairing, MorPairingRow};
use talkbank_model::model::{ChatWriter, WriteChat};

use super::{AlignmentInput, AlignmentView, MainRows, RowText};
use crate::exit_codes::CommandResult;

pub(super) enum MorDisplay<'a> {
    Computed(MorPairing<'a>),
    FindingsOnly(&'a [ParseError]),
}

impl<'a> MorDisplay<'a> {
    pub(super) fn of(input: &AlignmentInput<'a>) -> Option<Self> {
        if let Ok(pairing) = input.utterance.mor_pairing() {
            return Some(Self::Computed(pairing));
        }
        // The command loads native alignments. A blocked computation can
        // retain a finding even when there is no readable MOR tier.
        input
            .alignments
            .mor
            .as_ref()
            .map(|alignment| Self::FindingsOnly(alignment.errors()))
    }

    pub(super) fn render(
        self,
        ordinal: usize,
        view: AlignmentView,
    ) -> CommandResult<(usize, usize)> {
        let mut output = MainRows::start(ordinal, view, "Mor", "%mor")?;
        let errors = match self {
            Self::Computed(pairing) => {
                let result = pairing.try_visit_rows(&mut |row| {
                    let row = match row {
                        MorPairingRow::Matched { main, morphology } => {
                            RowText(Some(MainText(main)), Some(morphology.item()))
                        }
                        MorPairingRow::MainOnly(main) => RowText(Some(MainText(main)), None),
                        MorPairingRow::MorphologyOnly(item) => RowText(None, Some(item.item())),
                    };
                    output.write(row)
                });
                if let ControlFlow::Break(error) = result {
                    return Err(error);
                }
                pairing.alignment().errors()
            }
            Self::FindingsOnly(errors) => errors,
        };
        output.finish(errors)
    }
}

struct MainText<'a>(MorPosition<'a>);
impl WriteChat for MainText<'_> {
    fn write_chat<W: ChatWriter>(&self, out: &mut W) -> Result<(), W::Error> {
        // The table shows the selected spelling without its scoped annotations.
        match self.0.payload() {
            MorPositionPayload::Lexical(word) => word.word().write_chat(out),
            MorPositionPayload::Tag(tag) => out.write_str(tag.text()),
        }
    }
}
