//! Keep placed source recovery on the side of its owning content where it was written.

use super::errors::unreadable_item;
use crate::error::ErrorSink;
use crate::generated_views::{AsRawNode, Placement, Recovery, SourceWalk};
use crate::parser::tree_parsing::parser_helpers::surface_displaced_node;
use talkbank_model::UnreadableContent;
use tree_sitter::Node;

/// A place a kept stretch takes, in the order the model writes them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Place {
    /// Ahead of, or among, the slots the model writes before the contents (a
    /// tier's linkers and language precode). Those slots then do not open the
    /// tier, so they are not linkers or a precode: they are part of the
    /// unreadable run (see [`DisplacedStretches::take_ahead`]).
    AheadOfHead,
    /// After the head slots and before the contents (or, where the carrier
    /// has no contents, anywhere between the head and the tail).
    BeforeContents,
    /// After the contents and before the tail slots.
    AfterContents,
    /// After a slot the model writes after the contents (a tier's ending, a
    /// group's closing delimiter or its annotations). The carrier holds no
    /// content there, and keeping the stretch beside its contents would
    /// write it back before that slot, so the carrier's owner keeps it after
    /// the carrier ([`Flank`]).
    PastTail,
}

/// Where a content carrier's contents are, or that it has none.
#[derive(Clone, Debug)]
pub(crate) enum ContentsPlace {
    /// The contents occupy these bytes.
    At(std::ops::Range<usize>),
    /// The carrier has no contents (an ERROR or nothing took their place).
    Absent,
}

/// The byte ranges of a content carrier's slots that decide a displaced
/// stretch's [`Place`].
#[derive(Clone, Debug)]
pub(crate) struct SlotLayout {
    /// The slots written before the contents, from the first one's start to
    /// the last one's end, when there are any.
    head: Option<std::ops::Range<usize>>,
    /// The contents.
    contents: ContentsPlace,
    /// Where the first slot written after the contents starts, when there is
    /// one.
    tail_start: Option<usize>,
}

impl SlotLayout {
    /// The layout of a carrier with these slots.
    pub(crate) const fn new(
        head: Option<std::ops::Range<usize>>,
        contents: ContentsPlace,
        tail_start: Option<usize>,
    ) -> Self {
        Self {
            head,
            contents,
            tail_start,
        }
    }

    /// The place among the slots a node at `range` stands at.
    pub(crate) fn place_of(&self, range: std::ops::Range<usize>) -> Place {
        if self.tail_start.is_some_and(|tail| range.start >= tail) {
            return Place::PastTail;
        }
        if self
            .head
            .as_ref()
            .is_some_and(|head| range.start < head.end)
        {
            return Place::AheadOfHead;
        }
        match &self.contents {
            ContentsPlace::At(contents) if range.end <= contents.start => Place::BeforeContents,
            ContentsPlace::At(_) => Place::AfterContents,
            ContentsPlace::Absent => Place::BeforeContents,
        }
    }
}

/// The ERROR stretches a content carrier's recovery left beside its
/// `contents`, each kept as the model's unreadable item, by its [`Place`].
#[must_use = "the stretches hold source bytes the model must keep"]
pub(crate) struct DisplacedStretches {
    ahead: Vec<UnreadableContent>,
    before: Vec<UnreadableContent>,
    after: Vec<UnreadableContent>,
    past: Vec<UnreadableContent>,
}

/// The stretches an item's carriers hold outside the item itself, which the
/// item's owner keeps beside it: those ahead of the item (before a single
/// item's start) and those past its tail (see [`Place::PastTail`]), each in
/// source order.
#[must_use = "the stretches hold source bytes the model must keep"]
pub(crate) struct Flank {
    ahead: Vec<UnreadableContent>,
    past: Vec<UnreadableContent>,
}

impl Flank {
    /// No stretches.
    pub(crate) const fn none() -> Self {
        Self {
            ahead: Vec::new(),
            past: Vec::new(),
        }
    }

    /// Keep `stretch` ahead of the item.
    pub(crate) fn push_ahead(&mut self, stretch: UnreadableContent) {
        self.ahead.push(stretch);
        sort_by_start(&mut self.ahead);
    }

    /// Keep `stretch` past the item.
    pub(crate) fn push_past(&mut self, stretch: UnreadableContent) {
        self.past.push(stretch);
        sort_by_start(&mut self.past);
    }

