//! Pronunciation evidence is never replaced with an orthographic placeholder.

use talkbank_model::alignment::helpers::visit_pho_words;
use talkbank_model::{DependentTier, PhoItem, Word};

use super::PseudonymizationInput;
use super::plan::SelectedWords;

/// Evidence requiring refusal, not permission to drop or rewrite pronunciation.
pub enum PronunciationEvidence<'input> {
    /// Item addressed by the admitted main-to-phonology alignment pair.
    AlignedItem(&'input PhoItem),
    /// Structured pronunciation companion needs its own correspondence review.
    CompanionReview,
    /// A present phonology tier has no verified pair for the selected word.
    MissingAlignment,
}

/// Protected pronunciation evidence associated with a selected spoken word.
pub struct PronunciationRefusal<'input> {
    location: super::WordLocation,
    word: &'input Word,
    tier: &'input DependentTier,
    evidence: PronunciationEvidence<'input>,
}

impl PronunciationRefusal<'_> {
    /// Original spoken-word position retained by the selecting decision.
    pub fn location(&self) -> super::WordLocation {
        self.location
    }
    /// Original spoken word, never an independently matched pronunciation.
    pub fn word(&self) -> &Word {
        self.word
    }
    /// Original pronunciation tier retained without mutation.
    pub fn tier(&self) -> &DependentTier {
        self.tier
    }
    /// Sensitive evidence for the private receipt; all variants block output.
    pub fn evidence(&self) -> &PronunciationEvidence<'_> {
        &self.evidence
    }
}

pub(super) fn plan<'input>(
    input: &'input PseudonymizationInput<'_, '_>,
    selected: &SelectedWords<'_, 'input>,
) -> Vec<PronunciationRefusal<'input>> {
    let mut refusals = Vec::new();
    for utterance in input.document().utterances() {
        let alignments = utterance.alignments();
        let pho_alignment = alignments
            .and_then(|set| set.pho.as_ref())
            .filter(|alignment| alignment.is_error_free());
        let mod_alignment = alignments
            .and_then(|set| set.mod_.as_ref())
            .filter(|alignment| alignment.is_error_free());
        visit_pho_words(&utterance.main.content.content, &mut |position| {
            let word = position.word();
            let Some(preview) = selected.get(&(word as *const Word)) else {
                return;
            };
            for entry in &utterance.dependent_tiers {
                let evidence = match &entry.tier {
                    // Each alignment's targets are positions in its own
                    // tier's index space, so the item is read through the
                    // accessor of that space: a `%mod` position cannot be
                    // looked up in `%pho`.
                    DependentTier::Pho(_) => {
                        aligned_evidence(pho_alignment, position.index(), |index| {
                            utterance.pho_item(index)
                        })
                    }
                    DependentTier::Mod(_) => {
                        aligned_evidence(mod_alignment, position.index(), |index| {
                            utterance.mod_item(index)
                        })
                    }
                    DependentTier::Modsyl(_)
                    | DependentTier::Phosyl(_)
                    | DependentTier::Phoaln(_)
                    | DependentTier::UnparsedPho(_)
                    | DependentTier::UnparsedMod(_)
                    | DependentTier::UnparsedSin(_)
                    | DependentTier::UnparsedModsyl(_)
                    | DependentTier::UnparsedPhosyl(_)
                    | DependentTier::UnparsedPhoaln(_)
                    | DependentTier::Phoint(_)
                    | DependentTier::UnparsedPhoint(_) => PronunciationEvidence::CompanionReview,
                    DependentTier::UnreadableText(_)
                    | DependentTier::Mor(_)
                    | DependentTier::Gra(_)
                    | DependentTier::Sin(_)
                    | DependentTier::Act(_)
                    | DependentTier::Cod(_)
                    | DependentTier::Add(_)
                    | DependentTier::Com(_)
                    | DependentTier::Exp(_)
                    | DependentTier::Gpx(_)
                    | DependentTier::Int(_)
                    | DependentTier::Sit(_)
                    | DependentTier::Spa(_)
                    | DependentTier::Alt(_)
                    | DependentTier::Coh(_)
                    | DependentTier::Def(_)
                    | DependentTier::Eng(_)
                    | DependentTier::Err(_)
                    | DependentTier::Fac(_)
                    | DependentTier::Flo(_)
                    | DependentTier::Gls(_)
                    | DependentTier::Ort(_)
                    | DependentTier::Par(_)
                    | DependentTier::Tim(_)
                    | DependentTier::Wor(_)
                    | DependentTier::UnparsedWor(_)
                    | DependentTier::UserDefined(_)
                    | DependentTier::UnparsedMor(_)
                    | DependentTier::UnparsedGra(_)
                    | DependentTier::Unsupported(_) => continue,
                };
                refusals.push(PronunciationRefusal {
                    location: preview.location(),
                    word,
                    tier: &entry.tier,
                    evidence,
                });
            }
        });
    }
    refusals
}

/// The item an error-free alignment pairs with the word at `position`.
///
/// `I` is the index space of the aligned tier, and `item_at` is that tier's
/// own typed accessor, so the alignment and the tier it is read against
/// cannot be of different kinds.
fn aligned_evidence<'a, I: talkbank_model::alignment::PhonItemIndex>(
    alignment: Option<&talkbank_model::alignment::PhonologyAlignment<I>>,
    position: talkbank_model::alignment::indices::MainWordIndex,
    item_at: impl FnOnce(I) -> Option<&'a talkbank_model::model::PhoItem>,
) -> PronunciationEvidence<'a> {
    let item = alignment
        .and_then(|a| a.target_of(position))
        .and_then(item_at);
    match item {
        Some(item) => PronunciationEvidence::AlignedItem(item),
        None => PronunciationEvidence::MissingAlignment,
    }
}
