//! Where a slash (`/`) and a hyphen (`-`) may stand inside a word (E243).
//!
//! Both are ordinary word characters: the word-segment class both parsers
//! lex word text by admits them, so `and/or`, `BALB/c` and `re-do` are words.
//! What makes one illegal is its place in the word, which no single text leaf
//! can see: `a:-b` holds the leaf `-b` after a lengthening, and is legal,
//! while `-b` alone is not. So the rule reads the word's written spine, the
//! sequence of written characters, joins and shortening parentheses with
//! every marker that divides nothing (stress, lengthening, overlap, CA marks,
//! underline) left out. A segment-repetition delimiter (`↫`) is the one CA
//! mark that is a step: it brackets repeated material that is not lexical
//! (`↫b-b-b↫boy`), so it bounds the word's text the way a join does, and a
//! hyphen right after it (`↫-g-g↫go`, `↫uh-uh↫-um`) opens nothing. CHECK
//! reads it the same way and accepts both, while it refuses a hyphen after a
//! mark that divides nothing (`≠-um`, `ˈ-ab`; CHECK 11), as Chatter does.
//!
//! # The rules, as measured against CLAN CHECK
//!
//! A slash:
//!
//! - never ends a word's written text (`/f/`, `f/`, `ice+cream/`; CHECK 48),
//!   though a suffix may follow it (`/f/@q`, as CHECK accepts). A marker
//!   after it does not end the text (`f/:` is refused, where CHECK accepts);
//! - never stands beside another slash (`//`, `and//or`, `a////b`; CHECK 48
//!   and 65, and Chatter is stricter on `and//or`, since `//` is retracing
//!   notation);
//! - never opens a part after a join (`a+/b`; CHECK 66), nor a phonological
//!   fragment (`&+/f`, which CHECK reads as the terminator `+/`; CHECK 19).
//!   It may open any other word (`/f`, `0/f`, `&-/uh`), as CHECK's depfile
//!   declares.
//!
//! A hyphen:
//!
//! - never opens a word, a part after a join, or a shortening (`-nition`,
//!   `ice+-cream`, `(-n)ition`; CHECK 11, 65 and 67). As in CHECK, a filler,
//!   a nonword and an omitted word (`&--uh`, `&~-f`, `&~≠-um`, `0-ing`) are
//!   not judged for an opening hyphen: refusing them would be stricter than
//!   CHECK, which needs a maintainer's ruling that has not been made;
//! - never follows another hyphen (`re--do`; CHECK 67);
//! - is never followed by a join, a shortening's closing parenthesis or an
//!   apostrophe (`a-+b`, `(re-)do`, `a-'s`; CHECK 66 and 67);
//! - ends a word only when no suffix follows (`recog-` is legal,
//!   `recog-@q` is not; CHECK 67).
//!
//! Each word reports at most one diagnostic per mark, at its first misplaced
//! occurrence. A phonetic form (`@u`) is opaque and never judged.

use crate::model::content::word::{ShorteningItem, WordCategory, WordLeaf};
use crate::model::{CADelimiterType, Word, WordContent};
use crate::{ErrorCode, ErrorSink, ParseError};

/// The slash, as word text literally holds it.
const SLASH: char = '/';
/// The hyphen, as word text literally holds it.
const HYPHEN: char = '-';
/// The apostrophe, which may not follow a hyphen.
const APOSTROPHE: char = '\'';

/// One step of a word's written spine. Markers that divide nothing are not
/// steps at all.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Spine {
    /// Before the first written step of the word.
    Start,
    /// A written character of word text.
    Char(char),
    /// A compound, linkage or clitic join.
    Join,
    /// A shortening's opening parenthesis.
    Open,
    /// A shortening's closing parenthesis.
    Close,
    /// A phonetic form, opaque to this rule.
    Phonetic,
    /// A segment-repetition delimiter (`↫`), opening or closing a stretch of
    /// repeated material that is not lexical.
    Repetition,
}

