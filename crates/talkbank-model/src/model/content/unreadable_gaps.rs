//! No byte beside an unreadable stretch is lost.
//!
//! A parser keeps a stretch of a main tier it cannot read as an
//! [`UnreadableContent`] item, and every item it can read as that item.
//! Between the two there can be bytes neither holds: Tree-sitter reads
//! `hel\u{7}lo` as the word `hel` and the stretch `lo`, and the bell between
//! them is in no item, so writing the model back loses it.
//! [`TierContent::close_unreadable_gaps`] gives such bytes to the stretch
//! beside them, once, here, for both parsers, after each has built a main
//! tier: a stretch takes in the non-whitespace bytes between it and its
//! neighbour, and two stretches with nothing but such bytes between them are
//! one stretch. The stretch's text is always the source over its span.
//!
//! What this does NOT do, and why: it never takes in a readable item. A
//! stretch extends to whole whitespace-delimited runs, so
//! that `two@ three .` is kept as one stretch `two@ three` and writes back
//! without the space the writer puts between items (`two @ three`). Doing
//! that turns the word `two` into unreadable bytes, and with it every rule
//! that validates the word: eight authored examples lose their specific
//! codes (E220, E244, E247, E249) to E316. That is a change of verdict, so
//! it waits for a ruling; until then a stretch glued to a word is still
//! written back with a space between them.
//!
//! The closing is safe against a mismatched source: a stretch whose own text
//! is not the source at its span (a fragment parsed with other coordinates)
//! is left as it is, so no text is ever taken from the wrong place.

use super::{
    BracketedContent, BracketedItem, ContainerMut, GroupMut, RetraceContent, TierContent,
    UnreadableContent, UtteranceContent,
};
use crate::model::{EmptyCollection, NonEmptyVec};

/// An item of a main-tier content list, as run joining reads it: where it
/// is, whether it is a stretch, and the list it encloses, if any.
trait RunItem: Sized {
    /// Where the item is, its annotations included.
    fn location(&self) -> crate::Location;
    /// The item, when it is an unreadable stretch.
    fn as_unreadable(&self) -> Option<&UnreadableContent>;
    /// The stretch as an item of this list.
    fn unreadable(stretch: UnreadableContent) -> Self;
    /// What the item encloses, if it is a container.
    fn enclosed_mut(&mut self) -> Option<EnclosedMut<'_>>;
}

