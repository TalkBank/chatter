//! A source parse indexed once: a borrowing view of the source bytes and the
//! error-free model parsed from them, with a non-optional source span for
//! exactly five kinds of construct, each paired with its model node.
//!
//! # Why this exists
//!
//! A consumer of an error-free transcript (a merger, a forced aligner, a
//! converter) needs to know where things are in the bytes it was given: each
//! header line, each main tier with its continuation lines, each retrace and
//! freecode, and each main-tier media bullet with its interval. The general
//! model records a [`Location`] that is `Unlocated` for a constructed or
//! imported value, so a reader of a bare [`ChatFile`] has to handle that arm,
//! and a bullet there is a written timing that may be empty or backward.
//! Every consumer used to re-walk the model, unwrap the locations and
//! re-check the intervals.
//!
//! The index does that once, at a boundary where the source and its parse
//! are known to belong together and the parse is known to have recorded no
//! recovery. It turns every location into a [`Span`] that lies inside the
//! source on character boundaries, admits every main-tier bullet as a
//! [`MediaTiming`], and admits every freecode's code text. What it cannot
//! prove it refuses with a [`SourceIndexRefusal`]. The readers of
//! [`IndexedSourceChat`] therefore have no `Option` on a span or a code, no
//! order check on an interval, and no walk to do.
//!
//! # Three standings, one owner, one walk
//!
//! The index's guarantees are facts about the parse (no recovery, spans
//! present, main-tier bullets parsed and positive), not about validity, so
//! it is offered on every standing of the one source-bound owner,
//! [`SourceChat`]:
//!
//! | Owner (alias) | Standing of the model |
//! | --- | --- |
//! | [`ErrorFreeSourceChat`](crate::ErrorFreeSourceChat) | error-free parse, not validated |
//! | [`DeferredTimingSourceChat`](crate::DeferredTimingSourceChat) | validated, timing requirements deferred |
//! | [`AdmittedSourceChat`](crate::AdmittedSourceChat) | completely validated |
//!
//! Each is made only from a parse of its own bytes: the error-free
//! admission of the parser's result
//! ([`super::ParsedSourceChat::admit_error_free`]) and the transitions after
//! it, or the parser's preservation admission
//! ([`SourceChat::from_preservation`]). No caller can pair a source with a
//! model through these owners or claim that a parse did not recover.
//! The pairing is exact for Chatter's own parsers; a caller-written
//! [`talkbank_model::DocumentParser`] can still hand
//! [`super::parse_source_with_parser`] a model built from other bytes, which
//! the index catches only where a span falls outside the source or off a
//! character boundary. Sealing the parser traits is a recorded follow-up.
//! There is one `index` method, generic over the standing, and one walk.
//!
//! ```mermaid
//! stateDiagram-v2
//!     [*] --> Parsed: parse_source_with_parser
//!     Parsed --> ErrorFree: admit_error_free
//!     ErrorFree --> Admitted: admit
//!     ErrorFree --> Deferred: admit_deferring_timing
//!     ErrorFree --> Indexed: index
//!     Deferred --> Indexed: index
//!     Admitted --> Indexed: index
//!     ErrorFree --> Refused: index
//! ```
//!
//! # Every entry holds its own node
//!
//! The index is a view that borrows the admitted parse, so each entry holds
//! the model node it locates: an [`IndexedHeader`] its `&Header`, an
//! [`IndexedUtterance`] its `&Utterance` (both also their line's
//! [`ModelLineIdx`]), an [`IndexedRetrace`] its
//! [`RetraceRef`], an [`IndexedFreecode`] its `&Freecode` and its code text.
//! Nothing pairs a list of spans with a second walk of the model, so the
//! pairing cannot drift or be truncated, and a consumer keyed by span reads
//! the node from the same entry (two identical freecodes on one line, one inside a retrace, are two
//! entries with two spans and two nodes).
//!
//! # What the index promises, and nothing else
//!
//! Header lines and utterances in document order ([`IndexedSourceChat::lines`]),
//! main tiers, retraces, freecodes, and terminal and internal main-tier
//! bullets. Other constructs (words, dependent tiers, bullets on dependent
//! tiers) are not indexed: a consumer that needs one reads the model, whose
//! locations are the general, optional ones.
//!
//! # The tricky part: the index re-admits what validation proves
//!
//! Validation checks `start < end` for every main-tier bullet, terminal and
//! internal (E362), so no valid or deferred-timing transcript reaches
//! [`SourceIndexRefusal::NonPositiveBullet`]; an error-free parse that was
//! never validated can. The index admits each bullet itself on every route,
//! because validation's proof is not yet carried on the admitted parse;
//! carrying it would delete that refusal on the validated routes. See the
//! book chapter "Admitted Timing and the Indexed Source Parse".

