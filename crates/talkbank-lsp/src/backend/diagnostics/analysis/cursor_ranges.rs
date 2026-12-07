//! One immutable revision admits ordered utterance ranges for editor cursors.

use super::DocumentAnalysis;
use talkbank_model::Span;
use talkbank_model::model::{Line, Utterance};

/// A line ordinal always belongs to the model used to build the ranges.
struct UtteranceLine(usize);

struct Entry {
    range: Span,
    line: UtteranceLine,
}

pub(super) struct UtteranceRanges(RangeOrder);

enum RangeOrder {
    Ordered(OrderedRanges),
    SourceOrder,
}

struct OrderedRanges(Box<[Entry]>);

impl OrderedRanges {
    fn admit(entries: impl IntoIterator<Item = Entry>) -> Option<Self> {
        let mut ordered = Vec::<Entry>::new();
        for entry in entries {
            if entry.range.is_empty() {
                continue;
            }
            if ordered
                .last()
                .is_some_and(|last| last.range.end() > entry.range.start())
            {
                return None;
            }
            ordered.push(entry);
        }
        Some(Self(ordered.into_boxed_slice()))
    }

    fn candidates(&self, offset: usize) -> impl Iterator<Item = &Entry> {
        let first = self.0.partition_point(|entry| entry.range.end() < offset);
        self.0[first..]
            .iter()
            .take(2)
            .take_while(move |entry| entry.range.start() <= offset)
    }
}

impl UtteranceRanges {
    fn admit(lines: &[Line]) -> Self {
        let entries = lines.iter().enumerate().filter_map(|(index, line)| {
            let range = utterance_range(line.as_utterance()?)?;
            Some(Entry {
                range,
                line: UtteranceLine(index),
            })
        });
        // Preserve the cursor's source-order precedence when ranges overlap.
        Self(OrderedRanges::admit(entries).map_or(RangeOrder::SourceOrder, RangeOrder::Ordered))
    }

    fn candidates<'a>(
        &self,
        lines: &'a [Line],
        offset: usize,
    ) -> impl Iterator<Item = &'a Utterance> {
        let (nearby, source_order) = match &self.0 {
            RangeOrder::Ordered(entries) => {
                // Keep both entries at a common boundary. Tier selection may
                // prefer an interior hit on the right to an ending on the left.
                let mut nearby = entries
                    .candidates(offset)
                    .filter_map(|entry| lines.get(entry.line.0));
                ([nearby.next(), nearby.next()], &[][..])
            }
            RangeOrder::SourceOrder => ([None, None], lines),
        };
        nearby
            .into_iter()
            .flatten()
            .chain(source_order)
            .filter_map(Line::as_utterance)
    }
}

fn utterance_range(utterance: &Utterance) -> Option<Span> {
    std::iter::once(utterance.main.location)
        .chain(
            utterance
                .dependent_tiers
                .iter()
                .map(|entry| entry.tier.location()),
        )
        .filter_map(|location| location.span())
        .reduce(|left, right| left.merge(right))
}

impl DocumentAnalysis {
    pub(super) fn cursor_candidates(&self, offset: usize) -> impl Iterator<Item = &Utterance> {
        let lines = self.document().lines().as_slice();
        self.cursor_ranges
            .get_or_init(|| UtteranceRanges::admit(lines))
            .candidates(lines, offset)
    }
}

#[cfg(test)]
mod tests {
    use super::{Entry, OrderedRanges, Span, UtteranceLine};

    /// Guards: Candidate selection keeps both touching ranges in source order, leaves gaps empty,
    ///   and withholds binary search when the source ranges overlap or run backwards.
    /// Kind: policy
    /// Not a type: Admission can establish disjoint interiors. The cursor's actual offset still
    ///   decides whether it reaches one interior, two touching endpoints, or neither range.
    /// State: Pure byte ranges express touching and separated intervals without a fabricated AST.
    /// Concurrency: All ranges and observations are local values.
    #[test]
    fn cursor_range_candidates_keep_touching_boundaries_and_skip_gaps() {
        let ranges = OrderedRanges::admit([
            Entry {
                range: Span::new(5, 10),
                line: UtteranceLine(1),
            },
            Entry {
                range: Span::new(10, 15),
                line: UtteranceLine(2),
            },
            Entry {
                range: Span::new(20, 25),
                line: UtteranceLine(4),
            },
        ])
        .expect("disjoint ranges");
        for (offset, expected) in [
            (4, &[][..]),
            (5, &[1][..]),
            (10, &[1, 2][..]),
            (11, &[2][..]),
            (15, &[2][..]),
            (17, &[][..]),
            (20, &[4][..]),
            (26, &[][..]),
        ] {
            let candidates = ranges.candidates(offset).map(|entry| entry.line.0);
            assert!(candidates.eq(expected.iter().copied()), "offset {offset}");
        }
        for second in [Span::new(9, 12), Span::new(1, 3)] {
            let refused = OrderedRanges::admit([
                Entry {
                    range: Span::new(5, 10),
                    line: UtteranceLine(1),
                },
                Entry {
                    range: second,
                    line: UtteranceLine(2),
                },
            ]);
            assert!(
                refused.is_none(),
                "source order cannot be searched: {second:?}"
            );
        }
    }
}