/// What a container encloses, by the edit gap closing may make there: a run
/// of items it may widen or split, or the one item a bare retrace scopes
/// over, which only has gaps inside it.
enum EnclosedMut<'a> {
    Run(&'a mut BracketedContent),
    One(&'a mut BracketedItem),
}

/// What a container encloses, whichever kind of container it is.
fn enclosed(container: Option<ContainerMut<'_>>) -> Option<EnclosedMut<'_>> {
    match container? {
        ContainerMut::Group(group) => {
            let (_, _, content) = GroupMut::into_parts(group);
            Some(EnclosedMut::Run(content))
        }
        ContainerMut::Retrace(RetraceContent::Group(content)) => Some(EnclosedMut::Run(content)),
        ContainerMut::Retrace(RetraceContent::Single(item)) => Some(EnclosedMut::One(item)),
    }
}

impl RunItem for UtteranceContent {
    fn location(&self) -> crate::Location {
        self.structure().location()
    }
    fn as_unreadable(&self) -> Option<&UnreadableContent> {
        match self {
            Self::Unreadable(stretch) => Some(stretch),
            Self::Word(_)
            | Self::AnnotatedWord(_)
            | Self::ReplacedWord(_)
            | Self::Event(_)
            | Self::AnnotatedEvent(_)
            | Self::Pause(_)
            | Self::Group(_)
            | Self::AnnotatedGroup(_)
            | Self::AnnotatedQuotation(_)
            | Self::Retrace(_)
            | Self::AnnotatedRetrace(_)
            | Self::PhoGroup(_)
            | Self::SinGroup(_)
            | Self::Quotation(_)
            | Self::Action(_)
            | Self::AnnotatedAction(_)
            | Self::Freecode(_)
            | Self::OrphanAnnotation(_)
            | Self::Separator(_)
            | Self::OverlapPoint(_)
            | Self::InternalBullet(_)
            | Self::LongFeatureBegin(_)
            | Self::LongFeatureEnd(_)
            | Self::UnderlineBegin(_)
            | Self::UnderlineEnd(_)
            | Self::NonvocalBegin(_)
            | Self::NonvocalEnd(_)
            | Self::NonvocalSimple(_)
            | Self::OtherSpokenEvent(_) => None,
        }
    }
    fn unreadable(stretch: UnreadableContent) -> Self {
        Self::Unreadable(stretch)
    }
    fn enclosed_mut(&mut self) -> Option<EnclosedMut<'_>> {
        enclosed(self.container_mut())
    }
}

impl RunItem for BracketedItem {
    fn location(&self) -> crate::Location {
        self.structure().location()
    }
    fn as_unreadable(&self) -> Option<&UnreadableContent> {
        match self {
            Self::Unreadable(stretch) => Some(stretch),
            Self::Word(_)
            | Self::AnnotatedWord(_)
            | Self::ReplacedWord(_)
            | Self::Event(_)
            | Self::AnnotatedEvent(_)
            | Self::Pause(_)
            | Self::Action(_)
            | Self::AnnotatedAction(_)
            | Self::Group(_)
            | Self::AnnotatedGroup(_)
            | Self::Retrace(_)
            | Self::AnnotatedRetrace(_)
            | Self::PhoGroup(_)
            | Self::SinGroup(_)
            | Self::Quotation(_)
            | Self::AnnotatedQuotation(_)
            | Self::Separator(_)
            | Self::OverlapPoint(_)
            | Self::InternalBullet(_)
            | Self::Freecode(_)
            | Self::OrphanAnnotation(_)
            | Self::LongFeatureBegin(_)
            | Self::LongFeatureEnd(_)
            | Self::UnderlineBegin(_)
            | Self::UnderlineEnd(_)
            | Self::NonvocalBegin(_)
            | Self::NonvocalEnd(_)
            | Self::NonvocalSimple(_)
            | Self::OtherSpokenEvent(_) => None,
        }
    }
    fn unreadable(stretch: UnreadableContent) -> Self {
        Self::Unreadable(stretch)
    }
    fn enclosed_mut(&mut self) -> Option<EnclosedMut<'_>> {
        enclosed(self.container_mut())
    }
}

/// Whether `stretch` is the source at its own span: the proof that `source`
/// is in the stretch's coordinates, without which nothing is joined.
fn read_from(stretch: &UnreadableContent, source: &str) -> bool {
    stretch
        .location
        .span()
        .is_some_and(|span| source.get(span.start()..span.end()) == Some(stretch.text()))
}

/// The bytes between `previous` and `next` in `source`, when the two are
/// separate and in order.
fn gap<'s, T: RunItem>(previous: &T, next: &T, source: &'s str) -> Option<(crate::Span, &'s str)> {
    let (before, after) = (previous.location().span()?, next.location().span()?);
    let between = crate::Span::try_new(before.end(), after.start()).ok()?;
    Some((between, source.get(between.start()..between.end())?))
}

/// The stretch over `start..end` of `source`.
fn over(source: &str, start: usize, end: usize) -> Option<UnreadableContent> {
    let span = crate::Span::try_new(start, end).ok()?;
    UnreadableContent::new(span, source.get(start..end)?)
}

/// What closing the gap between `previous` and `next` makes of them: both
/// replaced by one stretch, or one of them, a stretch, widened over the
/// bytes beside it; `None` when nothing changes.
enum Closed {
    /// The two are one stretch.
    One(UnreadableContent),
    /// `previous` is this wider stretch.
    Previous(UnreadableContent),
    /// `next` is this wider stretch.
    Next(UnreadableContent),
    /// Both are stretches, each widened over the bytes on its own side of
    /// the whitespace between them.
    Both(UnreadableContent, UnreadableContent),
}

