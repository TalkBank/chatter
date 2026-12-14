//! The mark and ending matrix: every annotation kind and the replacement
//! after every kind of main-tier item, and every short ordering of the tier's
//! ending, judged against the ruled host set rather than against either
//! parser.
//!
//! The lenient main-tier grammar moved two decisions out of the grammar and
//! into a hand-written pass: which item may host an annotation or a
//! replacement, and the order of terminator, postcodes and the final bullet.
//! The item-level differential compares the two parsers on mutated reference
//! tiers, but it rarely produces a mark after a non-host on its own, and it
//! cannot see a form both parsers wrongly accept. This matrix builds each
//! form directly and holds both parsers to an oracle neither of them
//! computes:
//!
//! - An annotation
//!   may follow a word, an event, an action, a quotation or a group (and the
//!   annotations or replacement already on one of those); a replacement may
//!   follow only a word. A mark anywhere else must be flagged by both.
//! - The ending: at most one terminator, nothing spoken after it, every
//!   postcode after the terminator, and nothing after the final bullet.
//!
//! Where the oracle does not decide (a mark on a ruled host, an ending it
//! does not forbid), the two parsers must agree.

use std::fmt::Write as _;

use strum::VariantArray;
use talkbank_parser_tests::from_source::{Media, SingleSpeaker};

use crate::two_parsers::{TwoParsers, Verdict};

/// The slot a mark is written into in a [`Preceding`] template.
const SLOT: &str = "{M}";

/// What a mark follows: one kind of main-tier item in its usual position.
#[derive(Clone, Copy, Debug, PartialEq, Eq, VariantArray)]
enum Preceding {
    TierStart,
    Word,
    WordBeforeTerminator,
    Event,
    Action,
    Quotation,
    Group,
    AnnotatedWord,
    ReplacedWord,
    Linker,
    Separator,
    SeparatorInGroup,
    Pause,
    Freecode,
    InterposedWord,
    LongFeatureBegin,
    LongFeatureEnd,
    NonvocalBegin,
    NonvocalEnd,
    OverlapBegin,
    OverlapEnd,
    PhonologicalGroup,
    SignGroup,
    InternalBullet,
    Terminator,
    Postcode,
    FinalBullet,
}

impl Preceding {
    /// The main tier, with [`SLOT`] where the mark goes.
    fn template(self) -> &'static str {
        match self {
            Self::TierStart => "{M} hello there .",
            Self::Word => "hello {M} there .",
            Self::WordBeforeTerminator => "hello there {M} .",
            Self::Event => "&=laughs {M} hello .",
            Self::Action => "0 {M} .",
            Self::Quotation => "\u{201c}hello\u{201d} {M} there .",
            Self::Group => "<hello there> {M} again .",
            Self::AnnotatedWord => "hello [?] {M} there .",
            Self::ReplacedWord => "hello [: hi] {M} there .",
            Self::Linker => "++ {M} hello .",
            Self::Separator => "hello , {M} there .",
            Self::SeparatorInGroup => "<hello , {M} there> [?] again .",
            Self::Pause => "hello (.) {M} there .",
            Self::Freecode => "hello [^ note] {M} there .",
            Self::InterposedWord => "hello &*MOT:yes {M} there .",
            Self::LongFeatureBegin => "&{l=X {M} hello &}l=X .",
            Self::LongFeatureEnd => "&{l=X hello &}l=X {M} there .",
            Self::NonvocalBegin => "&{n=X {M} hello &}n=X .",
            Self::NonvocalEnd => "&{n=X hello &}n=X {M} there .",
            Self::OverlapBegin => "hello \u{2308} {M} there \u{2309} .",
            Self::OverlapEnd => "hello \u{2308} there \u{2309} {M} again .",
            Self::PhonologicalGroup => "\u{2039}hello there\u{203a} {M} .",
            Self::SignGroup => "\u{3014}hello there\u{3015} {M} .",
            Self::InternalBullet => "hello \u{15}100_200\u{15} {M} there .",
            Self::Terminator => "hello . {M}",
            Self::Postcode => "hello . [+ bch] {M}",
            Self::FinalBullet => "hello . \u{15}100_200\u{15} {M}",
        }
    }

    /// Whether the template carries a media bullet, so the file declares
    /// `@Media` (stated, not sniffed from the text).
    const fn media(self) -> Media {
        match self {
            Self::InternalBullet | Self::FinalBullet => Media::Declared,
            Self::TierStart
            | Self::Word
            | Self::WordBeforeTerminator
            | Self::Event
            | Self::Action
            | Self::Quotation
            | Self::Group
            | Self::AnnotatedWord
            | Self::ReplacedWord
            | Self::Linker
            | Self::Separator
            | Self::SeparatorInGroup
            | Self::Pause
            | Self::Freecode
            | Self::InterposedWord
            | Self::LongFeatureBegin
            | Self::LongFeatureEnd
            | Self::NonvocalBegin
            | Self::NonvocalEnd
            | Self::OverlapBegin
            | Self::OverlapEnd
            | Self::PhonologicalGroup
            | Self::SignGroup
            | Self::Terminator
            | Self::Postcode => Media::Undeclared,
        }
    }

    /// Whether the ruled host set lets `mark` follow this item.
    fn hosts(self, mark: Mark) -> bool {
        match (self, mark.kind()) {
            (
                Self::Word | Self::WordBeforeTerminator,
                MarkKind::Annotation | MarkKind::Replacement,
            ) => true,
            (
                Self::Event
                | Self::Action
                | Self::Quotation
                | Self::Group
                | Self::AnnotatedWord
                | Self::ReplacedWord,
                MarkKind::Annotation,
            ) => true,
            (
                Self::Event
                | Self::Action
                | Self::Quotation
                | Self::Group
                | Self::AnnotatedWord
                | Self::ReplacedWord,
                MarkKind::Replacement,
            )
            | (
                Self::TierStart
                | Self::Linker
                | Self::Separator
                | Self::SeparatorInGroup
                | Self::Pause
                | Self::Freecode
                | Self::InterposedWord
                | Self::LongFeatureBegin
                | Self::LongFeatureEnd
                | Self::NonvocalBegin
                | Self::NonvocalEnd
                | Self::OverlapBegin
                | Self::OverlapEnd
                | Self::PhonologicalGroup
                | Self::SignGroup
                | Self::InternalBullet
                | Self::Terminator
                | Self::Postcode
                | Self::FinalBullet,
                MarkKind::Annotation | MarkKind::Replacement,
            ) => false,
        }
    }

    /// The same tier with no mark, which both parsers must accept for a
    /// flagged mark to be attributable to the mark; `None` where the item
    /// itself requires a mark (a group must carry an annotation).
    fn control(self) -> Option<String> {
        match self {
            Self::Group => None,
            Self::TierStart
            | Self::Word
            | Self::WordBeforeTerminator
            | Self::Event
            | Self::Action
            | Self::Quotation
            | Self::AnnotatedWord
            | Self::ReplacedWord
            | Self::Linker
            | Self::Separator
            | Self::SeparatorInGroup
            | Self::Pause
            | Self::Freecode
            | Self::InterposedWord
            | Self::LongFeatureBegin
            | Self::LongFeatureEnd
            | Self::NonvocalBegin
            | Self::NonvocalEnd
            | Self::OverlapBegin
            | Self::OverlapEnd
            | Self::PhonologicalGroup
            | Self::SignGroup
            | Self::InternalBullet
            | Self::Terminator
            | Self::Postcode
            | Self::FinalBullet => Some(self.template().replace(" {M}", "").replace("{M} ", "")),
        }
    }
}

