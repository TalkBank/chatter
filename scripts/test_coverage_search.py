"""Tests for attributing and reducing candidate hits with finite observations."""

import unittest

from coverage_search import (
    Admitted,
    Batch,
    Candidate,
    Edit,
    PauseMutation,
    TerminatorMutation,
    TerminatorTarget,
    UtteranceRemoval,
    Witness,
    minimize,
    search,
    variants,
)
from coverage_worklist import Region


class WitnessSearch(unittest.TestCase):
    def test_a_check_refusal_does_not_consume_the_requested_hit(self) -> None:
        """Guards: Bisection continues with the same target after CHECK refuses the first hit.
        Kind: measurement
        Not a type: Only a CHECK-qualified witness owns a claimed hit. Both independently
          generated transcripts can execute the same actual region before this decision.
        State: A finite measurement double supplies one native hit and CHECK judges each case.
        Concurrency: Both doubles are local and have no external readers or writers.
        """
        hit = frozenset({Region("crates/example/src/lib.rs", (1, 1, 1, 2))})
        refuses = Candidate("left", "left mutation")
        qualifies = Candidate("right", "right mutation")

        def measure(batch: tuple[Candidate, ...]) -> Batch:
            return Batch(tuple(Admitted(case, (), ()) for case in batch), hit)

        found = list(
            search(
                measure((refuses, qualifies)),
                hit,
                measure,
                lambda case: case == qualifies,
            )
        )
        self.assertEqual(found, [Witness(Admitted(qualifies, (), ()), hit)])

    def test_minimizing_a_witness_keeps_its_measured_region(self) -> None:
        """Guards: Grouped reduction retains the hit and preserves a header between removed utterances.
        Kind: measurement
        Not a type: Admitted removals own their ranges, but executing the same exact
          target after removing two utterances depends on the resulting transcript.
        State: In-memory source and an oracle returning a hit only for the intended bytes.
        Concurrency: Each test owns its immutable candidate values and observation table.
        """
        hit = frozenset({Region("crates/example/src/lib.rs", (2, 1, 2, 2))})
        begin, first, comment, second, third, end = (
            "@Begin\n",
            "*CHI:\tgo .\n%com:\tfirst\n",
            "@Comment:\tcafé\n",
            "*CHI:\tleave .\n",
            "*CHI:\tstay (2.5) .\n",
            "@End\n",
        )
        prefix = begin + first + comment
        third_start = len((prefix + second).encode())
        original = Candidate(prefix + second + third + end, "retime pause")
        initial = Admitted(
            original,
            (),
            (
                UtteranceRemoval(len(begin), len(begin + first)),
                UtteranceRemoval(len(prefix.encode()), third_start),
                UtteranceRemoval(third_start, third_start + len(third)),
            ),
        )
        expected = begin + comment + third + end

        def measure(batch: tuple[Candidate, ...]) -> Batch:
            (case,) = batch
            return Batch(
                (Admitted(case, (), ()),),
                hit if case.source == expected else frozenset(),
            )

        qualified = minimize(Witness(initial, hit), measure, lambda _: True, 1)
        self.assertEqual(
            (qualified.observed.candidate.source, qualified.hits), (expected, hit)
        )

    def test_variants_use_model_byte_anchors_instead_of_matching_text(self) -> None:
        """Guards: A model edit retimes the selected pause and leaves identical prose alone.
        Kind: boundary
        Not a type: Admitted edit sites are byte ranges. The Python splicer must honor them
          when preceding UTF-8 contains multiple bytes per character and matching spelling.
        State: One in-memory candidate and byte anchors from a finite model observation.
        Concurrency: The candidate and deduplication set have no shared readers or writers.
        """
        prefix = "@Comment:\tcafé (.)\n*CHI:\tgo "
        source = prefix + "(.) .\n"
        start = len(prefix.encode())
        seed = Admitted(
            Candidate(source, "seed"), (Edit(start, start + 3, "(2.5)"),), ()
        )
        self.assertEqual(
            [
                case.source
                for case in variants((seed, seed), {source}, PauseMutation("2.5"))
            ],
            [prefix + "(2.5) .\n"],
        )

    def test_terminator_reductions_keep_the_requested_source_target(self) -> None:
        """Guards: A grouped cut on both sides of the terminator removes only the surrounding utterances.
        Kind: boundary
        Not a type: The claimed marker and removals have admitted byte ranges on one candidate.
          The emitted bytes and rebased marker position depend on the exact ranges
          removed before and after the marker.
        State: In-memory authored shapes with one multibyte prefix and no external effects.
        Concurrency: All text and ranges belong to this test.
        """
        first, second, third, fourth = (
            "*CHI:\tcafé .\n",
            "*CHI:\tgo .\n",
            "*CHI:\tleave .\n",
            "*CHI:\tstay .\n",
        )
        prefix = len(first.encode())
        start = len((first + second[:-2]).encode())
        original = Candidate(first + second + third + fourth, "seed")
        changed = Edit(start, start + 1, "+...").mutate(
            original, TerminatorMutation(("+...",))
        )
        end_of_second = len((first + "*CHI:\tgo +...\n").encode())
        end_of_third = end_of_second + len(third)
        admitted = Admitted(
            changed,
            (),
            (
                UtteranceRemoval(0, prefix),
                UtteranceRemoval(prefix, end_of_second),
                UtteranceRemoval(end_of_second, end_of_third),
                UtteranceRemoval(end_of_third, end_of_third + len(fourth)),
            ),
        )
        retained = next(admitted.reduction_proposals())
        self.assertEqual(retained.source, "*CHI:\tgo +...\n" + fourth)
        self.assertEqual(
            retained.terminator,
            TerminatorTarget(start - prefix, start - prefix + 4, "+..."),
        )
