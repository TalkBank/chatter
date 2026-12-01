//! Deduplicate the backstop against completed region diagnostics.

use std::collections::HashSet;
use std::sync::{Mutex, PoisonError};

use talkbank_model::{ErrorCode, ErrorSink, ParseError, Span};

use crate::parser::CstNodeId;
use crate::parser::tree_parsing::parser_helpers::error_checking::RecoverySubtree;

/// Retain only the location evidence needed by an admitted recovery pass.
/// Ordinary lowering forwards diagnostics directly.
pub(super) struct RecoveryRecorder<'sink, 'tree, 'source, S> {
    downstream: &'sink S,
    pending: Option<PendingRecovery<'tree, 'source>>,
}

struct PendingRecovery<'tree, 'source> {
    subtree: RecoverySubtree<'tree, 'source>,
    regions: Mutex<RegionFootprint>,
}

impl<'sink, 'tree, 'source, S: ErrorSink> RecoveryRecorder<'sink, 'tree, 'source, S> {
    pub(super) fn new(
        downstream: &'sink S,
        subtree: Option<RecoverySubtree<'tree, 'source>>,
    ) -> Self {
        Self {
            downstream,
            pending: subtree.map(|subtree| PendingRecovery {
                subtree,
                regions: Mutex::new(RegionFootprint::default()),
            }),
        }
    }

    fn record(&self, diagnostic: &ParseError) {
        if let Some(pending) = &self.pending
            && let Some(span) = diagnostic.location.span()
        {
            pending
                .regions
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(span, diagnostic.code);
        }
    }

    /// Consume the region recorder. Backstop findings cannot add evidence
    /// that suppresses later findings of the same pass. Each is reported to
    /// the downstream sink, the parse's `ParseFindings`, which places it on
    /// a line that records the recovery, as it does every reported error.
    ///
    /// `swallowed` are the lines recovery read into the line before them
    /// (`swallowed_lines`); each is reported unless a region diagnostic or
    /// a backstop finding already starts on it, so a line is flagged once
    /// and is flagged where it is. A diagnostic that starts on the line
    /// before and runs into it does not flag it.
    pub(super) fn finish(
        self,
        withheld: impl IntoIterator<Item = CstNodeId>,
        swallowed: Vec<ParseError>,
    ) {
        let Some(PendingRecovery { subtree, regions }) = self.pending else {
            for line in swallowed {
                self.downstream.report(line);
            }
            return;
        };
        let mut footprint = regions.into_inner().unwrap_or_else(PoisonError::into_inner);
        let mut starts = std::mem::take(&mut footprint.starts);
        let coverage = footprint.seal();
        let withheld: HashSet<_> = withheld.into_iter().collect();
        subtree.report_retaining(
            &mut |candidate| {
                let span = candidate.location.span();
                if !span.is_some_and(|span| coverage.covers(span, candidate.code)) {
                    starts.extend(span.map(|span| span.start()));
                    self.downstream.report(candidate);
                }
            },
            &|node| !withheld.contains(&CstNodeId::of(node)),
        );
        for line in swallowed {
            // A diagnostic that starts at the line ending before the line is
            // shown on the line before, so only one starting on the line
            // itself flags it.
            let flagged = line.location.span().is_some_and(|span| {
                starts
                    .iter()
                    .any(|&start| span.start() <= start && start <= span.end())
            });
            if !flagged {
                self.downstream.report(line);
            }
        }
    }
}

impl<S: ErrorSink> ErrorSink for RecoveryRecorder<'_, '_, '_, S> {
    fn report(&self, diagnostic: ParseError) {
        self.record(&diagnostic);
        self.downstream.report(diagnostic);
    }

    fn report_ref(&self, diagnostic: &ParseError) {
        self.record(diagnostic);
        self.downstream.report_ref(diagnostic);
    }
}