/// Whether a mark is a scoped annotation or a replacement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MarkKind {
    Annotation,
    Replacement,
}

/// One mark, as written after its host.
#[derive(Clone, Copy, Debug, PartialEq, Eq, VariantArray)]
enum Mark {
    Unclear,
    Stress,
    Error,
    Explanation,
    Retrace,
    Repetition,
    Replacement,
}

impl Mark {
    fn text(self) -> &'static str {
        match self {
            Self::Unclear => "[?]",
            Self::Stress => "[!]",
            Self::Error => "[*]",
            Self::Explanation => "[= note]",
            Self::Retrace => "[//]",
            Self::Repetition => "[/]",
            Self::Replacement => "[: hi]",
        }
    }

    fn kind(self) -> MarkKind {
        match self {
            Self::Unclear
            | Self::Stress
            | Self::Error
            | Self::Explanation
            | Self::Retrace
            | Self::Repetition => MarkKind::Annotation,
            Self::Replacement => MarkKind::Replacement,
        }
    }
}

/// One item of a tier's ending, after the word `hello`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, VariantArray)]
enum EndingItem {
    Terminator,
    Postcode,
    Bullet,
    Word,
}

impl EndingItem {
    fn text(self) -> &'static str {
        match self {
            Self::Terminator => ".",
            Self::Postcode => "[+ bch]",
            Self::Bullet => "\u{15}100_200\u{15}",
            Self::Word => "there",
        }
    }
}

/// Where an ending stands after the items read so far.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    /// No terminator yet.
    Open,
    /// The terminator was written; postcodes and the final bullet may follow.
    Terminated,
    /// The final bullet was written; nothing may follow.
    Closed,
}

/// The phase after `item`, or `None` where the ending rules forbid it: a
/// second terminator, a word after the terminator, a postcode before it, or
/// anything after the final bullet (a bullet that follows the terminator).
const fn step(phase: Phase, item: EndingItem) -> Option<Phase> {
    match (phase, item) {
        (Phase::Open, EndingItem::Terminator) => Some(Phase::Terminated),
        (Phase::Open, EndingItem::Word | EndingItem::Bullet) => Some(Phase::Open),
        (Phase::Terminated, EndingItem::Postcode) => Some(Phase::Terminated),
        (Phase::Terminated, EndingItem::Bullet) => Some(Phase::Closed),
        (Phase::Open, EndingItem::Postcode)
        | (Phase::Terminated, EndingItem::Terminator | EndingItem::Word)
        | (
            Phase::Closed,
            EndingItem::Terminator | EndingItem::Postcode | EndingItem::Bullet | EndingItem::Word,
        ) => None,
    }
}

