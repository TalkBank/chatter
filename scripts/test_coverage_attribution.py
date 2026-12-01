"""Tests for `coverage_attribution.py`.

Every case here is a mistake the tool actually made against real llvm-cov
output, kept so it cannot make them again. Each one produced a confident wrong
number, and none of them would have been caught by looking at the output: the
tool's self-check against llvm-cov's own per-file summary is what found them,
and these tests are that check applied to a fixture small enough to read.
"""

import io
import hashlib
import json
import unittest
from pathlib import Path

import coverage_attribution as attribution


def export(
    functions: list[attribution.CoverageFunction], files: list[attribution.CoverageFile]
) -> attribution.CoverageExport:
    """One llvm-cov export, in the shape the real one has."""
    return {"data": [{"functions": functions, "files": files}]}


def function(
    name: str, filenames: list[str], regions: list[list[int]]
) -> attribution.CoverageFunction:
    return {"name": name, "filenames": filenames, "regions": regions}


def region(
    line_start: int,
    col_start: int,
    line_end: int,
    col_end: int,
    count: int,
    file_id: int = 0,
) -> list[int]:
    """A region in llvm-cov's own field order.

    `[line_start, col_start, line_end, col_end, execution_count, file_id,
    expanded_file_id, kind]`. The tool read index 5 as the KIND for a while; it
    is the file id, and the kind is index 7.
    """
    return [line_start, col_start, line_end, col_end, count, file_id, 0, 0]


def file_summary(name: str, covered: int, count: int) -> attribution.CoverageFile:
    return {
        "filename": f"/x/chatter/{name}",
        "summary": {"regions": {"covered": covered, "count": count}},
    }


def sources() -> attribution.CoverageSources:
    return attribution.CoverageSources(lambda relative: "")


class ScriptedCoverageFiles:
    """Finite input ownership and explicit outputs; unexpected reads fail."""

    def __init__(self, data: attribution.CoverageExport) -> None:
        self.inputs = {Path("unused.json"): json.dumps(data)}
        self.writes: dict[Path, str] = {}
        root = Path(attribution.__file__).resolve().parent.parent
        self.headers = {
            root / attribution.relative(f["filename"]): ""
            for f in data["data"][0].get("files", [])
        }

    def read_text(self, path: Path) -> str:
        return self.inputs.pop(path)

    def read_bytes(self, path: Path) -> bytes:
        raise AssertionError(f"unexpected byte read: {path}")

    def write_text(self, path: Path, text: str) -> None:
        if path in self.writes:
            raise AssertionError(f"duplicate publication: {path}")
        self.writes[path] = text

    def header(self, path: Path) -> str:
        return self.headers.pop(path)


