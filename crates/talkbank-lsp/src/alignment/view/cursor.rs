//! Source selection retains its completed native producer and coordinate owner.

use crate::backend::diagnostics::SyntaxAnalysis;
use crate::backend::utils::LineIndex;
use crate::editor_target::span_contains;
use talkbank_model::model::Utterance;
use talkbank_model::model::dependent_tier::DependentTier;
use tower_lsp::lsp_types::Position;
use tree_sitter::Node;

pub(crate) struct SourceCursor<'source> {
    syntax: &'source SyntaxAnalysis<'source>,
    offset: usize,
}

pub(crate) struct UtteranceCursor<'source> {
    pub(super) selections: super::MainSelections<'source>,
    source: SourceCursor<'source>,
    selected: LocatedUtterance<'source>,
}

impl<'source> SourceCursor<'source> {
    pub(crate) fn select(syntax: &'source SyntaxAnalysis<'_>, position: Position) -> Self {
        Self {
            syntax,
            offset: syntax.line_index().position_to_offset(position),
        }
    }
    pub(crate) fn into_utterance(self) -> Option<UtteranceCursor<'source>> {
        let candidates = self.syntax.cursor_candidates(self.offset);
        let selected = LocatedUtterance::at(candidates, self.offset)?;
        Some(UtteranceCursor {
            selections: super::MainSelections::new(),
            source: self,
            selected,
        })
    }
    pub(crate) fn node(&self) -> Option<Node<'source>> {
        self.syntax
            .root_node()
            .descendant_for_byte_range(self.offset, self.offset)
    }
    pub(crate) fn source(&self) -> &'source str {
        self.syntax.source()
    }
    pub(crate) fn root_node(&self) -> Node<'source> {
        self.syntax.root_node()
    }
    pub(crate) fn line_index(&self) -> LineIndex<'source> {
        self.syntax.line_index()
    }
}

impl<'source> UtteranceCursor<'source> {
    pub(crate) fn select(syntax: &'source SyntaxAnalysis<'_>, position: Position) -> Option<Self> {
        SourceCursor::select(syntax, position).into_utterance()
    }
    pub(crate) fn utterance(&self) -> &'source Utterance {
        self.selected.utterance
    }
    pub(crate) const fn alignment_target(&self) -> AlignmentTarget {
        self.selected.tier.alignment_target()
    }
    pub(crate) fn source(&self) -> &'source str {
        self.source.source()
    }
    pub(crate) fn root_node(&self) -> Node<'source> {
        self.source.root_node()
    }
    pub(crate) const fn offset(&self) -> usize {
        self.source.offset
    }
    pub(crate) fn line_index(&self) -> LineIndex<'source> {
        self.source.line_index()
    }
}

/// The file's first containing utterance and the original editor hit in it.
struct LocatedUtterance<'source> {
    utterance: &'source Utterance,
    tier: HitTier<'source>,
}

#[derive(Clone, Copy)]
enum HitTier<'source> {
    Main,
    Dependent(&'source DependentTier),
}

impl<'source> LocatedUtterance<'source> {
    fn at(candidates: impl Iterator<Item = &'source Utterance>, offset: usize) -> Option<Self> {
        // Prefer a half-open hit anywhere to the first tier ending here. Within
        // its utterance, earlier inclusive spans retain editor affinity.
        let mut left = None;
        for utterance in candidates {
            let mut first = None;
            let spans = std::iter::once((HitTier::Main, utterance.main.location)).chain(
                utterance
                    .dependent_tiers
                    .iter()
                    .map(|entry| (HitTier::Dependent(&entry.tier), entry.tier.location())),
            );
            for (tier, location) in spans {
                let Some(span) = location.span() else {
                    continue;
                };
                if !span_contains(span, offset) {
                    continue;
                }
                let tier = *first.get_or_insert(tier);
                if offset < span.end() {
                    return Some(Self { utterance, tier });
                }
                if span.start() < span.end() && left.is_none() {
                    left = Some(Self { utterance, tier });
                }
            }
        }
        left
    }
}

/// Supported editor alignment targets. Both hover and highlights dispatch on
/// this same projection of the original hit.
pub(crate) enum AlignmentTarget {
    Main,
    Morphology,
    Grammar,
    Phonology,
    ModelPhonology,
    Sign,
    ModelSyllables,
    PhoneSyllables,
    PhoneAlignment,
    Unsupported,
}

impl HitTier<'_> {
    const fn alignment_target(self) -> AlignmentTarget {
        let Self::Dependent(tier) = self else {
            return AlignmentTarget::Main;
        };
        match tier {
            DependentTier::Mor(_) => AlignmentTarget::Morphology,
            DependentTier::Gra(_) => AlignmentTarget::Grammar,
            DependentTier::Pho(_) => AlignmentTarget::Phonology,
            DependentTier::Mod(_) => AlignmentTarget::ModelPhonology,
            DependentTier::Sin(_) => AlignmentTarget::Sign,
            DependentTier::Modsyl(_) => AlignmentTarget::ModelSyllables,
            DependentTier::Phosyl(_) => AlignmentTarget::PhoneSyllables,
            DependentTier::Phoaln(_) => AlignmentTarget::PhoneAlignment,
            DependentTier::UnparsedMor(_)
            | DependentTier::UnparsedGra(_)
            | DependentTier::UnparsedPho(_)
            | DependentTier::UnparsedMod(_)
            | DependentTier::UnparsedSin(_)
            | DependentTier::UnparsedWor(_)
            | DependentTier::UnparsedPhoaln(_)
            | DependentTier::UnparsedModsyl(_)
            | DependentTier::UnparsedPhosyl(_)
            | DependentTier::UnparsedPhoint(_)
            | DependentTier::UnreadableText(_)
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
            | DependentTier::Phoint(_)
            | DependentTier::Gls(_)
            | DependentTier::Ort(_)
            | DependentTier::Par(_)
            | DependentTier::Tim(_)
            | DependentTier::Wor(_)
            | DependentTier::UserDefined(_)
            | DependentTier::Unsupported(_) => AlignmentTarget::Unsupported,
        }
    }
}