impl Spine {
    /// The spine step a word leaf is, if it is one: a text leaf is several
    /// steps (one per character) and is fed character by character instead.
    const fn of_marker_or_structure(leaf: WordLeaf<'_>) -> Option<Self> {
        match leaf {
            WordLeaf::ShorteningOpen(_) => Some(Self::Open),
            WordLeaf::ShorteningClose(_) => Some(Self::Close),
            WordLeaf::ShorteningItem(ShorteningItem::Linkage(_))
            | WordLeaf::Item(
                WordContent::CompoundMarker(_)
                | WordContent::LinkageMarker(_)
                | WordContent::CliticBoundary(_),
            ) => Some(Self::Join),
            WordLeaf::Item(WordContent::Phonetic(_)) => Some(Self::Phonetic),
            WordLeaf::Item(WordContent::CADelimiter(delimiter))
                if matches!(delimiter.delimiter_type, CADelimiterType::SegmentRepetition) =>
            {
                Some(Self::Repetition)
            }
            WordLeaf::ShorteningItem(ShorteningItem::Text(_))
            | WordLeaf::Item(
                WordContent::Text(_)
                | WordContent::Shortening(_)
                | WordContent::OverlapPoint(_)
                | WordContent::CAElement(_)
                | WordContent::CADelimiter(_)
                | WordContent::StressMarker(_)
                | WordContent::Lengthening(_)
                | WordContent::SyllablePause(_)
                | WordContent::UnderlineBegin(_)
                | WordContent::UnderlineEnd(_),
            ) => None,
        }
    }
}

/// A misplaced slash, by the first rule it breaks.
#[derive(Clone, Copy)]
enum MisplacedSlash {
    Final,
    Doubled,
    AfterJoin,
    OpensFragment,
}

/// A misplaced hyphen, by the first rule it breaks.
#[derive(Clone, Copy)]
enum MisplacedHyphen {
    Opens,
    AfterJoin,
    OpensShortening,
    Doubled,
    BeforeJoin,
    BeforeClose,
    BeforeApostrophe,
    BeforeSuffix,
}

/// Which marks may open a word's text, by the word's category: the one rule
/// for the word's first spine step, so the slash and hyphen cases cannot be
/// derived from the category apart.
///
/// CHECK judges an opening hyphen in an ordinary word, a fragment and a
/// replacement, and passes it in a filler, a nonword and an omitted word. An
/// opening slash is misplaced only in a phonological fragment (`&+/f`).
#[derive(Clone, Copy)]
enum Opening {
    /// A phonological fragment: an opening slash or hyphen is misplaced.
    Fragment,
    /// An ordinary or CA-omitted word: an opening hyphen is misplaced, an
    /// opening slash is not (`/f`).
    Judged,
    /// A filler, nonword or omission: neither is judged.
    NotJudged,
}

impl Opening {
    const fn of(category: Option<&WordCategory>) -> Self {
        match category {
            Some(WordCategory::PhonologicalFragment) => Self::Fragment,
            None | Some(WordCategory::CAOmission) => Self::Judged,
            Some(WordCategory::Filler | WordCategory::Nonword | WordCategory::Omission) => {
                Self::NotJudged
            }
        }
    }

    /// The slash rule this opening breaks, if any.
    const fn slash(self) -> Option<MisplacedSlash> {
        match self {
            Self::Fragment => Some(MisplacedSlash::OpensFragment),
            Self::Judged | Self::NotJudged => None,
        }
    }

    /// The hyphen rule this opening breaks, if any.
    const fn hyphen(self) -> Option<MisplacedHyphen> {
        match self {
            Self::Fragment | Self::Judged => Some(MisplacedHyphen::Opens),
            Self::NotJudged => None,
        }
    }
}

/// The written spine of one word, read leaf by leaf in the walk that
/// measures its prosody, so the word is walked once.
pub(crate) struct MarkPlacement {
    previous: Spine,
    opening: Opening,
    slash: Option<MisplacedSlash>,
    hyphen: Option<MisplacedHyphen>,
}

impl MarkPlacement {
    /// Begin reading `word`'s spine.
    pub(crate) fn of(word: &Word) -> Self {
        Self {
            previous: Spine::Start,
            opening: Opening::of(word.category()),
            slash: None,
            hyphen: None,
        }
    }

    /// Read one more leaf of the word.
    pub(crate) fn push(&mut self, leaf: WordLeaf<'_>) {
        let text = match leaf {
            WordLeaf::Item(WordContent::Text(text))
            | WordLeaf::ShorteningItem(ShorteningItem::Text(text)) => text,
            WordLeaf::Item(_)
            | WordLeaf::ShorteningOpen(_)
            | WordLeaf::ShorteningItem(ShorteningItem::Linkage(_))
            | WordLeaf::ShorteningClose(_) => {
                if let Some(step) = Spine::of_marker_or_structure(leaf) {
                    self.step(step);
                }
                return;
            }
        };
        for character in text.chars() {
            self.step(Spine::Char(character));
        }
    }

