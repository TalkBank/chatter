//! Check underline balance, CA pairing, and repetition stems in one walk.

#![deny(clippy::wildcard_enum_match_arm)]

use smallvec::SmallVec;

use crate::model::content::word::WordLeaf;
use crate::model::{CADelimiterType, ContentStructure, Descend, LeafContent, Utterance, Word};
use crate::model::{WordContent, WordRef};
use crate::{ErrorCode, ErrorSink, Location, ParseError};

/// The carried markup obligations for a word at this position.
enum WordMarkup {
    CheckStem(RepetitionStem),
    DelimitersAndUnderlines,
    Underlines,
}

impl WordMarkup {
    fn surface(word: &Word) -> Self {
        match word.category() {
            None => Self::CheckStem(RepetitionStem::Unmarked),
            Some(_) => Self::DelimitersAndUnderlines,
        }
    }
}

/// This word can fail only after a delimiter appears and until material
/// outside a segment satisfies the rule. A word prefix also satisfies it.
#[derive(Clone, Copy)]
enum RepetitionStem {
    Unmarked,
    InsideSegment,
    BetweenSegments,
}

impl RepetitionStem {
    const fn delimiter(self) -> Self {
        match self {
            Self::Unmarked | Self::BetweenSegments => Self::InsideSegment,
            Self::InsideSegment => Self::BetweenSegments,
        }
    }

    const fn missing_stem(self, location: Location) -> Option<MissingStem> {
        match self {
            Self::InsideSegment | Self::BetweenSegments => Some(MissingStem(location)),
            Self::Unmarked => None,
        }
    }
}

struct OpenDelimiter {
    kind: CADelimiterType,
    word_location: Location,
}

struct OpenUnderline(Location);
struct MissingStem(Location);

#[derive(Default)]
struct CollectingMarkup {
    underlines: SmallVec<[OpenUnderline; 4]>,
    /// CA delimiters of the utterance's spoken material still open.
    delimiters: SmallVec<[OpenDelimiter; 4]>,
    /// Delimiters a replacement left open. A replacement is the intended
    /// form of a word, not speech in utterance order, so its delimiters pair
    /// only within it: `<soft [: °quiet]> [/] voice° .` leaves both `°`
    /// unpaired (a ruling of 2026-11-25, for review; CLAN CHECK error 117).
    open_in_replacements: SmallVec<[OpenDelimiter; 2]>,
    missing_stems: SmallVec<[MissingStem; 2]>,
}

impl CollectingMarkup {
    fn close_underline(&mut self, location: Location, errors: &impl ErrorSink) {
        if self.underlines.pop().is_none() {
            errors.report(
                ParseError::at_location(
                    ErrorCode::UnmatchedUnderlineEnd,
                    location,
                    "Unmatched underline end (␂␂) without corresponding begin (␂␁)",
                )
                .with_suggestion(
                    "Ensure each underline end (␂␂) has a matching underline begin (␂␁) before it",
                ),
            );
        }
    }

    /// Run `visit` against a delimiter stack of its own, then set aside what
    /// it left open: a replacement's delimiters pair only within it. The swap
    /// and the restore are one step here, so neither can be forgotten.
    fn within_replacement(&mut self, visit: impl FnOnce(&mut Self)) {
        let spoken = std::mem::take(&mut self.delimiters);
        visit(self);
        let left_open = std::mem::replace(&mut self.delimiters, spoken);
        self.open_in_replacements.extend(left_open);
    }

    fn delimiter(&mut self, kind: CADelimiterType, word_location: Location) {
        if let Some(index) = self
            .delimiters
            .iter()
            .position(|opening| opening.kind == kind)
        {
            self.delimiters.remove(index);
        } else {
            self.delimiters.push(OpenDelimiter {
                kind,
                word_location,
            });
        }
    }

