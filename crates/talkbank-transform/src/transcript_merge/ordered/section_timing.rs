//! Section chronology from the observed neighboring utterances.

use super::{OrderBounds, Precedence};

/// Timed ordering may use only a forward bracket. Reversed observations
/// retain their actual endpoints for reports and the separate source-order policy.
#[derive(Clone, Copy)]
pub(super) struct SectionTiming(Bracket);

#[derive(Clone, Copy)]
enum Bracket {
    Forward(OrderBounds),
    Reversed { previous_end: u64, next_start: u64 },
}

impl SectionTiming {
    pub(super) fn admit(previous_end: Option<u64>, next_start: Option<u64>) -> Self {
        let bracket = match (previous_end, next_start) {
            (Some(previous_end), Some(next_start)) if previous_end > next_start => {
                Bracket::Reversed {
                    previous_end,
                    next_start,
                }
            }
            _ => Bracket::Forward(OrderBounds {
                lower: previous_end,
                upper: next_start,
            }),
        };
        Self(bracket)
    }

    pub(super) fn observed_bounds(&self) -> OrderBounds {
        match &self.0 {
            Bracket::Forward(bounds) => OrderBounds {
                lower: bounds.lower,
                upper: bounds.upper,
            },
            Bracket::Reversed {
                previous_end,
                next_start,
            } => OrderBounds {
                lower: Some(*previous_end),
                upper: Some(*next_start),
            },
        }
    }

    pub(super) fn precedes_start(&self, start: Option<u64>) -> Option<Precedence> {
        let (Bracket::Forward(bounds), Some(start)) = (&self.0, start) else {
            return None;
        };
        if bounds.upper.is_some_and(|next| start >= next) {
            Some(Precedence::Before)
        } else if bounds.lower.is_some_and(|previous| start < previous) {
            Some(Precedence::After)
        } else {
            None
        }
    }

    /// Exactly one direction must be supported by the two section brackets.
    pub(super) fn unique_precedence(&self, other: &Self) -> Option<Precedence> {
        let (Bracket::Forward(left), Bracket::Forward(right)) = (&self.0, &other.0) else {
            return None;
        };
        let mut proven = [
            (left.upper.zip(right.lower), Precedence::Before),
            (right.upper.zip(left.lower), Precedence::After),
        ]
        .into_iter()
        .filter_map(|(endpoints, direction)| {
            let (end, start) = endpoints?;
            (end <= start).then_some(direction)
        });
        // A shared instant can support both directions. The tie policy for
        // utterances does not order section headers.
        let direction = proven.next()?;
        proven.next().is_none().then_some(direction)
    }
}

#[cfg(test)]
mod section_order_tests {
    use super::*;

    /// Guards: Timed section ordering accepts only a uniquely supported direction,
    ///   including when only one endpoint of each section is available.
    /// Kind: policy
    /// Not a type: Each admitted bracket has an independently observed pair of endpoints.
    ///   Relative order still depends on whether the timestamps separate, overlap or coincide.
    /// State: In-memory timestamp pairs with no parser, files or clock.
    /// Concurrency: All brackets belong to the test.
    #[test]
    fn section_order_requires_one_direction_not_two() {
        let boundary = |previous, next| SectionTiming::admit(Some(previous), Some(next));
        let earlier = boundary(50, 50);
        let later = boundary(100, 100);
        assert!(matches!(
            earlier.unique_precedence(&later),
            Some(Precedence::Before)
        ));
        assert!(matches!(
            later.unique_precedence(&earlier),
            Some(Precedence::After)
        ));
        assert!(later.unique_precedence(&boundary(100, 100)).is_none());
        assert!(boundary(40, 120).unique_precedence(&later).is_none());
        assert!(boundary(120, 80).unique_precedence(&later).is_none());
        let ends_at_50 = SectionTiming::admit(None, Some(50));
        let begins_at_50 = SectionTiming::admit(Some(50), None);
        assert!(matches!(
            ends_at_50.unique_precedence(&begins_at_50),
            Some(Precedence::Before)
        ));
        assert!(ends_at_50.unique_precedence(&ends_at_50).is_none());
    }
}
