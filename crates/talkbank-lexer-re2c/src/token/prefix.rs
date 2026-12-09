//! A lexer-owned prefix payload.

use super::ByteRange;
use serde::Serialize;

/// The colon and tab every separator starts with.
const COLON_TAB: &str = ":\t";

/// Evidence that a lexer rule matched a separator: a colon, its tab, and any
/// further spaces and tabs, which CHAT trims (`sep` in `lexer.re`).
///
/// It carries no text because there is nothing left to inspect: a rule that
/// matched `sep` matched exactly that shape. Only this module makes one, and
/// only in a constructor that takes the position of the `colon` tag `sep`
/// sets, which a rule that did not match `sep` does not have. What it is to
/// the model (the header's written separator) is the parser's decision.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColonTab(());

impl ColonTab {
    /// Called only by this module's constructors that take a `colon` tag.
    const fn matched() -> Self {
        Self(())
    }
}

/// Prefix payload, excluding the separator and any extra whitespace its
/// lexer rule consumed after the tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct PrefixToken<'a> {
    text: &'a str,
}

impl<'a> PrefixToken<'a> {
    /// Called only at lexical admission, by a rule that matched `sep`, with
    /// the match's start and the position its `colon` tag recorded. The text
    /// runs through the separator's tab; the further spaces and tabs `sep`
    /// took are extra whitespace, which the separator owns, so the content
    /// starts after them.
    pub(crate) fn separated(input: &'a str, start: usize, colon: usize) -> Self {
        Self {
            text: &input[start..colon + COLON_TAB.len()],
        }
    }

    /// Called only at lexical admission, by a rule that matched no
    /// separator: the whole match.
    pub(crate) const fn whole(matched: &'a str) -> Self {
        Self { text: matched }
    }

    #[must_use]
    pub const fn text(&self) -> &'a str {
        self.text
    }
}

/// What a speaker-qualified header rule (`@Birth of`, `@Birthplace of`,
/// `@L1 of`) matched between its label and the speaker code after it,
/// decided once by that rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LabelGap {
    /// Spaces or tabs.
    Whitespace,
    /// Nothing: the speaker code, at this range, follows the label directly.
    Glued(ByteRange),
}

/// A prefix whose lexer rule matched its colon and tab, carrying them as a
/// required [`ColonTab`]: the speaker-qualified headers' (`@Birth of SPK:\t`)
/// tokens, whose rules cannot match without one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct SeparatedPrefixToken<'a> {
    #[serde(flatten)]
    prefix: PrefixToken<'a>,
    #[serde(skip)]
    written: ColonTab,
    #[serde(skip)]
    gap: LabelGap,
}

impl<'a> SeparatedPrefixToken<'a> {
    /// Called only at lexical admission, by a speaker-qualified header rule,
    /// whose `sep` follows the speaker code directly: the code runs from
    /// `speaker` to the position the `colon` tag recorded.
    pub(crate) fn from_lexed(input: &'a str, speaker: usize, colon: usize, gap: LabelGap) -> Self {
        Self {
            prefix: PrefixToken::whole(&input[speaker..colon]),
            written: ColonTab::matched(),
            gap,
        }
    }

    /// What the rule matched between the label and the speaker code.
    #[must_use]
    pub const fn label_gap(&self) -> LabelGap {
        self.gap
    }

    /// The speaker code the rule matched.
    #[must_use]
    pub const fn text(&self) -> &'a str {
        self.prefix.text()
    }

    /// The written colon and tab.
    #[must_use]
    pub const fn colon_tab(&self) -> ColonTab {
        self.written
    }
}

/// Body grammar selected by the exact dependent-prefix lexer rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum DependentBodyKind {
    /// Morphology with rejected-tier provenance.
    Mor,
    /// Actual phonology.
    Pho,
    /// Model phonology.
    Mod,
    /// Grammatical relations.
    Gra,
    /// Sign and gesture structure.
    Sin,
    /// Timed words.
    Wor,
    /// Text or a specialized tier lowered from text tokens.
    Text,
}

/// Complete dependent prefix carrying the lexer-selected body grammar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct DependentPrefixToken<'a> {
    #[serde(flatten)]
    prefix: PrefixToken<'a>,
    kind: DependentBodyKind,
}

impl<'a> DependentPrefixToken<'a> {
    pub(crate) const fn from_lexed(prefix: PrefixToken<'a>, kind: DependentBodyKind) -> Self {
        Self { prefix, kind }
    }

    /// Original prefix payload, excluding trailing separator spaces.
    #[must_use]
    pub const fn text(&self) -> &'a str {
        self.prefix.text()
    }

    /// Exact body grammar admitted by the lexer.
    #[must_use]
    pub const fn kind(&self) -> DependentBodyKind {
        self.kind
    }
}