class MergesInstantiations(unittest.TestCase):
    """A generic function appears once per instantiation, with different hashes.

    Keying rows on a demangled name split `check_id_header` across buckets and
    reported a function llvm-cov says is 160/161 covered as entirely unreached.
    """

    # Test concurrency coverage-attribution-isolation: no shared mutable state; each report owns
    #   inputs, outputs and its observation cache.
    # Test state coverage-attribution-state: in-memory typed exports, source bytes and fresh per-
    #   operation header observations; report cases use a finite CoverageFiles double and StringIO,
    #   with no real files or process globals.
    def test_a_region_covered_by_any_instantiation_is_covered(self) -> None:
        """
        Guards: any covered instantiation covers the shared source region
        Kind: measurement
        Not a type: Validated export shapes and TestSource carry admitted source identity;
          CoverageSources retains each header observation, and CoverageFiles exposes finite
          input/output doubles instead of global patching. Union semantics over LLVM execution
          counters remain a measurement policy.
        State: [coverage-attribution-state]
        Concurrency: [coverage-attribution-isolation]
        """
        regions = [region(10, 1, 10, 20, 0)]
        covered = [region(10, 1, 10, 20, 7)]
        rows, disagreements = attribution.build_rows(
            export(
                [
                    function("_RNvA", ["/x/chatter/crates/c/src/a.rs"], regions),
                    function("_RNvB", ["/x/chatter/crates/c/src/a.rs"], covered),
                ],
                [file_summary("crates/c/src/a.rs", 1, 1)],
            ),
            sources(),
            "crates/c",
        )
        self.assertEqual(disagreements, [])
        self.assertEqual(rows, {}, "one instantiation ran it, so it ran")

    def test_complementary_instantiations_do_not_match_summary_union(self) -> None:
        """
        Guards: source union and LLVM max-instantiation summaries remain distinct
        Kind: measurement
        Not a type: Validated export shapes and TestSource carry admitted source identity;
          CoverageSources retains each header observation, and CoverageFiles exposes finite
          input/output doubles instead of global patching. Complementary counters require two
          mathematically different aggregation rules.
        State: [coverage-attribution-state]
        Concurrency: [coverage-attribution-isolation]
        """
        path = "/x/chatter/crates/c/src/a.rs"
        data = export(
            [
                function(
                    "first", [path], [region(10, 1, 20, 1, 1), region(12, 1, 12, 8, 0)]
                ),
                function(
                    "second", [path], [region(10, 1, 20, 1, 0), region(12, 1, 12, 8, 1)]
                ),
            ],
            [file_summary("crates/c/src/a.rs", 1, 2)],
        )
        rows, disagreements = attribution.build_rows(data, sources(), "crates/c")
        self.assertEqual(disagreements, [])
        self.assertEqual(rows, {})
        every, covered = attribution.region_spans(data, sources(), "crates/c")
        self.assertEqual(len(every), 2)
        self.assertEqual(every, covered)

    def test_non_code_regions_are_not_code_coverage(self) -> None:
        """
        Guards: non-code region kinds do not enter code totals
        Kind: wire
        Not a type: Validated export shapes and TestSource carry admitted source identity;
          CoverageSources retains each header observation, and CoverageFiles exposes finite
          input/output doubles instead of global patching. LLVM wire slot seven defines region kind
          independently of file identity.
        State: [coverage-attribution-state]
        Concurrency: [coverage-attribution-isolation]
        """
        skipped = region(11, 1, 11, 9, 0)
        skipped[7] = 2
        data = export(
            [
                function(
                    "first",
                    ["/x/chatter/crates/c/src/a.rs"],
                    [region(10, 1, 20, 1, 1), skipped],
                )
            ],
            [file_summary("crates/c/src/a.rs", 1, 1)],
        )
        rows, disagreements = attribution.build_rows(data, sources(), "crates/c")
        self.assertEqual((rows, disagreements), ({}, []))
        self.assertEqual(
            len(attribution.region_spans(data, sources(), "crates/c")[0]), 1
        )


class DistinguishesRegionsSharingAStart(unittest.TestCase):
    """`if c { a } else { b }` puts two regions at one start position.

    Merging on the start alone under-counted every file in the validator by one
    to five regions, which the self-check caught and nothing else would have.
    """

    def test_two_regions_at_one_start_are_two_regions(self) -> None:
        """
        Guards: regions with one start and different ends remain distinct
        Kind: measurement
        Not a type: Validated export shapes and TestSource carry admitted source identity;
          CoverageSources retains each header observation, and CoverageFiles exposes finite
          input/output doubles instead of global patching. Runtime region coordinates need full-span
          identity rather than a start-only key.
        State: [coverage-attribution-state]
        Concurrency: [coverage-attribution-isolation]
        """
        rows, disagreements = attribution.build_rows(
            export(
                [
                    function(
                        "_RNvA",
                        ["/x/chatter/crates/c/src/a.rs"],
                        [region(5, 9, 5, 20, 3), region(5, 9, 7, 4, 0)],
                    )
                ],
                [file_summary("crates/c/src/a.rs", 1, 2)],
            ),
            sources(),
            "crates/c",
        )
        self.assertEqual(disagreements, [])
        self.assertEqual(len(rows), 1)
        self.assertEqual(next(iter(rows.values())).total, 2)


