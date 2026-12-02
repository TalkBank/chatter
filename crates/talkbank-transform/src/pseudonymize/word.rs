//! Internal selective word rewrite. No whole-document output authority lives here.

use std::borrow::Cow;
use std::ops::Range;

use talkbank_model::model::content::word::LexicalContribution;
use talkbank_model::model::{Join, WordParts};
use talkbank_model::{Word, WordContent, WordText};

use super::{NameDecision, TranscriptNames};

/// A changed word with pronunciation material needs a separate safe policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WordRefusal {
    /// Matched text shares a word with identifying repeated sounds.
    RepeatedMaterial,
    /// Matched text is pronunciation material, not an orthographic name.
    PhoneticMaterial,
    /// The proposed lexical pieces could not bind to the producing source.
    SourceCorrespondence,
    /// Corroborated word spellings have different lexical component structure.
    ComponentCorrespondence,
    /// A part of the word holds no lexical material (validation reports
    /// E233), so its name components cannot be read.
    EmptyPart,
    /// The replacement would begin with a digit right after an unindexed
    /// overlap mark, which would read the digit as the mark's index.
    IndexDigitAfterOverlap,
    /// Removing the replaced name's own items would leave two lengthenings
    /// side by side, which are written as one.
    AdjacentLengthenings,
}

enum RewriteSafety {
    Ordinary,
    Repeated,
    Phonetic,
}

impl RewriteSafety {
    /// Whether `word` may be rewritten as orthography: phonetic material
    /// refuses it, and so does repeated material, phonetic winning.
    fn of(word: &Word) -> Self {
        let mut safety = Self::Ordinary;
        for part in word.lexical_parts() {
            if matches!(part.content(), WordContent::Phonetic(_)) {
                return Self::Phonetic;
            }
            if matches!(part.contribution(), LexicalContribution::Repeated(_)) {
                safety = Self::Repeated;
            }
        }
        safety
    }
}

/// One name component of a word: consecutive parts a linkage joins
/// (`Mary_Jane` is one component), between compound or clitic joins
/// (`ice+cream` is two). A name map decides each component as a whole.
struct NameComponent<'word> {
    /// The items the component covers, joins between its parts included.
    range: Range<usize>,
    /// Its spelling as written: the parts' spellings, a linkage's `_` kept,
    /// borrowed from the word for a single part. None when a part holds only
    /// repeated material (`&-↫w-w-w↫`), which spells nothing and so names
    /// no one.
    spelling: Option<Cow<'word, str>>,
}

/// The name components of a word's parts, in order. A component of one part
/// borrows that part's spelling; only a linkage of several parts allocates.
fn name_components<'word>(parts: &WordParts<'word>) -> Vec<NameComponent<'word>> {
    let mut components: Vec<NameComponent<'word>> = Vec::new();
    for (_, join, part) in parts.iter() {
        let spelling = part.spelling_of_word();
        match (join, components.last_mut()) {
            (Some(Join::Linkage), Some(component)) => {
                component.range.end = part.item_range().end;
                component.spelling = match (component.spelling.take(), spelling) {
                    (Some(head), Some(tail)) => {
                        let mut joined = head.into_owned();
                        joined.push(Join::Linkage.as_char());
                        joined.push_str(&tail);
                        Some(Cow::Owned(joined))
                    }
                    (None, _) | (_, None) => None,
                };
            }
            (None | Some(Join::Compound | Join::Clitic), _) | (Some(Join::Linkage), None) => {
                components.push(NameComponent {
                    range: part.item_range(),
                    spelling,
                });
            }
        }
    }
    components
}

/// Sensitive decisions used by both rewrite planning and private receipts.
/// No Debug or serialization implementation implicitly exposes runtime names.
#[derive(Clone)]
pub enum ComponentDecision {
    /// This component has no mapped name.
    Keep,
    /// Report a case-only match without changing it.
    CaseNearMiss {
        /// Protected input spelling, for an explicitly private receipt only.
        original: String,
    },
    /// Replace exactly the selected typed lexical component.
    Replace {
        /// Protected matched spelling, for an explicitly private receipt only.
        original: String,
        /// Admitted replacement text used by the proposed rewrite.
        replacement: WordText,
    },
}

