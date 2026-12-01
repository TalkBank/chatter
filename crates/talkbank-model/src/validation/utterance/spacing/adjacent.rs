//! Main-tier punctuation and spacing over one in-order sequence of leaves.

#![deny(clippy::wildcard_enum_match_arm)]

use crate::alignment::helpers::{ContentItem, walk_content};
use crate::model::content::word::category::WrittenCategoryPrefix;
use crate::model::{ReplacedWord, Separator, Utterance, Word};
use crate::{ErrorCode, ErrorSink, Location, ParseError, Span};

#[derive(Default)]
enum Previous {
    #[default]
    Gap,
    Word(Span),
    Comma(Span),
    FreeStanding(Span),
}

#[derive(Default)]
enum CommaLicense {
    #[default]
    AwaitingContent,
    Licensed,
}

enum SurfaceWord<'a> {
    Plain(&'a Word),
    Replaced(&'a ReplacedWord),
}

impl<'a> SurfaceWord<'a> {
    const fn original(&self) -> &'a Word {
        match self {
            Self::Plain(word) => word,
            Self::Replaced(replaced) => &replaced.word,
        }
    }

    fn glued_prefix(&self) -> bool {
        matches!(
            self,
            Self::Plain(word)
                if word.category().is_some_and(|category|
                    matches!(category.written_prefix(), WrittenCategoryPrefix::Ampersand(_)))
        )
    }
}

#[derive(Default)]
struct Findings {
    consecutive_commas: Vec<ParseError>,
    semicolons: Vec<ParseError>,
    unlicensed_commas: Vec<ParseError>,
    comma_glue: Vec<ParseError>,
    pause_glue: Vec<ParseError>,
    prefix_glue: Vec<ParseError>,
    separator_glue: Vec<ParseError>,
    code_glue: Vec<ParseError>,
}

#[derive(Default)]
struct Observing {
    previous: Previous,
    license: CommaLicense,
    findings: Findings,
}

impl Observing {
    fn visit(&mut self, item: ContentItem<'_>) {
        self.previous = match item {
            ContentItem::Word(word) => self.word(SurfaceWord::Plain(word)),
            ContentItem::ReplacedWord(replaced) => self.word(SurfaceWord::Replaced(replaced)),
            ContentItem::Pause(pause) => self.pause(pause.location),
            ContentItem::Separator(separator) => self.separator(separator),
            // `&=laughs` and `&*MOT:yes` begin with `&`, which cannot continue
            // a word: written against the word before them they are two items
            // glued together, as for the prefixed words of E764.
            ContentItem::Event(event) => self.prefixed(event.location),
            ContentItem::OtherSpokenEvent(event) => self.prefixed(event.location),
            // `&{l=`, `&}l=`, `&{n=`, `&}n=` and `&=n=` begin with `&` too.
            ContentItem::LongFeatureBegin(marker) => self.prefixed(marker.location),
            ContentItem::LongFeatureEnd(marker) => self.prefixed(marker.location),
            ContentItem::NonvocalBegin(marker) => self.prefixed(marker.location),
            ContentItem::NonvocalEnd(marker) => self.prefixed(marker.location),
            ContentItem::NonvocalSimple(marker) => self.prefixed(marker.location),
            ContentItem::Freecode(freecode) => self.freecode(freecode.location),
            // Other leaves break adjacency, while existing comma permission
            // persists for the rest of this utterance.
            ContentItem::Action(_)
            | ContentItem::OverlapPoint(_)
            | ContentItem::OrphanAnnotation(_)
            | ContentItem::Unreadable(_)
            | ContentItem::InternalBullet(_)
            | ContentItem::UnderlineBegin(_)
            | ContentItem::UnderlineEnd(_) => Previous::Gap,
        };
    }

