"""Checks for execution changes distinguished from source and export changes."""

import unittest

from coverage_worklist import Delta, Observations, Region


class CoverageTransitions(unittest.TestCase):
    def test_a_claimed_hit_requires_matching_executed_instrumentation(self) -> None:
        """Guards: only shared regions on unchanged source can gain or lose coverage.
        Kind: measurement
        Not a type: The receipt binds observations to source. Only joining the
          independently emitted ranges tells whether a peer recorded execution,
          left a region uncovered, or did not instrument it at all.
        State: In-memory observations of two exports and a changed-source set.
        Concurrency: Each test owns its input values and reads no shared state.
        """
        stable = "crates/example/src/stable.rs"
        edited = "crates/example/src/edited.rs"
        gain = Region(stable, (1, 1, 1, 2))
        loss = Region(stable, (2, 1, 2, 2))
        removed = Region(stable, (3, 1, 3, 2))
        still_missed = Region(stable, (4, 1, 4, 2))
        moved = Region(edited, gain.span)
        before = Observations(
            frozenset({gain, removed, still_missed, moved}),
            {
                stable: {
                    gain.span: False,
                    loss.span: True,
                    removed.span: False,
                    still_missed.span: False,
                },
                edited: {moved.span: False},
            },
        )
        after = Observations(
            frozenset({loss, still_missed}),
            {
                stable: {gain.span: True, loss.span: False, still_missed.span: False},
                edited: {moved.span: True},
            },
        )

        self.assertEqual(
            Delta.compare(before, after, {edited}), Delta((gain,), (loss,), 1, 1)
        )