use std::ops::ControlFlow;

use talkbank_model::alignment::helpers::{ContentItem, try_walk_content};
use talkbank_model::model::{
    BulletState, ChatFile, ContentStructure, Descend, Freecode, Header, Line, MainTierBullet,
    MediaTiming, NonPositiveTiming, RetraceRef, SelectedMedia, Utterance,
};
use talkbank_model::{Location, Span};

use super::{SourceChat, Standing};

/// Which kind of indexed construct a refusal is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IndexedConstruct {
    /// A header line (`@...`).
    HeaderLine,
    /// A main tier, continuation lines included.
    MainTier,
    /// A retrace, its content through its marker.
    Retrace,
    /// A freecode (`[^ text]`).
    Freecode,
    /// A main-tier media bullet, terminal or internal.
    Bullet,
}

/// A line's position in the model's line sequence ([`ChatFile::lines`]).
///
/// Made only by the index walk, so it always names a line of the document
/// the entry or refusal is about: an [`IndexedHeader`] and an
/// [`IndexedUtterance`] carry their own ([`IndexedHeader::line`],
/// [`IndexedUtterance::line`]), so a reader of [`IndexedSourceChat::utterances`]
/// or [`IndexedSourceChat::header_lines`] knows the model line without
/// counting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ModelLineIdx(usize);

impl ModelLineIdx {
    /// The 0-based position in [`ChatFile::lines`].
    #[must_use]
    pub const fn get(self) -> usize {
        self.0
    }
}

/// Why a source parse could not be indexed. One enum for every route; which
/// arms each route can reach:
///
/// | Arm | [`ErrorFreeSourceChat`](crate::ErrorFreeSourceChat) | [`DeferredTimingSourceChat`](crate::DeferredTimingSourceChat), [`AdmittedSourceChat`](crate::AdmittedSourceChat) |
/// | --- | --- | --- |
/// | `NonPositiveBullet` | reachable: nothing has run E362 | unreachable: E362 refuses it (deferral defers only document order, E701 and E704) |
/// | `Unlocated`, `OutsideSource` | a parser defect | a parser defect |
/// | `Recovered` | an admission defect: error-free admission refuses every such state | an admission defect |
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SourceIndexRefusal {
    /// A construct the parse produced carries no source location.
    #[error("{construct:?} on model line {} has no source location", line.get())]
    Unlocated {
        /// The line holding it.
        line: ModelLineIdx,
        /// What it is.
        construct: IndexedConstruct,
    },
    /// A construct's location does not lie inside the source on character
    /// boundaries.
    #[error(
        "{construct:?} on model line {} is located at {}..{}, outside the source",
        line.get(),
        span.start(),
        span.end()
    )]
    OutsideSource {
        /// The line holding it.
        line: ModelLineIdx,
        /// What it is.
        construct: IndexedConstruct,
        /// The location the parse recorded.
        span: Span,
    },
    /// A main-tier bullet is empty or backward, so it is not an interval.
    /// Unreachable for a valid transcript (E362 covers every main-tier
    /// bullet).
    #[error(
        "main-tier bullet at {}..{} on model line {}: {reason}",
        span.start(),
        span.end(),
        line.get()
    )]
    NonPositiveBullet {
        /// The line holding it.
        line: ModelLineIdx,
        /// Where the bullet is.
        span: Span,
        /// Why its written offsets are not an interval; it holds them.
        reason: NonPositiveTiming,
    },
    /// The line holds content kept from parser recovery: an unreadable line,
    /// a parser's record, a bullet kept as rejected source, or a freecode
    /// with no code text. Unreachable on every route: error-free admission,
    /// which every owner passed, refuses each of these structurally, so
    /// reaching this arm would be a defect of that check, as `Unlocated`
    /// and `OutsideSource` would be of a parser. Kept as an arm because the
    /// model's `Line`, `BulletState` and `Freecode` keep these states in
    /// their types, so the walk still meets them: the index refuses them
    /// rather than panic, skip a line or invent a code.
    #[error("model line {} holds content kept from parser recovery", line.get())]
    Recovered {
        /// The line holding it.
        line: ModelLineIdx,
    },
}