    fn word(&mut self, word: SurfaceWord<'_>) -> Previous {
        let original = word.original();
        if matches!(self.license, CommaLicense::AwaitingContent)
            && original.untranscribed().is_none()
            && original.category().is_none()
        {
            self.license = CommaLicense::Licensed;
        }
        let Some(span) = original.location.span() else {
            return Previous::Gap;
        };
        match self.previous {
            Previous::Comma(comma) if comma.end() == span.start() => {
                self.findings.comma_glue.push(
                    ParseError::at_span(
                        ErrorCode::CommaGluedToNextWord,
                        comma,
                        "Comma must be followed by a space or end-of-line",
                    )
                    .with_suggestion("Add a space after the comma"),
                );
            }
            Previous::Word(prior) if prior.end() == span.start() && word.glued_prefix() => {
                self.findings.prefix_glue.push(
                    ParseError::at_span(
                        ErrorCode::PrefixedFormGluedToPrecedingWord,
                        span,
                        "Prefixed form must be separated from the preceding word by a space",
                    )
                    .with_suggestion("Add a space between the word and the prefixed form"),
                );
            }
            Previous::FreeStanding(prior) if prior.end() == span.start() => {
                self.record_separator_glue(span.start());
            }
            Previous::Gap | Previous::Word(_) | Previous::Comma(_) | Previous::FreeStanding(_) => {}
        }
        Previous::Word(span)
    }

    /// An `&`-prefixed item that is not a word (an event, another
    /// speaker's event): E764 when it starts where the preceding word ends.
    fn prefixed(&mut self, location: Location) -> Previous {
        if let (Previous::Word(prior), Some(span)) = (&self.previous, location.span())
            && prior.end() == span.start()
        {
            self.findings.prefix_glue.push(
                ParseError::at_span(
                    ErrorCode::PrefixedFormGluedToPrecedingWord,
                    span,
                    "Prefixed form must be separated from the preceding word by a space",
                )
                .with_suggestion("Add a space between the word and the prefixed form"),
            );
        }
        Previous::Gap
    }

    /// A freecode (`[^ note]`) is a free-standing bracketed code: E757 when
    /// it starts where the preceding word ends. The word after it is checked
    /// by the sibling walk (`check_code_sequence`), as for other codes.
    fn freecode(&mut self, location: Location) -> Previous {
        if let (Previous::Word(prior), Some(span)) = (&self.previous, location.span())
            && prior.end() == span.start()
        {
            self.findings.code_glue.push(
                ParseError::at_span(
                    ErrorCode::CodeGluedToFollowingContent,
                    Span::new(span.start(), span.start()),
                    "Bracketed code must be separated from the preceding word by a space",
                )
                .with_suggestion("Add a space before the opening bracket"),
            );
        }
        Previous::Gap
    }

    fn pause(&mut self, location: Location) -> Previous {
        // Pauses license a later comma even when they have no source span.
        self.license = CommaLicense::Licensed;
        let Some(span) = location.span() else {
            return Previous::Gap;
        };
        // A comma takes a space after it before a pause as before a word
        // (`hello ,(.) world`; CLAN CHECK 92).
        if let Previous::Comma(comma) = self.previous
            && comma.end() == span.start()
        {
            self.findings.comma_glue.push(
                ParseError::at_span(
                    ErrorCode::CommaGluedToNextWord,
                    comma,
                    "Comma must be followed by a space or end-of-line",
                )
                .with_suggestion("Add a space after the comma"),
            );
        }
        if let Previous::Word(word) = self.previous
            && word.end() == span.start()
        {
            self.findings.pause_glue.push(
                ParseError::at_location(
                    ErrorCode::PauseGluedToWord,
                    location,
                    "Pause must be separated from the preceding word by a space",
                )
                .with_suggestion("Add a space between the word and the pause"),
            );
        }
        self.free_standing(span)
    }