/// The recorder forwards to the parse's own sink, so lowering through it
/// is still inside the parse.
impl<S: talkbank_model::FunnelSink> talkbank_model::FunnelSink for RecoveryRecorder<'_, '_, '_, S> {
    fn funnel(&self) -> talkbank_model::ParseFunnel<'_> {
        self.downstream.funnel()
    }
}

/// Region diagnostics contribute an interval or an exact point and code.
#[derive(Default)]
struct RegionFootprint {
    intervals: Vec<Span>,
    points: HashSet<(usize, ErrorCode)>,
    /// Where each region diagnostic begins, to tell whether a line already
    /// carries one of its own.
    starts: Vec<usize>,
}

impl RegionFootprint {
    fn insert(&mut self, span: Span, code: ErrorCode) {
        self.starts.push(span.start());
        if span.is_empty() {
            self.points.insert((span.start(), code));
        } else {
            self.intervals.push(span);
        }
    }

    fn seal(mut self) -> RegionCoverage {
        self.intervals.sort_unstable_by_key(Span::start);
        // Vec passes the later element first. Grow the retained interval
        // in place and discard each overlapping or touching successor.
        self.intervals.dedup_by(|next, previous| {
            if next.start() <= previous.end() {
                *previous = Span::new(previous.start(), previous.end().max(next.end()));
                true
            } else {
                false
            }
        });
        RegionCoverage {
            intervals: self.intervals,
            points: self.points,
        }
    }
}

/// Sorted disjoint half-open intervals plus exact zero-width findings.
struct RegionCoverage {
    intervals: Vec<Span>,
    points: HashSet<(usize, ErrorCode)>,
}

impl RegionCoverage {
    fn covers(&self, span: Span, code: ErrorCode) -> bool {
        let start = span.start();
        let probe = Span::new(start, span.end().max(start.saturating_add(1)));
        let next = self
            .intervals
            .partition_point(|covered| covered.end() <= start);
        self.intervals
            .get(next)
            .is_some_and(|covered| covered.overlaps(probe))
            || self.points.contains(&(start, code))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Guards: The completed footprint preserves half-open overlap, exact same-code insertion
    ///   matching, and saturation at the largest offset for unordered and nested regions.
    /// Kind: contract
    /// Not a type: Only sealing can create sorted disjoint coverage. The interval merge and
    ///   binary search still need to agree with the direct geometric rule over actual probes
    ///   spanning gaps and boundaries. Two codes at a zero-width position must stay distinct.
    /// State: none, both implementations read local byte coordinates.
    /// Concurrency: none, footprints and probes are private to this test.
    #[test]
    fn sealed_coverage_agrees_with_direct_overlap_and_insertion_matching() {
        use ErrorCode::{MissingRequiredElement, UnparsableContent};
        let reported = [
            (Span::new(7, 9), UnparsableContent),
            (Span::new(1, 4), UnparsableContent),
            (Span::new(5, 7), MissingRequiredElement),
            (Span::new(2, 3), MissingRequiredElement),
            (Span::new(9, 9), MissingRequiredElement),
            (Span::new(11, 11), UnparsableContent),
            (Span::new(usize::MAX, usize::MAX), MissingRequiredElement),
        ];
        let mut collecting = RegionFootprint::default();
        for (span, code) in reported {
            collecting.insert(span, code);
        }
        let coverage = collecting.seal();
        for start in (0usize..=12).chain(std::iter::once(usize::MAX)) {
            for end in start..=start.max(12) {
                for code in [UnparsableContent, MissingRequiredElement] {
                    let candidate = Span::new(start, end);
                    let probe = Span::new(start, end.max(start.saturating_add(1)));
                    let direct = reported.iter().any(|&(region, reported_code)| {
                        region.overlaps(probe)
                            || (region.is_empty()
                                && region.start() == start
                                && reported_code == code)
                    });
                    assert_eq!(
                        coverage.covers(candidate, code),
                        direct,
                        "{candidate:?} {code}"
                    );
                }
            }
        }
    }
}