class AttributesARegionToItsOwnFile(unittest.TestCase):
    """A macro expansion puts a function's regions in another file.

    Attributing every region to `filenames[0]` moved coverage between files and
    reported 474/506 where llvm-cov said 451/506.
    """

    def test_a_region_in_another_file_is_not_counted_here(self) -> None:
        """
        Guards: macro expansion regions retain their own file attribution
        Kind: wire
        Not a type: Validated export shapes and TestSource carry admitted source identity;
          CoverageSources retains each header observation, and CoverageFiles exposes finite
          input/output doubles instead of global patching. LLVM file-index bytes select the actual
          region owner independently of function file.
        State: [coverage-attribution-state]
        Concurrency: [coverage-attribution-isolation]
        """
        rows, disagreements = attribution.build_rows(
            export(
                [
                    function(
                        "_RNvA",
                        [
                            "/x/chatter/crates/c/src/a.rs",
                            "/x/chatter/crates/other/src/b.rs",
                        ],
                        [region(5, 1, 5, 9, 1), region(9, 1, 9, 9, 0, file_id=1)],
                    )
                ],
                [file_summary("crates/c/src/a.rs", 1, 1)],
            ),
            sources(),
            "crates/c",
        )
        self.assertEqual(disagreements, [], "the second region belongs to another file")
        self.assertEqual(rows, {})


class ReportsItsOwnDisagreement(unittest.TestCase):
    """The self-check is the thing that found every bug above.

    It must fire, or the tool is a confident wrong number generator.
    """

    def test_a_count_llvm_cov_contradicts_is_reported(self) -> None:
        """
        Guards: summary disagreement remains explicit instead of a confident coverage total
        Kind: measurement
        Not a type: Validated export shapes and TestSource carry admitted source identity;
          CoverageSources retains each header observation, and CoverageFiles exposes finite
          input/output doubles instead of global patching. Independent LLVM summary counters can
          contradict reconstructed arithmetic.
        State: [coverage-attribution-state]
        Concurrency: [coverage-attribution-isolation]
        """
        _rows, disagreements = attribution.build_rows(
            export(
                [
                    function(
                        "_RNvA",
                        ["/x/chatter/crates/c/src/a.rs"],
                        [region(5, 1, 5, 9, 1)],
                    )
                ],
                # llvm-cov claims two regions; the functions carry one.
                [file_summary("crates/c/src/a.rs", 1, 2)],
            ),
            sources(),
            "crates/c",
        )
        self.assertEqual(len(disagreements), 1)
        self.assertIn("this tool says 1/1", disagreements[0])
        self.assertIn("llvm-cov says 1/2", disagreements[0])

    def test_excluding_all_rows_cannot_claim_complete_coverage(self) -> None:
        """
        Guards: excluding every disagreeing row refuses a completeness claim and publishes no
          artifact
        Kind: policy
        Not a type: Validated export shapes and TestSource carry admitted source identity;
          CoverageSources retains each header observation, and CoverageFiles exposes finite
          input/output doubles instead of global patching. The excluded-files reporting policy
          remains semantic despite admitted exports.
        State: [coverage-attribution-state]
        Concurrency: [coverage-attribution-isolation]
        """
        data = export([], [file_summary("crates/c/src/a.rs", 1, 2)])
        files = ScriptedCoverageFiles(data)
        output = io.StringIO()
        status = attribution.main(
            ["unused.json", "--scope", "crates/c", "--produced-by", "recorded command"],
            files=files,
            stdout=output,
        )
        self.assertEqual(status, 2)
        self.assertNotIn("all fully covered", output.getvalue())
        self.assertIn("excluded files prevent a completeness claim", output.getvalue())
        self.assertIn("recorded command", output.getvalue())
        self.assertEqual(files.writes, {})

    def test_empty_residual_still_writes_requested_region_artifact(self) -> None:
        """
        Guards: an empty accepted residual still publishes the requested empty artifact
        Kind: policy
        Not a type: Validated export shapes and TestSource carry admitted source identity;
          CoverageSources retains each header observation, and CoverageFiles exposes finite
          input/output doubles instead of global patching. Explicit publication intent must survive
          the no-residual reporting branch.
        State: [coverage-attribution-state]
        Concurrency: [coverage-attribution-isolation]
        """
        files = ScriptedCoverageFiles(
            export([], [file_summary("crates/c/src/a.rs", 0, 0)])
        )
        self.assertEqual(
            attribution.main(
                [
                    "unused.json",
                    "--scope",
                    "crates/c",
                    "--produced-by",
                    "recorded command",
                    "--json",
                    "regions.json",
                ],
                files=files,
                stdout=io.StringIO(),
            ),
            0,
        )
        self.assertEqual(files.writes, {Path("regions.json"): "[]\n"})

    def test_summary_without_functions_is_not_silently_accepted(self) -> None:
        """
        Guards: summary counts without function evidence produce disagreement
        Kind: measurement
        Not a type: Validated export shapes and TestSource carry admitted source identity;
          CoverageSources retains each header observation, and CoverageFiles exposes finite
          input/output doubles instead of global patching. External exports can omit the evidence
          needed to reproduce their summary.
        State: [coverage-attribution-state]
        Concurrency: [coverage-attribution-isolation]
        """
        _, disagreements = attribution.build_rows(
            export([], [file_summary("crates/c/src/a.rs", 1, 2)]), sources(), "crates/c"
        )
        self.assertEqual(len(disagreements), 1)