/// A span of the source and the text it covers.
///
/// Made only by the index, from a location it checked against the source
/// (located, inside it, on character boundaries), so holding one is the
/// proof that `text` is exactly the source at `span`. Every reader of
/// [`IndexedSourceChat`] returns these; none returns an `Option`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceText<'a> {
    span: Span,
    text: &'a str,
}

impl<'a> SourceText<'a> {
    /// The byte span in the source.
    #[must_use]
    pub const fn span(self) -> Span {
        self.span
    }

    /// The source bytes the span covers.
    #[must_use]
    pub const fn text(self) -> &'a str {
        self.text
    }
}

/// A main-tier media bullet: where it is written and its admitted interval.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimedBullet<'a> {
    source: SourceText<'a>,
    timing: MediaTiming,
}

impl<'a> TimedBullet<'a> {
    /// The bullet as written, delimiters included.
    #[must_use]
    pub const fn source(self) -> SourceText<'a> {
        self.source
    }

    /// Its admitted interval.
    #[must_use]
    pub const fn timing(self) -> MediaTiming {
        self.timing
    }
}

/// One header line of an [`IndexedSourceChat`]: the header and its source.
#[derive(Debug, Clone, Copy)]
pub struct IndexedHeader<'a> {
    line: ModelLineIdx,
    header: &'a Header,
    source: SourceText<'a>,
}

impl<'a> IndexedHeader<'a> {
    /// The header line's position in [`ChatFile::lines`].
    #[must_use]
    pub const fn line(self) -> ModelLineIdx {
        self.line
    }

    /// The header value.
    #[must_use]
    pub const fn header(self) -> &'a Header {
        self.header
    }

    /// The line as written.
    #[must_use]
    pub const fn source(self) -> SourceText<'a> {
        self.source
    }
}

/// Where a retrace sits in its main tier.
///
/// A closed pair, decided by the index walk from where it met the retrace, so
/// a consumer that reads only one kind matches this instead of matching
/// content nodes to find out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RetraceNesting {
    /// The retrace is an item of the main tier's own content list
    /// ([`talkbank_model::model::TierContent::content`]), in either
    /// spelling: bare (`<a b> [/]`, [`RetraceRef::Bare`]) or annotated
    /// (`<a b> [/] [* p:w]`, [`RetraceRef::Annotated`]). An annotated retrace
    /// is ONE retrace: its inner [`talkbank_model::model::Retrace`] node
    /// ([`RetraceRef::inner`]) is the top-level retrace, and is not listed a
    /// second time.
    TopLevel,
    /// The retrace was reached by descending into a container: inside an
    /// angle group, a quotation, a phonological or sign group, or the
    /// retraced content of another retrace.
    Nested,
}

/// One retrace of an [`IndexedUtterance`]: the node, where it sits, and its
/// source.
#[derive(Debug, Clone, Copy)]
pub struct IndexedRetrace<'a> {
    node: RetraceRef<'a>,
    nesting: RetraceNesting,
    source: SourceText<'a>,
}

impl<'a> IndexedRetrace<'a> {
    /// The retrace node, in the spelling the file used.
    #[must_use]
    pub const fn node(self) -> RetraceRef<'a> {
        self.node
    }

    /// Whether it is an item of the main tier's own content or nested inside
    /// another construct.
    #[must_use]
    pub const fn nesting(self) -> RetraceNesting {
        self.nesting
    }

    /// The retrace as written: its content through its marker, and any
    /// annotations scoped to it ([`RetraceRef::location`]).
    #[must_use]
    pub const fn source(self) -> SourceText<'a> {
        self.source
    }
}