    fn comma(&mut self, location: Location) -> Previous {
        if matches!(self.license, CommaLicense::AwaitingContent) {
            self.findings.unlicensed_commas.push(
                ParseError::at_location(
                    ErrorCode::CommaAfterNonSpokenContent,
                    location,
                    "Comma without any prior spoken word in the utterance",
                )
                .with_suggestion("Remove the comma or add a spoken word earlier in the utterance"),
            );
        }
        let Some(span) = location.span() else {
            return Previous::Gap;
        };
        if let Previous::Comma(_) = self.previous {
            self.findings.consecutive_commas.push(
                ParseError::at_span(
                    ErrorCode::ConsecutiveCommas,
                    span,
                    "Consecutive commas in utterance",
                )
                .with_suggestion(
                    "Use a single comma, or replace ,, with the tag marker \u{201E} (U+201E)",
                ),
            );
        }
        Previous::Comma(span)
    }

    fn separator(&mut self, separator: &Separator) -> Previous {
        match *separator {
            Separator::Comma { location } => self.comma(location),
            Separator::Semicolon { location } => {
                self.findings.semicolons.push(
                    ParseError::at_location(
                        ErrorCode::SemicolonOnMainTier,
                        location,
                        "Semicolons are not allowed on main tiers",
                    )
                    .with_suggestion("Split separate utterances; use ↘ for a CA light final drop"),
                );
                self.punctuation(location)
            }
            Separator::Colon { location } => self.punctuation(location),
            Separator::Tag { .. }
            | Separator::Vocative { .. }
            | Separator::CaContinuation { .. }
            | Separator::UnmarkedEnding { .. }
            | Separator::Uptake { .. }
            | Separator::CaNoBreak { .. }
            | Separator::CaTechnicalBreak { .. }
            | Separator::RisingToHigh { .. }
            | Separator::RisingToMid { .. }
            | Separator::Level { .. }
            | Separator::FallingToMid { .. }
            | Separator::FallingToLow { .. } => Previous::Gap,
        }
    }

    fn punctuation(&mut self, location: Location) -> Previous {
        match location.span() {
            Some(span) => self.free_standing(span),
            None => Previous::Gap,
        }
    }

    fn free_standing(&mut self, span: Span) -> Previous {
        if let Previous::FreeStanding(prior) = self.previous
            && prior.end() == span.start()
        {
            self.record_separator_glue(span.start());
        }
        Previous::FreeStanding(span)
    }

    fn record_separator_glue(&mut self, offset: usize) {
        self.findings.separator_glue.push(
            ParseError::at_span(
                ErrorCode::SeparatorGluedToFollowingContent,
                Span::new(offset, offset),
                "Separator must be separated from the following content by a space",
            )
            .with_suggestion("Add a space after the separator"),
        );
    }
}

pub(super) struct ObservedSpacing<'a> {
    utterance: &'a Utterance,
    findings: Findings,
}

impl ObservedSpacing<'_> {
    pub(super) fn report(self, errors: &impl ErrorSink) {
        let findings = self.findings;
        for finding in [
            findings.consecutive_commas,
            findings.semicolons,
            findings.unlicensed_commas,
            findings.comma_glue,
            findings.pause_glue,
        ]
        .into_iter()
        .flatten()
        {
            errors.report(finding);
        }
        // Bracket-code spacing is defined over siblings, not flattened leaves.
        super::check_code_sequence(&self.utterance.main.content.content, errors);
        for finding in findings
            .prefix_glue
            .into_iter()
            .chain(findings.separator_glue)
            .chain(findings.code_glue)
        {
            errors.report(finding);
        }
        super::check_plus_terminator_glued_to_word(self.utterance, errors);
    }
}

pub(super) fn observe(utterance: &Utterance) -> ObservedSpacing<'_> {
    let mut observing = Observing::default();
    walk_content(&utterance.main.content.content, None, &mut |item| {
        observing.visit(item);
    });
    ObservedSpacing {
        utterance,
        findings: observing.findings,
    }
}