    fn word(
        &mut self,
        word: &Word,
        mut markup: WordMarkup,
        tier: Location,
        errors: &impl ErrorSink,
    ) {
        // A single complete lexical leaf carries no markup tokens.
        if matches!(
            word.content(),
            [] | [WordContent::Text(_) | WordContent::Phonetic(_)]
        ) {
            return;
        }
        for part in word.lexical_parts() {
            // A shortening's omitted sound is not pronounced stem material.
            if matches!(
                markup,
                WordMarkup::CheckStem(RepetitionStem::Unmarked | RepetitionStem::BetweenSegments)
            ) && part.contribution().is_pronounced()
            {
                markup = WordMarkup::DelimitersAndUnderlines;
            }
            let WordLeaf::Item(item) = part.leaf() else {
                continue;
            };
            match item {
                WordContent::UnderlineBegin(opening) => self
                    .underlines
                    .push(OpenUnderline(opening.location().or(word.location).or(tier))),
                WordContent::UnderlineEnd(closing) => {
                    self.close_underline(closing.location().or(word.location).or(tier), errors);
                }
                WordContent::CADelimiter(delimiter) => {
                    if !matches!(markup, WordMarkup::Underlines) {
                        let kind = delimiter.delimiter_type;
                        self.delimiter(kind, word.location);
                        if let WordMarkup::CheckStem(stem) = &mut markup
                            && kind == CADelimiterType::SegmentRepetition
                        {
                            *stem = stem.delimiter();
                        }
                    }
                }
                WordContent::Text(_)
                | WordContent::Phonetic(_)
                | WordContent::OverlapPoint(_)
                | WordContent::Shortening(_)
                | WordContent::CAElement(_)
                | WordContent::StressMarker(_)
                | WordContent::Lengthening(_)
                | WordContent::SyllablePause(_)
                | WordContent::CompoundMarker(_)
                | WordContent::CliticBoundary(_)
                | WordContent::LinkageMarker(_) => {}
            }
        }
        if let WordMarkup::CheckStem(stem) = markup
            && let Some(finding) = stem.missing_stem(word.location)
        {
            self.missing_stems.push(finding);
        }
    }

    fn visit(&mut self, node: ContentStructure<'_>, tier: Location, errors: &impl ErrorSink) {
        match node {
            ContentStructure::Word(word) => match word {
                WordRef::Bare(word) => self.word(word, WordMarkup::surface(word), tier, errors),
                WordRef::Annotated(word) => {
                    self.word(&word.inner, WordMarkup::surface(&word.inner), tier, errors);
                }
                WordRef::Replaced(replaced) => {
                    self.word(
                        &replaced.word,
                        WordMarkup::surface(&replaced.word),
                        tier,
                        errors,
                    );
                    self.within_replacement(|markup| {
                        for target in &replaced.replacement.words {
                            markup.word(target, WordMarkup::DelimitersAndUnderlines, tier, errors);
                        }
                    });
                }
            },
            ContentStructure::Leaf(leaf) => match leaf.content {
                LeafContent::UnderlineBegin(marker) => {
                    self.underlines.push(OpenUnderline(marker.or(tier)));
                }
                LeafContent::UnderlineEnd(marker) => self.close_underline(marker.or(tier), errors),
                LeafContent::Interposed(word) => {
                    self.word(word, WordMarkup::Underlines, tier, errors);
                }
                LeafContent::Pause
                | LeafContent::Spoken
                | LeafContent::Freecode(_)
                | LeafContent::InternalBullet(_)
                | LeafContent::Notation
                | LeafContent::Unreadable(_)
                | LeafContent::OverlapPoint(_) => {}
            },
            ContentStructure::Group(_) | ContentStructure::Retrace(_) => {}
        }
    }

    /// Consume pending observations in the established diagnostic order.
    /// An unmatched underline close has already reported at its occurrence.
    fn report(self, errors: &impl ErrorSink) {
        for OpenUnderline(location) in self.underlines {
            errors.report(
                ParseError::at_location(
                    ErrorCode::UnmatchedUnderlineBegin,
                    location,
                    "Unmatched underline begin: unclosed begin marker (␂␁)",
                )
                .with_suggestion(
                    "Ensure each underline begin (␂␁) has a matching underline end (␂␂)",
                ),
            );
        }
        for OpenDelimiter {
            kind,
            word_location,
        } in self.delimiters.into_iter().chain(self.open_in_replacements)
        {
            let symbol = kind.to_symbol();
            errors.report(
                ParseError::at_location(
                    ErrorCode::UnbalancedCADelimiter,
                    word_location,
                    format!("Unbalanced CA delimiter {symbol} ({kind:?}): missing closing delimiter"),
                )
                .with_suggestion(format!(
                    "CA delimiters mark prosodic features and must be paired. Add another {symbol} ({kind:?}) delimiter to close the pair"
                )),
            );
        }
        for MissingStem(location) in self.missing_stems {
            errors.report(
                ParseError::at_location(
                    ErrorCode::WordOnlyRepetitionSegments,
                    location,
                    "word consists only of a repetition segment (all material inside ↫...↫); the notation marks a repeated segment OF a word and needs a stem outside the delimiters",
                )
                .with_suggestion(
                    "attach the repeated segment to its host word (e.g. `↫p↫parents`), or transcribe the fragment as a filler/nonword form if no host word was spoken",
                ),
            );
        }
    }
}

pub(crate) fn check_markup(utterance: &Utterance, errors: &impl ErrorSink) {
    let mut collecting = CollectingMarkup::default();
    let tier = utterance.main.location;
    for item in &utterance.main.content.content {
        item.structure().walk(&mut |structure| {
            collecting.visit(structure, tier, errors);
            Descend::Into
        });
    }
    collecting.report(errors);
}