    /// Judge one step against the step before it.
    fn step(&mut self, step: Spine) {
        let previous = self.previous;
        if previous == Spine::Char(HYPHEN) {
            let misplaced = match step {
                Spine::Join => Some(MisplacedHyphen::BeforeJoin),
                Spine::Close => Some(MisplacedHyphen::BeforeClose),
                Spine::Char(APOSTROPHE) => Some(MisplacedHyphen::BeforeApostrophe),
                // A doubled hyphen is reported at the second one, below.
                Spine::Char(_)
                | Spine::Start
                | Spine::Open
                | Spine::Phonetic
                | Spine::Repetition => None,
            };
            self.hyphen = self.hyphen.or(misplaced);
        }
        match step {
            Spine::Char(SLASH) => {
                let misplaced = match previous {
                    Spine::Char(SLASH) => Some(MisplacedSlash::Doubled),
                    Spine::Join => Some(MisplacedSlash::AfterJoin),
                    Spine::Start => self.opening.slash(),
                    Spine::Char(_)
                    | Spine::Open
                    | Spine::Close
                    | Spine::Phonetic
                    | Spine::Repetition => None,
                };
                self.slash = self.slash.or(misplaced);
            }
            Spine::Char(HYPHEN) => {
                let misplaced = match previous {
                    Spine::Start => self.opening.hyphen(),
                    Spine::Join => Some(MisplacedHyphen::AfterJoin),
                    Spine::Open => Some(MisplacedHyphen::OpensShortening),
                    Spine::Char(HYPHEN) => Some(MisplacedHyphen::Doubled),
                    Spine::Char(_) | Spine::Close | Spine::Phonetic | Spine::Repetition => None,
                };
                self.hyphen = self.hyphen.or(misplaced);
            }
            Spine::Char(_)
            | Spine::Start
            | Spine::Join
            | Spine::Open
            | Spine::Close
            | Spine::Phonetic
            | Spine::Repetition => {}
        }
        self.previous = step;
    }

    /// End the word and report each misplaced mark once, at the word.
    pub(crate) fn finish(mut self, word: &Word, errors: &impl ErrorSink) {
        let suffixed = word.form_type().is_some() || word.language_marker().is_some();
        match self.previous {
            Spine::Char(SLASH) if !suffixed => {
                self.slash = self.slash.or(Some(MisplacedSlash::Final));
            }
            Spine::Char(HYPHEN) if suffixed => {
                self.hyphen = self.hyphen.or(Some(MisplacedHyphen::BeforeSuffix));
            }
            Spine::Char(_)
            | Spine::Start
            | Spine::Join
            | Spine::Open
            | Spine::Close
            | Spine::Phonetic
            | Spine::Repetition => {}
        }
        if let Some(slash) = self.slash {
            let (message, suggestion) = slash.describe();
            errors.report(
                ParseError::at_location(ErrorCode::IllegalCharactersInWord, word.location, message)
                    .with_suggestion(suggestion),
            );
        }
        if let Some(hyphen) = self.hyphen {
            let (message, suggestion) = hyphen.describe();
            errors.report(
                ParseError::at_location(ErrorCode::IllegalCharactersInWord, word.location, message)
                    .with_suggestion(suggestion),
            );
        }
    }
}

impl MisplacedSlash {
    const fn describe(self) -> (&'static str, &'static str) {
        let suggestion = "Use [/] or [//] after a word for a retrace; a slash inside a word stands between written characters (and/or)";
        let message = match self {
            Self::Final => "A slash cannot end a word",
            Self::Doubled => "A word cannot hold two slashes in a row",
            Self::AfterJoin => "A slash cannot begin a part of a word after a join",
            Self::OpensFragment => "A phonological fragment (&+) cannot begin with a slash",
        };
        (message, suggestion)
    }
}

impl MisplacedHyphen {
    const fn describe(self) -> (&'static str, &'static str) {
        let suggestion = "A hyphen inside a word stands after written material (re-do, recog-); write a cut-off part as its own word";
        let message = match self {
            Self::Opens => "A hyphen cannot begin a word",
            Self::AfterJoin => "A hyphen cannot begin a part of a word after a join",
            Self::OpensShortening => "A hyphen cannot begin a shortening",
            Self::Doubled => "A word cannot hold two hyphens in a row",
            Self::BeforeJoin => "A hyphen cannot stand before a join",
            Self::BeforeClose => "A hyphen cannot end a shortening",
            Self::BeforeApostrophe => "A hyphen cannot be followed by an apostrophe",
            Self::BeforeSuffix => "A hyphen cannot stand before a word suffix",
        };
        (message, suggestion)
    }
}