struct ComponentPlan<'word> {
    range: Range<usize>,
    /// The component's spelling, kept so a projection compares against it
    /// instead of reading the source's parts again.
    spelling: Option<Cow<'word, str>>,
    decision: ComponentDecision,
}

/// Decisions bound to one immutable word; apply accepts no substitute word.
pub(super) struct WordPlan<'word> {
    original: &'word Word,
    components: Vec<ComponentPlan<'word>>,
}

impl<'word> WordPlan<'word> {
    pub(super) fn original(&self) -> &'word Word {
        self.original
    }

    pub(super) fn assess(
        original: &'word Word,
        names: &TranscriptNames,
    ) -> Result<Self, WordRefusal> {
        Self::assess_with(original, |text| {
            Ok(text.map_or(ComponentDecision::Keep, |text| decide(text, names)))
        })
    }

    /// Carry decisions into an aligned word without consulting the name map.
    /// Cleaned-text agreement alone does not establish compound boundaries:
    /// each target component must spell the source component it inherits from.
    pub(super) fn project_onto<'target>(
        &self,
        target: &'target Word,
    ) -> Result<WordPlan<'target>, WordRefusal> {
        let mut sources = self.components.iter();
        let projected = WordPlan::assess_with(target, |text| {
            let source = sources.next().ok_or(WordRefusal::ComponentCorrespondence)?;
            if text != source.spelling.as_deref() {
                return Err(WordRefusal::ComponentCorrespondence);
            }
            Ok(source.decision.clone())
        })?;
        if sources.next().is_some() {
            return Err(WordRefusal::ComponentCorrespondence);
        }
        Ok(projected)
    }

    /// Decide each name component of `original`, read from its parts.
    fn assess_with(
        original: &'word Word,
        mut decision: impl FnMut(Option<&str>) -> Result<ComponentDecision, WordRefusal>,
    ) -> Result<Self, WordRefusal> {
        let parts = original.parts().map_err(|_| WordRefusal::EmptyPart)?;
        let mut components = Vec::new();
        for component in name_components(&parts) {
            components.push(ComponentPlan {
                range: component.range,
                decision: decision(component.spelling.as_deref())?,
                spelling: component.spelling,
            });
        }
        if components
            .iter()
            .any(|part| matches!(part.decision, ComponentDecision::Replace { .. }))
        {
            match RewriteSafety::of(original) {
                RewriteSafety::Ordinary => {}
                RewriteSafety::Repeated => return Err(WordRefusal::RepeatedMaterial),
                RewriteSafety::Phonetic => return Err(WordRefusal::PhoneticMaterial),
            }
        }
        Ok(Self {
            original,
            components,
        })
    }

    pub(super) fn decisions(&self) -> impl Iterator<Item = &ComponentDecision> {
        self.components.iter().map(|part| &part.decision)
    }

    /// Bind the same component decisions used by `apply` to exact source fields.
    /// Preserved markers can sit between those fields; they are never swallowed
    /// into a whole-component replacement range.
    pub(super) fn source_edits<'input>(
        &self,
        parsed: &'input talkbank_parser::generated_views::ParsedSource<'_>,
    ) -> Result<Vec<super::LexicalEdit<'input>>, WordRefusal> {
        if !self
            .decisions()
            .any(|decision| matches!(decision, ComponentDecision::Replace { .. }))
        {
            return Ok(Vec::new());
        }
        let fields = super::lexical_source::fields(parsed, self.original)
            .map_err(|_| WordRefusal::SourceCorrespondence)?;
        let mut edits = Vec::new();
        for component in &self.components {
            let ComponentDecision::Replace { replacement, .. } = &component.decision else {
                continue;
            };
            let mut pending = Some(replacement);
            for (index, source) in &fields {
                if component.range.contains(index) {
                    let text = pending
                        .take()
                        .map_or_else(String::new, |text| text.as_ref().to_owned());
                    edits.push(super::LexicalEdit::new(*source, text));
                }
            }
            if pending.is_some() {
                return Err(WordRefusal::SourceCorrespondence);
            }
        }
        Ok(edits)
    }

    /// Derive changed content from the admitted decisions. The original remains
    /// untouched; callers still owe source association and cross-tier agreement.
    /// The leaves are admitted as written ([`talkbank_model::WordContents::as_written`]),
    /// so the result is the word the rewritten text reads back as and no
    /// split text run can be refused.
    ///
    /// # Errors
    /// [`WordRefusal::IndexDigitAfterOverlap`] when a replacement beginning
    /// with a digit would follow an unindexed overlap mark;
    /// [`WordRefusal::AdjacentLengthenings`] when the rewrite would leave two
    /// lengthenings side by side.
    pub(super) fn apply(&self) -> Result<Word, WordRefusal> {
        if !self
            .decisions()
            .any(|decision| matches!(decision, ComponentDecision::Replace { .. }))
        {
            return Ok(self.original.clone());
        }
        let mut content = Vec::with_capacity(self.original.content().len());
        let mut cursor = 0;
        for component in &self.components {
            content.extend(
                self.original.content()[cursor..component.range.start]
                    .iter()
                    .cloned(),
            );
            let leaves = &self.original.content()[component.range.clone()];
            match &component.decision {
                ComponentDecision::Keep | ComponentDecision::CaseNearMiss { .. } => {
                    content.extend(leaves.iter().cloned());
                }
                ComponentDecision::Replace { replacement, .. } => {
                    let mut pending = Some(replacement);
                    for leaf in leaves {
                        match leaf {
                            // A linkage `_` is spelling inside the replaced
                            // name (`Mary_Jane`), and a shortening is part
                            // of it (`parc(e)`), so they go with the text.
                            WordContent::Text(_)
                            | WordContent::Shortening(_)
                            | WordContent::LinkageMarker(_) => {
                                if let Some(text) = pending.take() {
                                    content.push(WordContent::Text(text.clone()));
                                }
                            }
                            WordContent::Phonetic(_)
                            | WordContent::OverlapPoint(_)
                            | WordContent::CAElement(_)
                            | WordContent::CADelimiter(_)
                            | WordContent::StressMarker(_)
                            | WordContent::Lengthening(_)
                            | WordContent::SyllablePause(_)
                            | WordContent::UnderlineBegin(_)
                            | WordContent::UnderlineEnd(_)
                            | WordContent::CompoundMarker(_)
                            | WordContent::CliticBoundary(_) => content.push(leaf.clone()),
                        }
                    }
                }
            }
            cursor = component.range.end;
        }
        let content = talkbank_model::WordContents::as_written(content)
            .map_err(|_| WordRefusal::AdjacentLengthenings)?;
        // The word keeps its category, so its constructor decides how the
        // replacement is written beside a mark.
        self.original
            .clone()
            .with_content(content)
            .map_err(|_| WordRefusal::IndexDigitAfterOverlap)
    }
}

/// The map's decision for one spelled component. The spelling is copied
/// only for a match, which a receipt must name.
fn decide(original: &str, names: &TranscriptNames) -> ComponentDecision {
    match names.decide(original) {
        NameDecision::Keep => ComponentDecision::Keep,
        NameDecision::CaseNearMiss => ComponentDecision::CaseNearMiss {
            original: original.to_owned(),
        },
        NameDecision::Replace(replacement) => ComponentDecision::Replace {
            original: original.to_owned(),
            replacement: replacement.clone(),
        },
    }
}

#[cfg(test)]
mod tests;