class ReadsAFunctionPathOutOfAMangledName(unittest.TestCase):
    """Reading segments to the end returns the INSTANTIATION TYPES.

    The first draft reported `ErrorCollector` and `NullErrorSink` as the names
    of the two largest unreached functions in the validator, sending the
    worklist at the sink types rather than at the functions.
    """

    def test_the_generic_arguments_are_not_the_name(self) -> None:
        """
        Guards: generic instantiation arguments do not replace a function name
        Kind: wire
        Not a type: Validated export shapes and TestSource carry admitted source identity;
          CoverageSources retains each header observation, and CoverageFiles exposes finite
          input/output doubles instead of global patching. Actual Rust v0 mangled bytes require
          truncation at the backreference grammar.
        State: [coverage-attribution-state]
        Concurrency: [coverage-attribution-isolation]
        """
        mangled = (
            "_RINvNtNtNtCs44iRkvQ0EKp_14talkbank_model10validation6header"
            "8checkers15check_id_headerINtNtB6_5state13RecordingSinkE"
        )
        self.assertIn("check_id_header", attribution.readable_path(mangled))
        self.assertNotIn("RecordingSink", attribution.readable_path(mangled))


class BranchOutcomes(unittest.TestCase):
    def test_branch_counters_and_file_index_are_independent(self) -> None:
        """
        Guards: branch true/false counters and file index retain independent wire positions
        Kind: wire
        Not a type: Validated export shapes and TestSource carry admitted source identity;
          CoverageSources retains each header observation, and CoverageFiles exposes finite
          input/output doubles instead of global patching. LLVM branch slot layout and union
          arithmetic remain wire semantics.
        State: [coverage-attribution-state]
        Concurrency: [coverage-attribution-isolation]
        """
        data = export(
            [
                {
                    "name": "outside",
                    "filenames": [
                        "/x/chatter/crates/out.rs",
                        "/x/chatter/crates/c/a.rs",
                    ],
                    "branches": [[1, 2, 1, 9, 0, 4, 1, 0, 4]],
                },
                {
                    "name": "inside",
                    "filenames": ["/x/chatter/crates/c/a.rs"],
                    "branches": [
                        [1, 2, 1, 9, 3, 0, 0, 0, 4],
                        [2, 2, 2, 9, 0, 5, 0, 0, 4],
                    ],
                },
            ],
            [file_summary("crates/c/a.rs", 0, 0)],
        )
        self.assertEqual(
            attribution.branch_outcomes(data, sources(), "crates/c"),
            {
                ("crates/c/a.rs", 1, 2, 1, 9): (True, True),
                ("crates/c/a.rs", 2, 2, 2, 9): (False, True),
            },
        )

    def test_filtered_file_functions_are_not_reported_as_measured(self) -> None:
        """
        Guards: unmeasured files cannot enter measured function or branch totals
        Kind: measurement
        Not a type: Validated export shapes and TestSource carry admitted source identity;
          CoverageSources retains each header observation, and CoverageFiles exposes finite
          input/output doubles instead of global patching. Membership derives from independent
          file-summary records rather than function presence.
        State: [coverage-attribution-state]
        Concurrency: [coverage-attribution-isolation]
        """
        data = export(
            [
                {
                    "name": "filtered_test",
                    "filenames": ["/x/chatter/crates/c/tests.rs"],
                    "regions": [region(1, 1, 2, 1, 0)],
                    "branches": [[1, 2, 1, 9, 0, 0, 0, 0, 4]],
                }
            ],
            [],
        )
        self.assertEqual(attribution.branch_outcomes(data, sources(), "crates/c"), {})
        self.assertEqual(attribution.build_rows(data, sources(), "crates/c"), ({}, []))