fn closed<T: RunItem>(previous: &T, next: &T, source: &str) -> Option<Closed> {
    let read = |item: &T| {
        item.as_unreadable()
            .filter(|stretch| read_from(stretch, source))
            .and_then(|stretch| stretch.location.span())
    };
    let (between, bytes) = gap(previous, next, source)?;
    match (read(previous), read(next)) {
        (None, None) => None,
        // Two stretches with nothing but non-whitespace between them.
        (Some(left), Some(right)) if !bytes.chars().any(char::is_whitespace) => {
            over(source, left.start(), right.end()).map(Closed::One)
        }
        // Each stretch takes the non-whitespace bytes on its own side,
        // independently, so a stretch on both sides loses neither run.
        (left, right) => {
            let after = bytes.len() - bytes.trim_start_matches(|c: char| !c.is_whitespace()).len();
            let before = bytes.len() - bytes.trim_end_matches(|c: char| !c.is_whitespace()).len();
            let previous = left
                .filter(|_| after > 0)
                .and_then(|left| over(source, left.start(), between.start() + after));
            let next = right
                .filter(|_| before > 0)
                .and_then(|right| over(source, between.end() - before, right.end()));
            match (previous, next) {
                (Some(previous), Some(next)) => Some(Closed::Both(previous, next)),
                (Some(previous), None) => Some(Closed::Previous(previous)),
                (None, Some(next)) => Some(Closed::Next(next)),
                (None, None) => None,
            }
        }
    }
}

/// Close the gaps beside every stretch of a tier's `items`, in order. A tier
/// may be empty, and an empty tier has no gaps.
fn close_gaps<T: RunItem>(items: Vec<T>, source: &str) -> Vec<T> {
    match NonEmptyVec::try_from(items) {
        Ok(items) => close_gaps_in(items, source).into_vec(),
        Err(EmptyCollection) => Vec::new(),
    }
}

/// Close the gaps inside `item`, if it is a container. A container encloses
/// at least one item, and closing its gaps keeps at least one.
fn close_gaps_inside<T: RunItem>(mut item: T, source: &str) -> T {
    close_gaps_within(&mut item, source);
    item
}

/// [`close_gaps_inside`] in place.
fn close_gaps_within<T: RunItem>(item: &mut T, source: &str) {
    match item.enclosed_mut() {
        Some(EnclosedMut::Run(inner)) => {
            inner.content.rewrite(|items| close_gaps_in(items, source));
        }
        Some(EnclosedMut::One(only)) => close_gaps_within(only, source),
        None => {}
    }
}

/// Close the gaps beside every stretch of a nonempty run, in order, after
/// closing them inside each container first. The first item is always kept
/// (a stretch only widens or splits beside a kept neighbor), so the run stays
/// nonempty by construction.
fn close_gaps_in<T: RunItem>(items: NonEmptyVec<T>, source: &str) -> NonEmptyVec<T> {
    items
        .map(|item| close_gaps_inside(item, source))
        .coalesce(|previous, item| match closed(previous, &item, source) {
            Some(Closed::One(stretch)) => {
                *previous = T::unreadable(stretch);
                None
            }
            Some(Closed::Previous(stretch)) => {
                *previous = T::unreadable(stretch);
                Some(item)
            }
            Some(Closed::Next(stretch)) => Some(T::unreadable(stretch)),
            Some(Closed::Both(widened, stretch)) => {
                *previous = T::unreadable(widened);
                Some(T::unreadable(stretch))
            }
            None => Some(item),
        })
}