    /// Add `other`'s stretches, each on its own side.
    pub(crate) fn append(&mut self, other: Self) {
        self.ahead.extend(other.ahead);
        sort_by_start(&mut self.ahead);
        self.past.extend(other.past);
        sort_by_start(&mut self.past);
    }

    /// Add `past`'s stretches past the item.
    pub(crate) fn append_past(&mut self, past: Past) {
        self.past.extend(past.0);
        sort_by_start(&mut self.past);
    }

    /// The stretches ahead of the item and past it, each in source order.
    pub(crate) fn into_sides(self) -> (Vec<UnreadableContent>, Vec<UnreadableContent>) {
        (self.ahead, self.past)
    }
}

/// A content item's outcome together with every stretch its carriers hold
/// beside it, on every exit: a parser cannot refuse an item and lose the
/// stretches it already placed. Its owner keeps the two with [`keep_item`].
#[must_use = "the stretches hold source bytes the model must keep"]
pub(crate) struct Bracketed<T> {
    outcome: talkbank_model::ParseOutcome<T>,
    flank: Flank,
}

impl<T> Bracketed<T> {
    /// `outcome`, with the stretches `flank` holds beside it.
    pub(crate) const fn new(outcome: talkbank_model::ParseOutcome<T>, flank: Flank) -> Self {
        Self { outcome, flank }
    }

    /// The outcome, with its stretches added to `flank`.
    pub(crate) fn into_outcome(self, flank: &mut Flank) -> talkbank_model::ParseOutcome<T> {
        flank.append(self.flank);
        self.outcome
    }

    /// An outcome whose carriers hold no stretch beside it.
    pub(crate) const fn bare(outcome: talkbank_model::ParseOutcome<T>) -> Self {
        Self::new(outcome, Flank::none())
    }
}

/// The list entries for one item whose CST node is `node`: a parsed item
/// with its flanking stretches in source order; a refused item as one
/// unreadable stretch holding its bytes and every stretch beside it, so a
/// refusal never removes bytes from the model. Nothing for a refused
/// item that holds no written byte (a MISSING placeholder).
pub(crate) fn keep_item<T>(
    item: Bracketed<T>,
    node: Node<'_>,
    source: &str,
    wrap: fn(UnreadableContent) -> T,
) -> Vec<T> {
    let Bracketed { outcome, flank } = item;
    let (ahead, past) = flank.into_sides();
    match outcome {
        talkbank_model::ParseOutcome::Parsed(parsed) => ahead
            .into_iter()
            .map(wrap)
            .chain(std::iter::once(parsed))
            .chain(past.into_iter().map(wrap))
            .collect(),
        talkbank_model::ParseOutcome::Rejected => {
            let spans = ahead
                .iter()
                .chain(&past)
                .filter_map(|stretch| stretch.location.span());
            let start = spans
                .clone()
                .map(|span| span.start())
                .chain([node.start_byte()])
                .min()
                .unwrap_or(node.start_byte());
            let end = spans
                .map(|span| span.end())
                .chain([node.end_byte()])
                .max()
                .unwrap_or(node.end_byte());
            source
                .get(start..end)
                .and_then(|raw| {
                    let lead = raw.len() - raw.trim_start().len();
                    let text = raw.trim();
                    let at = start + lead;
                    UnreadableContent::new(talkbank_model::Span::new(at, at + text.len()), text)
                })
                .map(wrap)
                .into_iter()
                .collect()
        }
    }
}

/// The stretches a content carrier holds past its tail, in source order,
/// which its owner keeps after the carrier (see [`Place::PastTail`]).
#[must_use = "the stretches hold source bytes the model must keep"]
pub(crate) struct Past(Vec<UnreadableContent>);

impl Past {
    /// No stretches.
    pub(crate) const fn none() -> Self {
        Self(Vec::new())
    }

    /// The stretches, in source order.
    pub(crate) fn into_stretches(self) -> Vec<UnreadableContent> {
        self.0
    }
}

/// Order `stretches` by where they start.
fn sort_by_start(stretches: &mut [UnreadableContent]) {
    stretches.sort_by_key(|stretch| stretch.location.span().map(|span| span.start()));
}

impl DisplacedStretches {
    /// No stretches yet.
    pub(crate) const fn none() -> Self {
        Self {
            ahead: Vec::new(),
            before: Vec::new(),
            after: Vec::new(),
            past: Vec::new(),
        }
    }