/// One freecode of an [`IndexedUtterance`]: the node, its code text and
/// its source.
#[derive(Debug, Clone, Copy)]
pub struct IndexedFreecode<'a> {
    node: &'a Freecode,
    /// The node's [`Freecode::text`], admitted when the index was built: a
    /// freecode with none is refused there, so this is never absent.
    code: &'a str,
    source: SourceText<'a>,
}

impl<'a> IndexedFreecode<'a> {
    /// The freecode node.
    #[must_use]
    pub const fn node(self) -> &'a Freecode {
        self.node
    }

    /// The code text, its padding trimmed: `note` for `[^ note]`. The
    /// node's [`Freecode::text`] is optional because a recovered freecode has
    /// none; error-free admission refused that case, and the index refuses it
    /// again rather than invent a code ([`SourceIndexRefusal::Recovered`]),
    /// so this is not optional.
    #[must_use]
    pub const fn code(self) -> &'a str {
        self.code
    }

    /// The freecode as written, brackets included.
    #[must_use]
    pub const fn source(self) -> SourceText<'a> {
        self.source
    }
}

/// One utterance of an [`IndexedSourceChat`], with its indexed spans.
#[derive(Debug, Clone)]
pub struct IndexedUtterance<'a> {
    line: ModelLineIdx,
    utterance: &'a Utterance,
    main_tier: SourceText<'a>,
    retraces: Vec<IndexedRetrace<'a>>,
    freecodes: Vec<IndexedFreecode<'a>>,
    terminal_bullet: Option<TimedBullet<'a>>,
    internal_bullets: Vec<TimedBullet<'a>>,
    selected_media: Option<SelectedMedia<TimedBullet<'a>>>,
}

impl<'a> IndexedUtterance<'a> {
    /// The utterance's position in [`ChatFile::lines`].
    #[must_use]
    pub const fn line(&self) -> ModelLineIdx {
        self.line
    }

    /// The utterance as the model holds it.
    #[must_use]
    pub const fn utterance(&self) -> &'a Utterance {
        self.utterance
    }

    /// The main tier as written, continuation lines included, measured as
    /// both parsers measure a line.
    #[must_use]
    pub const fn main_tier(&self) -> SourceText<'a> {
        self.main_tier
    }

    /// Every retrace on the main tier, in document order, an enclosing
    /// retrace before the retraces nested in it, each with its
    /// [`RetraceNesting`]. A consumer that wants only the top-level ones
    /// filters on [`IndexedRetrace::nesting`].
    pub fn retraces(&self) -> impl ExactSizeIterator<Item = IndexedRetrace<'a>> + '_ {
        self.retraces.iter().copied()
    }

    /// Every freecode on the main tier, in document order, at any depth
    /// (inside groups, quotations and retraces too).
    pub fn freecodes(&self) -> impl ExactSizeIterator<Item = IndexedFreecode<'a>> + '_ {
        self.freecodes.iter().copied()
    }

    /// The bullet after the terminator, if the main tier has one.
    #[must_use]
    pub const fn terminal_bullet(&self) -> Option<TimedBullet<'a>> {
        self.terminal_bullet
    }

    /// Every internal bullet of the main tier, in document order, at any
    /// depth: those directly in the tier's content and those inside angle
    /// groups, quotations, phonological and sign groups and retraces. This
    /// is the scope of
    /// [`talkbank_model::model::TierContent::try_for_each_media_bullet`],
    /// which the interval rule (E362) also reads; the terminal bullet is not
    /// among them.
    ///
    /// It is wider than the bullet an utterance is timed by: see
    /// [`Self::selected_media`].
    pub fn internal_bullets(&self) -> impl ExactSizeIterator<Item = TimedBullet<'a>> + '_ {
        self.internal_bullets.iter().copied()
    }

    /// The bullet that times this utterance, with the role that supplied it:
    /// exactly the model's selection
    /// ([`Utterance::selected_media_bullet`]), the terminal bullet when the
    /// tier has one, otherwise the first internal bullet DIRECTLY in the
    /// tier's top-level content (a bullet nested in a group or a retrace
    /// never times the utterance). `None` when neither exists.
    ///
    /// Not a second copy of the rule: the index asks the model which
    /// position it selects ([`Utterance::selected_media_position`]) and
    /// admits that bullet, so the two cannot disagree.
    #[must_use]
    pub const fn selected_media(&self) -> Option<SelectedMedia<TimedBullet<'a>>> {
        self.selected_media
    }
}