/// Whether the ending rules forbid `items` after `hello`.
fn ending_forbidden(items: &[EndingItem]) -> bool {
    items
        .iter()
        .try_fold(Phase::Open, |phase, &item| step(phase, item))
        .is_none()
}

/// Whether a transcript is in CA mode, where a missing terminator is allowed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Plain,
    ConversationAnalysis,
}

impl Mode {
    const fn options(self) -> Option<&'static str> {
        match self {
            Self::Plain => None,
            Self::ConversationAnalysis => Some("CA"),
        }
    }
}

/// What the oracle requires of one case.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Required {
    /// The oracle forbids the form: both parsers must flag it.
    Flagged,
    /// The oracle does not decide: the parsers must agree.
    Agreement,
}

impl Required {
    const fn holds(self, verdict: Verdict) -> bool {
        match (self, verdict) {
            (Self::Flagged, Verdict::BothFlag)
            | (Self::Agreement, Verdict::BothAccept | Verdict::BothFlag) => true,
            (Self::Flagged, Verdict::BothAccept)
            | (
                Self::Flagged | Self::Agreement,
                Verdict::MainAcceptsRe2cFlags | Verdict::Re2cAcceptsMainFlags,
            ) => false,
        }
    }
}

/// A one-utterance file holding `tier`.
fn tier_file(tier: &str, mode: Mode, media: Media) -> String {
    let lines = format!("*CHI:\t{tier}");
    SingleSpeaker {
        languages: "eng",
        options: mode.options(),
        media,
        lines: &lines,
    }
    .source()
}

/// Guards: no mark after an item outside the ruled host set, and no ending
/// order the ending rules forbid, is accepted by either parser; where the
///   oracle does not decide, the two parsers agree. Also that every non-host
///   item's unmarked control is accepted by both, so a flagged mark is
///   flagged for the mark.
/// Kind: policy
/// Not a type: the input is CHAT source text from outside the program; which
///   positions may host a mark is a CHAT rule, encoded here
///   independently of both parsers so that neither can certify itself. The
///   parsers stay independent by design.
/// State: none; every file is built in memory from the enums above with
///   `SingleSpeaker`, `@Media` stated from the items, never sniffed.
/// Concurrency: none; both parsers run on this thread, one file at a time.
#[test]
fn marks_and_endings_follow_the_ruled_host_set_and_ending_order() {
    let parsers = TwoParsers::new();
    let mut failures = String::new();
    let mut cases = 0_usize;

    for &preceding in Preceding::VARIANTS {
        // A flagged mark shows something only if the same tier without it is
        // accepted; a failing control is itself a failure.
        let attributable = match preceding.control() {
            None => true,
            Some(control) => {
                let verdict = parsers.verdict(&tier_file(&control, Mode::Plain, preceding.media()));
                if verdict != Verdict::BothAccept {
                    let _ = writeln!(failures, "control {preceding:?} `{control}`: {verdict:?}");
                }
                verdict == Verdict::BothAccept
            }
        };
        for &mark in Mark::VARIANTS {
            let tier = preceding.template().replace(SLOT, mark.text());
            let required = if preceding.hosts(mark) {
                Required::Agreement
            } else {
                Required::Flagged
            };
            let verdict = parsers.verdict(&tier_file(&tier, Mode::Plain, preceding.media()));
            cases += 1;
            if !required.holds(verdict) && attributable {
                let _ = writeln!(
                    failures,
                    "{required:?} {preceding:?} {mark:?} `{tier}`: {verdict:?}"
                );
            }
        }
    }

    for mode in [Mode::Plain, Mode::ConversationAnalysis] {
        for &first in EndingItem::VARIANTS {
            let mut sequences = vec![vec![first]];
            for &second in EndingItem::VARIANTS {
                sequences.push(vec![first, second]);
                for &third in EndingItem::VARIANTS {
                    sequences.push(vec![first, second, third]);
                }
            }
            for items in sequences {
                let mut tier = String::from("hello");
                for item in &items {
                    tier.push(' ');
                    tier.push_str(item.text());
                }
                let required = if ending_forbidden(&items) {
                    Required::Flagged
                } else {
                    Required::Agreement
                };
                let media = if items.contains(&EndingItem::Bullet) {
                    Media::Declared
                } else {
                    Media::Undeclared
                };
                let verdict = parsers.verdict(&tier_file(&tier, mode, media));
                cases += 1;
                if !required.holds(verdict) {
                    let _ = writeln!(
                        failures,
                        "{required:?} {mode:?} ending `{tier}`: {verdict:?}"
                    );
                }
            }
        }
    }

    assert!(failures.is_empty(), "{cases} cases; failures:\n{failures}");
}