/// Which gem marker a gem rule matched, as written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GemMarker {
    /// `@Bg`.
    Bg,
    /// `@Eg`.
    Eg,
    /// `@G`.
    G,
}

/// The identity of a header whose lexer rule matched its name, colon and
/// tab, selected by an exact lexer rule, never by a name substring. The gem
/// markers, whose colon is optional, and the catch-all rule are not here:
/// they are other [`HeaderPrefixFamily`] variants.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LexedHeader {
    /// `@ID`.
    Id,
    /// `@Types`.
    Types,
    /// `@Comment`.
    Comment,
    /// `@Languages`.
    Languages,
    /// `@Participants`.
    Participants,
    /// `@Date`.
    Date,
    /// `@Media`.
    Media,
    /// `@Options`.
    Options,
    /// `@Recording Quality`.
    RecordingQuality,
    /// `@Transcription`.
    Transcription,
    /// `@Number`.
    Number,
    /// `@Location`.
    Location,
    /// `@Situation`.
    Situation,
    /// `@Activities`.
    Activities,
    /// `@Room Layout`.
    RoomLayout,
    /// `@Tape Location`.
    TapeLocation,
    /// `@Time Duration`.
    TimeDuration,
    /// `@Time Start`.
    TimeStart,
    /// `@Transcriber`.
    Transcriber,
    /// `@Warning`.
    Warning,
    /// `@Page`.
    Page,
    /// `@Videos`.
    Videos,
    /// `@Thumbnail`.
    Thumbnail,
    /// `@T`.
    T,
    /// `@Bck`.
    Bck,
    /// `@PID`.
    Pid,
    /// `@Font`.
    Font,
    /// `@Window`.
    Window,
    /// `@Color words`.
    ColorWords,
}

/// Which lexer rule family a header prefix came from, with the separator
/// evidence that family can carry: required where the rule matched the
/// colon and tab, optional only for the gem markers, absent for the
/// catch-all (whose separator, if any, is the next token).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeaderPrefixFamily {
    /// A known header whose rule matched its colon and tab.
    Separated(LexedHeader, ColonTab),
    /// `@Bg`, `@Eg` or `@G`, written with its colon and tab or bare.
    Gem(GemMarker, Option<ColonTab>),
    /// The catch-all rule: a header name the lexer does not know.
    Unknown,
}

/// Header prefix retaining its source text and lexical identity.
///
/// Callers can inspect the family but cannot replace its lexer-owned identity.
/// ```compile_fail
/// use talkbank_lexer_re2c::token::{HeaderPrefixFamily, HeaderPrefixToken};
/// fn relabel(prefix: &mut HeaderPrefixToken<'_>) {
///     prefix.family = HeaderPrefixFamily::Unknown;
/// }
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct HeaderPrefixToken<'a> {
    #[serde(flatten)]
    prefix: PrefixToken<'a>,
    #[serde(skip)]
    family: HeaderPrefixFamily,
}

impl<'a> HeaderPrefixToken<'a> {
    /// Called only at lexical admission, by a known header's rule, which
    /// matches `sep`: `colon` is the position its `colon` tag recorded.
    pub(crate) fn separated(
        input: &'a str,
        start: usize,
        colon: usize,
        header: LexedHeader,
    ) -> Self {
        Self {
            prefix: PrefixToken::separated(input, start, colon),
            family: HeaderPrefixFamily::Separated(header, ColonTab::matched()),
        }
    }

    /// Called only at lexical admission, by a gem marker's rule that matches
    /// `sep`: `colon` is the position its `colon` tag recorded.
    pub(crate) fn gem(input: &'a str, start: usize, colon: usize, gem: GemMarker) -> Self {
        Self {
            prefix: PrefixToken::separated(input, start, colon),
            family: HeaderPrefixFamily::Gem(gem, Some(ColonTab::matched())),
        }
    }

    /// Called only at lexical admission, by a gem marker's rule that matches
    /// the marker alone.
    pub(crate) const fn bare_gem(matched: &'a str, gem: GemMarker) -> Self {
        Self {
            prefix: PrefixToken::whole(matched),
            family: HeaderPrefixFamily::Gem(gem, None),
        }
    }

    /// Called only at lexical admission, by the catch-all header rule.
    pub(crate) const fn unknown(matched: &'a str) -> Self {
        Self {
            prefix: PrefixToken::whole(matched),
            family: HeaderPrefixFamily::Unknown,
        }
    }

    /// Original prefix bytes, excluding trailing separator spaces.
    #[must_use]
    pub const fn text(&self) -> &'a str {
        self.prefix.text()
    }

    /// The lexer rule family and its separator evidence.
    #[must_use]
    pub const fn family(&self) -> HeaderPrefixFamily {
        self.family
    }
}