/// One line of an [`IndexedSourceChat`], as [`IndexedSourceChat::lines`]
/// yields them in document order: a header line or an utterance.
///
/// Every line of the model is one of these (the index refuses a recovered
/// line), so the position of a line in [`IndexedSourceChat::lines`] is its
/// position in [`ChatFile::lines`], which [`Self::line`] reads without a
/// counter. It borrows the index.
#[derive(Debug, Clone, Copy)]
pub enum IndexedLine<'a> {
    /// A header line (`@...`).
    Header(IndexedHeader<'a>),
    /// An utterance: its main tier and what the index found on it.
    Utterance(&'a IndexedUtterance<'a>),
}

impl IndexedLine<'_> {
    /// The line's position in [`ChatFile::lines`], whichever kind it is.
    #[must_use]
    pub const fn line(&self) -> ModelLineIdx {
        match self {
            Self::Header(header) => header.line,
            Self::Utterance(utterance) => utterance.line,
        }
    }
}

/// The index's storage for one line: the owned form of [`IndexedLine`].
///
/// One sequence in document order is the only storage, so
/// [`IndexedSourceChat::lines`], [`IndexedSourceChat::header_lines`] and
/// [`IndexedSourceChat::utterances`] are three readings of it and cannot
/// disagree about order.
#[derive(Debug, Clone)]
enum IndexedEntry<'a> {
    Header(IndexedHeader<'a>),
    Utterance(IndexedUtterance<'a>),
}

impl IndexedEntry<'_> {
    /// The entry as a reader sees it, borrowing the index. Both entry
    /// types are covariant in their lifetime, so the stored `'a` shortens to
    /// the borrow without a copy.
    const fn view(&self) -> IndexedLine<'_> {
        match self {
            Self::Header(header) => IndexedLine::Header(*header),
            Self::Utterance(utterance) => IndexedLine::Utterance(utterance),
        }
    }
}

/// A source parse indexed once: a view borrowing its source and error-free
/// model, with a span for every header line, main tier, retrace, freecode
/// and main-tier bullet, each entry holding its own model node, each
/// freecode its code text and each bullet its admitted [`MediaTiming`].
///
/// Made only by [`SourceChat::index`], on an owner that binds a source to
/// its own unrecovered parse at any standing.
///
/// ```compile_fail,E0451
/// # fn forge(source: &str, document: &talkbank_model::ChatFile) {
/// let _ = talkbank_transform::IndexedSourceChat {
///     source,
///     document,
///     lines: Vec::new(),
/// };
/// # }
/// ```
#[derive(Debug, Clone)]
pub struct IndexedSourceChat<'a> {
    source: &'a str,
    document: &'a ChatFile,
    /// Every line of `document`, in its order, one entry each.
    lines: Vec<IndexedEntry<'a>>,
}

impl<'a> IndexedSourceChat<'a> {
    /// The original bytes.
    #[must_use]
    pub const fn source(&self) -> &'a str {
        self.source
    }

    /// The model parsed from [`Self::source`], read-only. Error-free on
    /// every route; whether it is also valid is the standing of the owner
    /// that was indexed.
    #[must_use]
    pub const fn document(&self) -> &'a ChatFile {
        self.document
    }

    /// Every line, header lines and utterances together, in document order:
    /// the n-th item is line n of [`ChatFile::lines`].
    pub fn lines(&self) -> impl ExactSizeIterator<Item = IndexedLine<'_>> {
        self.lines.iter().map(IndexedEntry::view)
    }

    /// Every header line, in file order, each with its header: the header
    /// items of [`Self::lines`].
    pub fn header_lines(&self) -> impl Iterator<Item = IndexedHeader<'a>> + '_ {
        self.lines.iter().filter_map(|entry| match entry {
            IndexedEntry::Header(header) => Some(*header),
            IndexedEntry::Utterance(_) => None,
        })
    }

    /// Every utterance, in file order, with its indexed spans: the
    /// utterance items of [`Self::lines`].
    pub fn utterances(&self) -> impl Iterator<Item = &IndexedUtterance<'a>> {
        self.lines.iter().filter_map(|entry| match entry {
            IndexedEntry::Utterance(utterance) => Some(utterance),
            IndexedEntry::Header(_) => None,
        })
    }
}