class SourceIdentity(unittest.TestCase):
    def test_test_ranges_use_byte_columns_and_reject_stale_source(self) -> None:
        """
        Guards: UTF-8 byte coordinates use the exact hashed source and reject drift
        Kind: boundary
        Not a type: Validated export shapes and TestSource carry admitted source identity;
          CoverageSources retains each header observation, and CoverageFiles exposes finite
          input/output doubles instead of global patching. Source digest bytes and half-open column
          calculations remain runtime admission evidence.
        State: [coverage-attribution-state]
        Concurrency: [coverage-attribution-isolation]
        """
        source = "λ\ntest".encode()
        evidence: attribution.RangeEvidence = {
            "source_sha256": hashlib.sha256(source).hexdigest(),
            "test_byte_ranges": [{"start": 3, "end": 7}],
        }
        admitted = attribution.TestSource(source, evidence)
        self.assertFalse(admitted.contains(1, 1))
        self.assertTrue(admitted.contains(2, 1))
        self.assertFalse(admitted.contains(2, 5))
        with self.assertRaisesRegex(ValueError, "stale"):
            attribution.TestSource(source + b" ", evidence)


class ExportAdmission(unittest.TestCase):
    def test_missing_function_identity_and_short_regions_are_refused(self) -> None:
        """
        Guards: missing identity truncated regions and empty export data are rejected
        Kind: boundary
        Not a type: Validated export shapes and TestSource carry admitted source identity;
          CoverageSources retains each header observation, and CoverageFiles exposes finite
          input/output doubles instead of global patching. External JSON bytes must cross Pydantic
          structural admission before report code.
        State: [coverage-attribution-state]
        Concurrency: [coverage-attribution-isolation]
        """
        from pydantic import ValidationError

        for function in (
            {"regions": [[1, 1, 2, 1, 0, 0, 0, 0]]},
            {"name": "truncated", "regions": [[1, 1, 2]]},
        ):
            with self.subTest(function=function), self.assertRaises(ValidationError):
                attribution.EXPORT.validate_json(
                    json.dumps({"data": [{"functions": [function]}]})
                )
        with self.assertRaises(ValidationError):
            attribution.EXPORT.validate_json('{"data": []}')


if __name__ == "__main__":
    unittest.main()