    /// Keep `stretch` at `place`.
    pub(crate) fn push(&mut self, stretch: UnreadableContent, place: Place) {
        match place {
            Place::AheadOfHead => self.ahead.push(stretch),
            Place::BeforeContents => self.before.push(stretch),
            Place::AfterContents => self.after.push(stretch),
            Place::PastTail => self.past.push(stretch),
        }
    }

    /// The stretches ahead of the head slots, taken out, in source order.
    /// The caller makes them one run with the head slots they precede.
    pub(crate) fn take_ahead(&mut self) -> Vec<UnreadableContent> {
        let mut ahead = std::mem::take(&mut self.ahead);
        sort_by_start(&mut ahead);
        ahead
    }

    /// Every stretch, in source order, for the carrier's owner to keep
    /// after where the carrier stood: the carrier was refused, so it holds
    /// no items to place them around.
    pub(crate) fn abandon(self) -> Past {
        let mut past: Vec<_> = [self.ahead, self.before, self.after, self.past]
            .into_iter()
            .flatten()
            .collect();
        sort_by_start(&mut past);
        Past(past)
    }

    /// Place the stretches around the carrier's own `items`, in source
    /// order: any still ahead of the head first (a carrier with no head
    /// slots has nothing between them and the contents), then those before
    /// the contents, the items, and those after. The stretches past the tail
    /// are returned for the carrier's owner to keep after the carrier.
    pub(crate) fn around<T>(
        mut self,
        items: Vec<T>,
        wrap: fn(UnreadableContent) -> T,
    ) -> (Vec<T>, Past) {
        let mut past = std::mem::take(&mut self.past);
        sort_by_start(&mut past);
        let past = Past(past);
        if self.ahead.is_empty() && self.before.is_empty() && self.after.is_empty() {
            return (items, past);
        }
        let ahead = self.take_ahead();
        let mut before = self.before;
        sort_by_start(&mut before);
        let mut after = self.after;
        sort_by_start(&mut after);
        let items = ahead
            .into_iter()
            .chain(before)
            .map(wrap)
            .chain(items)
            .chain(after.into_iter().map(wrap))
            .collect();
        (items, past)
    }
}

/// Preserve errors beside the view's selected contents without rebuilding the tree.
pub(crate) fn keep_view_sink<R>(
    walk: &SourceWalk<'_, '_, R>,
    rule: &str,
    layout: &SlotLayout,
    errors: &impl ErrorSink,
) -> DisplacedStretches {
    let mut kept = DisplacedStretches::none();
    for &(child, placement) in walk.children() {
        let node = child.raw_node();
        match placement {
            Placement::Listed(Recovery::Error) => {
                keep_displaced(
                    node,
                    layout.place_of(node.byte_range()),
                    child.source(),
                    errors,
                    &mut kept,
                );
            }
            Placement::Listed(Recovery::Unexpected) => {
                surface_displaced_node(child.language_node(), child.source(), rule, errors);
            }
            Placement::Extra | Placement::Placed { .. } => {}
        }
    }
    kept
}

pub(crate) fn keep_view_beside<R>(
    walk: &SourceWalk<'_, '_, R>,
    rule: &str,
    item: std::ops::Range<usize>,
    errors: &impl ErrorSink,
) -> Flank {
    let mut flank = Flank::none();
    for &(child, placement) in walk.children() {
        let node = child.raw_node();
        match placement {
            Placement::Listed(Recovery::Error) => {
                if let Some(stretch) = unreadable_item(node, child.source(), errors) {
                    if node.end_byte() <= item.start {
                        flank.push_ahead(stretch);
                    } else {
                        flank.push_past(stretch);
                    }
                }
            }
            Placement::Listed(Recovery::Unexpected) => {
                surface_displaced_node(child.language_node(), child.source(), rule, errors);
            }
            Placement::Extra | Placement::Placed { .. } => {}
        }
    }
    flank
}

/// Keep the ERROR `node` at its `place` in `kept`, reported as
/// the main-tier recovery classifier names it.
pub(crate) fn keep_displaced(
    node: Node<'_>,
    place: Place,
    source: &str,
    errors: &impl ErrorSink,
    kept: &mut DisplacedStretches,
) {
    if let Some(stretch) = unreadable_item(node, source, errors) {
        kept.push(stretch, place);
    }
}