impl<S: Standing> SourceChat<'_, S> {
    /// Index this parse once, at any standing: a span inside the source for
    /// every header line, main tier, retrace, freecode and main-tier bullet,
    /// each with its model node and its line, each freecode's code text, and
    /// each bullet's interval admitted as a [`MediaTiming`]. The index
    /// borrows this owner; it copies no model value. Every standing indexes
    /// through this one method and one walk, so the indexes of one parse at
    /// its three standings are identical.
    ///
    /// # Errors
    /// [`SourceIndexRefusal`]. On an error-free parse
    /// ([`crate::ErrorFreeSourceChat`]) a main-tier bullet that is empty or
    /// backward is reachable ([`SourceIndexRefusal::NonPositiveBullet`]),
    /// since nothing has run E362. On a validated standing
    /// ([`crate::DeferredTimingSourceChat`], [`crate::AdmittedSourceChat`])
    /// it is not: deferral defers document order (E362), E701 and E704,
    /// never the interval check on a single bullet. Every other arm is a
    /// defect of a parser or of error-free admission on every standing.
    pub fn index(&self) -> Result<IndexedSourceChat<'_>, SourceIndexRefusal> {
        index_parse(self.source(), self.document())
    }
}

/// The one index walk, over a source and the model its owner proved was
/// parsed from it without recovery. Private: only [`SourceChat::index`]
/// reaches it, so no caller pairs a source and a model itself.
fn index_parse<'a>(
    source: &'a str,
    document: &'a ChatFile,
) -> Result<IndexedSourceChat<'a>, SourceIndexRefusal> {
    // Exactly one entry per line, or a refusal.
    let mut lines = Vec::with_capacity(document.lines().len());
    for (position, line) in document.lines().iter().enumerate() {
        let line_idx = ModelLineIdx(position);
        let entry = match line {
            Line::Header(line_header) => IndexedEntry::Header(IndexedHeader {
                line: line_idx,
                header: line_header.as_ref(),
                source: admit_span(
                    source,
                    line_header.location(),
                    line_idx,
                    IndexedConstruct::HeaderLine,
                )?,
            }),
            Line::Utterance(utterance) => {
                IndexedEntry::Utterance(index_utterance(source, utterance, line_idx)?)
            }
            // Error-free admission refused both; see `Recovered`.
            Line::Unreadable(_) | Line::Record(_) => {
                return Err(SourceIndexRefusal::Recovered { line: line_idx });
            }
        };
        lines.push(entry);
    }
    Ok(IndexedSourceChat {
        source,
        document,
        lines,
    })
}