impl TierContent {
    /// Give every byte that no item holds, beside an unreadable stretch of
    /// this tier at any depth, to that stretch, reading `source`, the input
    /// the tier was parsed from (see the module documentation). Both parsers
    /// call this once per main tier they build; nothing else needs to.
    pub fn close_unreadable_gaps(&mut self, source: &str) {
        // A gap is closed only beside a stretch; a tier holding none, the
        // common case, is left as it is rather than rebuilt.
        if !self
            .content
            .iter()
            .any(|item| item.structure().holds_unreadable())
        {
            return;
        }
        let items = self.content.take();
        self.content = close_gaps(items, source).into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Span;
    use crate::model::Action;

    /// An item standing at `start..end`; which kind does not matter to joining.
    fn item(start: usize, end: usize) -> UtteranceContent {
        UtteranceContent::Action(Action::new(Span::new(start, end)))
    }

    /// The stretch at `start..end` of `source`.
    fn stretch(source: &str, start: usize, end: usize) -> Option<UtteranceContent> {
        UnreadableContent::new(Span::new(start, end), source.get(start..end)?)
            .map(UtteranceContent::Unreadable)
    }

    /// Each item as `?text` for a stretch, `item` for anything else.
    fn texts(items: &[UtteranceContent]) -> Vec<String> {
        items
            .iter()
            .map(|item| match item.as_unreadable() {
                Some(stretch) => format!("?{}", stretch.text()),
                None => "item".to_owned(),
            })
            .collect()
    }

    /// Guards: a byte between a readable item and a stretch that neither holds (the bell of
    ///   `hel\u{7}lo`) is taken into the stretch, two stretches glued together are one, two
    ///   stretches with whitespace between each take the bytes on their own side (`lo\u{7}
    ///   \u{7}lo` lost its second bell to a one-sided rule until 2026-11-26), and a readable item
    ///   is never taken in, glued or not, so its own rules still judge it; the bell was lost from
    ///   the model until 2026-11-26.
    /// Kind: policy
    /// Not a type: which bytes lie between two spans is a fact about the source; the widened
    ///   stretch is built from the source over its span, so its text cannot disagree with it.
    /// State: none.
    /// Concurrency: none.
    #[test]
    fn an_unheld_byte_goes_to_the_stretch_and_a_readable_item_stays() -> Result<(), &'static str> {
        let source = "two@ hel\u{7}lo [x";
        let items: Option<Vec<_>> = [
            Some(item(0, 3)),
            stretch(source, 3, 4),
            Some(item(5, 8)),
            stretch(source, 9, 11),
            stretch(source, 12, 13),
            stretch(source, 13, 14),
        ]
        .into_iter()
        .collect();
        let closed = close_gaps(items.ok_or("every fixture stretch is non-empty")?, source);
        assert_eq!(
            texts(&closed),
            vec!["item", "?@", "item", "?\u{7}lo", "?[x"]
        );

        let source = "lo\u{7} \u{7}lo";
        let items: Option<Vec<_>> = [stretch(source, 0, 2), stretch(source, 5, 7)]
            .into_iter()
            .collect();
        let closed = close_gaps(items.ok_or("every fixture stretch is non-empty")?, source);
        assert_eq!(texts(&closed), vec!["?lo\u{7}", "?\u{7}lo"]);
        Ok(())
    }

    /// Guards: a stretch whose text is not the source at its span (another coordinate space)
    ///   is never widened, so a stretch's text is never taken from the wrong place.
    /// Kind: policy
    /// Not a type: the coordinate space of a span is not carried by `Span`; the check reads
    ///   the stretch's own text back from the source as the proof.
    /// State: none.
    /// Concurrency: none.
    #[test]
    fn a_stretch_from_other_coordinates_is_left_alone() {
        let items: Vec<_> = [Some(item(0, 3)), stretch("xxxx@", 4, 5)]
            .into_iter()
            .flatten()
            .collect();
        let closed = close_gaps(items, "two##@ three");
        assert_eq!(texts(&closed), vec!["item", "?@"]);
    }
}