/// Index one utterance: its main tier, its retraces, its freecodes and its
/// media bullets, and the bullet the model selects to time it.
fn index_utterance<'a>(
    source: &'a str,
    utterance: &'a Utterance,
    line: ModelLineIdx,
) -> Result<IndexedUtterance<'a>, SourceIndexRefusal> {
    let main = &utterance.main;
    let main_tier = admit_span(source, main.location, line, IndexedConstruct::MainTier)?;

    // Retraces: the structural walk, which yields every retrace node,
    // nested ones included, outermost first. It visits each top-level item
    // itself before anything it encloses, so the first node of each walk is
    // the only top-level one. It cannot return a value, so the first refusal
    // is kept and the walk told to stop.
    let mut retraces = Vec::new();
    let mut refused = None;
    for item in &main.content.content {
        let mut nesting = RetraceNesting::TopLevel;
        item.structure().walk(&mut |structure| {
            let here = std::mem::replace(&mut nesting, RetraceNesting::Nested);
            match structure {
                ContentStructure::Retrace(node) => {
                    match admit_span(source, node.location(), line, IndexedConstruct::Retrace) {
                        Ok(text) => {
                            retraces.push(IndexedRetrace {
                                node,
                                nesting: here,
                                source: text,
                            });
                            Descend::Into
                        }
                        Err(reason) => {
                            refused = Some(reason);
                            Descend::Stop
                        }
                    }
                }
                ContentStructure::Word(_)
                | ContentStructure::Group(_)
                | ContentStructure::Leaf(_) => Descend::Into,
            }
        });
        if let Some(reason) = refused.take() {
            return Err(reason);
        }
    }

    // Freecodes: the content walk with no tier domain, which enters every
    // container, retraces included. Each is admitted twice over: its span,
    // and its code text, which a recovered freecode lacks (error-free
    // admission already refused one; the model type still has the case).
    let mut freecodes = Vec::new();
    let walked = try_walk_content(&main.content.content, None, &mut |item| {
        // Only freecodes are indexed here; every other leaf is passed over.
        if let ContentItem::Freecode(node) = item {
            let admitted = admit_span(source, node.location, line, IndexedConstruct::Freecode)
                .and_then(|text| match node.text() {
                    Some(code) => Ok(IndexedFreecode {
                        node,
                        code,
                        source: text,
                    }),
                    None => Err(SourceIndexRefusal::Recovered { line }),
                });
            match admitted {
                Ok(freecode) => freecodes.push(freecode),
                Err(reason) => return ControlFlow::Break(reason),
            }
        }
        ControlFlow::Continue(())
    });
    if let ControlFlow::Break(reason) = walked {
        return Err(reason);
    }

    // Media bullets: the model's one definition of the tier's bullets, in
    // document order, each with its role.
    let mut internal_bullets = Vec::new();
    let mut terminal_bullet = None;
    let walked = main.content.try_for_each_media_bullet(|bullet| {
        match (bullet, admit_bullet(source, bullet.state(), line)) {
            (_, Err(reason)) => return ControlFlow::Break(reason),
            (MainTierBullet::Internal(_), Ok(timed)) => internal_bullets.push(timed),
            (MainTierBullet::Terminal(_), Ok(timed)) => terminal_bullet = Some(timed),
        }
        ControlFlow::Continue(())
    });
    if let ControlFlow::Break(reason) = walked {
        return Err(reason);
    }

    // The timing bullet: the position the model selects, admitted. The
    // chosen bullet is one of those just indexed, so this admission yields
    // the same span and interval; it is repeated rather than looked up so
    // that no second rule decides which entry was chosen.
    let selected_media = utterance
        .selected_media_position()
        .map(|position| {
            let timed = admit_bullet(source, position.into_inner(), line)?;
            Ok(position.map(|_| timed))
        })
        .transpose()?;

    Ok(IndexedUtterance {
        line,
        utterance,
        main_tier,
        retraces,
        freecodes,
        terminal_bullet,
        internal_bullets,
        selected_media,
    })
}

/// A location the parse recorded, admitted as a span of `source`: located,
/// and covering whole characters inside it. The one constructor of
/// [`SourceText`].
fn admit_span(
    source: &str,
    location: Location,
    line: ModelLineIdx,
    construct: IndexedConstruct,
) -> Result<SourceText<'_>, SourceIndexRefusal> {
    match location {
        Location::Unlocated => Err(SourceIndexRefusal::Unlocated { line, construct }),
        Location::Located(span) => match source.get(span.to_range()) {
            Some(text) => Ok(SourceText { span, text }),
            None => Err(SourceIndexRefusal::OutsideSource {
                line,
                construct,
                span,
            }),
        },
    }
}

/// A main-tier bullet admitted: its source and its interval.
fn admit_bullet<'a>(
    source: &'a str,
    bullet: &BulletState,
    line: ModelLineIdx,
) -> Result<TimedBullet<'a>, SourceIndexRefusal> {
    match bullet {
        BulletState::Unparsed { .. } => Err(SourceIndexRefusal::Recovered { line }),
        BulletState::Parsed(bullet) => {
            let text = admit_span(source, bullet.location, line, IndexedConstruct::Bullet)?;
            let timing = bullet.timing.try_admit().map_err(|reason| {
                SourceIndexRefusal::NonPositiveBullet {
                    line,
                    span: text.span,
                    reason,
                }
            })?;
            Ok(TimedBullet {
                source: text,
                timing,
            })
        }
    }
}
