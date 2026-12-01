#!/usr/bin/env python3
"""Turn an llvm-cov export into an attribution worklist.

The completeness criterion in `book/src/contributing/correctness-architecture.md`
asks for one row per uncovered branch, each carrying a VERDICT from a closed
set, and gates on the verdict rather than on a percentage. A percentage is a
number to be gamed; a verdict is a statement a human made, with a reason, that a
later measurement can contradict.

This is the first half: it produces the rows and the discriminator that sorts
them, so the verdicts can be assigned to something concrete. It does not gate.
The rows locate uncovered regions; they do not enumerate LLVM's independent
true/false branch outcomes. The JSON field is `uncovered_region_starts`
(formerly mislabeled `uncovered_branches`).

USAGE

    cargo +nightly llvm-cov --branch -p <crate> --tests --json --output-path cov.json
    python3 scripts/coverage_attribution.py cov.json --scope crates/talkbank-model/src/validation

WHAT THIS DELIBERATELY DOES NOT PRODUCE

`covered_by` and `witnesses`, the fields the design gives each row for naming
WHICH test reaches a region. A single llvm-cov export cannot answer that: it
merges every test binary into one profile, so a covered region knows it was
reached and not by whom. Deriving those needs one instrumented run per test,
which is a different and far more expensive instrument. Saying so here is
cheaper than letting the next reader conclude the export is lossy.

TWO THINGS THE EXPORT GETS WRONG IF YOU READ IT NAIVELY, both measured

1. GENERIC FUNCTIONS APPEAR ONCE PER INSTANTIATION. `check_id_header` is in the
   export twice, once monomorphized over `RecordingSink` and once over
   `ErrorCollector`, with different mangled hashes and independent region
   counts. Counting rows without merging them double-counts the worklist and
   makes the delete-versus-fixture ratio meaningless, because one instantiation
   can be fully covered while its twin is not. Rows are merged on source
   spans and a region counts as covered when ANY instantiation covered
   it, which is what "this code ran" means. LLVM's file summary instead sums
   the maximum covered-region COUNT per instantiation group; it can be lower
   than this source-position union. The self-check reconstructs that separate
   metric, rather than rejecting complementary coverage as an inconsistency.

2. `--lib` CANNOT SEE THE SPEC SYSTEM. chatter's normative evidence is 436 error
   fixtures, 138 construct tests and 107 reference files, all of which live in
   integration binaries. Under `--lib` the core validation entry points read as
   ZERO covered: `check_id_header`, `check_header` and `validate_alignments` all
   do, measured. And `-p <crate> --tests` is no better in the other direction:
   it reports only that crate's own files, so running the fixture suite that way
   attributes nothing to the validator the fixtures exercise. Neither failure is
   visible in the export, so this tool makes the caller state the command with
   `--produced-by` and records it beside the rows.

AND THE ONE THAT MATTERS MOST, because it moves the number the wrong way

A test that constructs its input still executes the code under it, so raw
coverage cannot prove that a CHAT parse reaches that state. Constructor and
wire-boundary tests remain legitimate evidence of their own contracts. Pass
`--fabrication-floor` with an export from a separately identified test set to
measure its exposure; this identifies an attribution question, not permission
to delete code. Neither crate membership nor lack of a parser dependency
proves that every test in a crate fabricates an unreachable AST.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import sys
from collections.abc import Callable
from dataclasses import dataclass, field
from pathlib import Path
from typing import Annotated, NotRequired, TypedDict, Protocol, TextIO

from pydantic import Field, TypeAdapter


class RegionCounts(TypedDict):
    covered: int
    count: int


class FileSummary(TypedDict):
    regions: RegionCounts


class CoverageFile(TypedDict):
    filename: str
    summary: FileSummary


type CodeRegion = Annotated[list[int], Field(min_length=8, max_length=8)]
type BranchRegion = Annotated[list[int], Field(min_length=9, max_length=9)]


class CoverageFunction(TypedDict):
    name: str
    filenames: NotRequired[list[str]]
    regions: NotRequired[list[CodeRegion]]
    branches: NotRequired[list[BranchRegion]]


class CoverageData(TypedDict):
    functions: NotRequired[list[CoverageFunction]]
    files: NotRequired[list[CoverageFile]]


class CoverageExport(TypedDict):
    data: Annotated[list[CoverageData], Field(min_length=1)]


class ByteRange(TypedDict):
    start: int
    end: int


class RangeEvidence(TypedDict):
    source_sha256: str
    test_byte_ranges: list[ByteRange]


type RegionSpan = tuple[str, int, int, int, int]

EXPORT = TypeAdapter(CoverageExport)
RANGES = TypeAdapter(dict[str, RangeEvidence])

# Committed files that a generator writes. A mutant, an uncovered branch or a
# surviving fabrication in one of these indicts the GENERATOR, not this
# repository, so they are out of scope for every verdict.
#
# Derived from the one property that distinguishes a generated file from a file
# ABOUT generation: the marker appears in its HEADER. A name-based rule cannot
# make that distinction, and the repository's shell predicate does not:
# `generated_*.rs` also matches `generated_views_current.rs`, a
# hand-written test OF the generated traversal.
GENERATED_HEADER_LINES = 8
GENERATED_MARKER = re.compile(r"@generated|DO NOT EDIT|do not edit", re.IGNORECASE)


class CoverageFiles(Protocol):
    """Explicit file effects shared by native execution and deterministic doubles."""

    def read_text(self, path: Path) -> str: ...
    def read_bytes(self, path: Path) -> bytes: ...
    def write_text(self, path: Path, text: str) -> None: ...
    def header(self, path: Path) -> str: ...


class NativeCoverageFiles:
    def read_text(self, path: Path) -> str:
        return path.read_text(encoding="utf-8")

    def read_bytes(self, path: Path) -> bytes:
        return path.read_bytes()

    def write_text(self, path: Path, text: str) -> None:
        path.write_text(text, encoding="utf-8")

    def header(self, path: Path) -> str:
        try:
            with path.open(encoding="utf-8", errors="replace") as handle:
                return "".join(next(handle, "") for _ in range(GENERATED_HEADER_LINES))
        except OSError:
            # Missing/stale source must remain visible, never excluded as generated.
            return ""


class CoverageSources:
    """Retain each generated-source observation once per immutable report run."""

    def __init__(self, header: Callable[[str], str]) -> None:
        self._header = header
        self._generated: dict[str, bool] = {}

    def is_generated(self, relative: str) -> bool:
        if relative not in self._generated:
            self._generated[relative] = bool(
                GENERATED_MARKER.search(self._header(relative))
            )
        return self._generated[relative]


# Rust v0 mangled names are a sequence of length-prefixed identifiers. Full
# demangling needs the whole grammar; the readable PATH is all a worklist needs,
# and it is exactly the length-prefixed run.
_SEGMENT = re.compile(r"(\d+)")


# A v0 symbol for a GENERIC function carries its instantiation types after the
# function path, introduced by a backreference like `B6_`. Reading segments to
# the end of the string therefore returns the type arguments, not the function:
# the first draft of this reported `ErrorCollector` and `NullErrorSink` as the
# names of the two largest unreached functions in the validator, which sent the
# worklist at the sink types instead of at `check_id_header` and
# `ProsodicWord::check`. Truncating at the first backreference is what keeps the
# path.
_BACKREF = re.compile(r"B\d+_")


def readable_path(mangled: str) -> str:
    """The `module::module::function` path inside a v0 mangled symbol.

    Falls back to the raw symbol rather than to a guess: a name this cannot
    parse is still a unique key, and a wrong-but-plausible name in a worklist
    sends someone to the wrong function.
    """
    backref = _BACKREF.search(mangled)
    if backref is not None:
        mangled = mangled[: backref.start()]
    segments: list[str] = []
    index = 0
    while index < len(mangled):
        match = _SEGMENT.search(mangled, index)
        if match is None:
            break
        length = int(match.group(1))
        start = match.end()
        # A leading underscore separates a length from an identifier that would
        # otherwise start with a digit.
        if start < len(mangled) and mangled[start] == "_":
            start += 1
        piece = mangled[start : start + length]
        if piece and re.fullmatch(r"[A-Za-z_][A-Za-z0-9_]*", piece):
            segments.append(piece)
            index = start + length
        else:
            index = match.end()
    # Drop crate-hash noise and leading crate name duplication.
    useful = [s for s in segments if not s.startswith("Cs") and len(s) > 1]
    return "::".join(useful[-3:]) if useful else mangled


@dataclass
class FunctionRow:
    """One function, merged across every instantiation of it."""

    file: str
    path: str
    total: int = 0
    uncovered: int = 0
    # Uncovered code regions, as (line, column), sorted and deduplicated.
    uncovered_region_starts: set[tuple[int, int]] = field(default_factory=set)

    @property
    def ratio(self) -> float:
        """Uncovered over total: 1.0 means nothing in this function ran."""
        return self.uncovered / self.total if self.total else 0.0


# Only CodeRegion contributes to LLVM's region summary. Expansion, skipped,
# gap and branch records are not additional code regions.
REGION_KIND_CODE = 0


def build_rows(
    export: CoverageExport, sources: CoverageSources, scope: str
) -> tuple[dict[tuple[str, int, int], FunctionRow], list[str]]:
    """Merged rows, plus any file where this disagrees with llvm-cov itself.

    # Why this is keyed on SOURCE POSITION and not on the function name

    The export lists a generic function once per instantiation, and twice more
    when the crate is compiled both as a lib-test target and as a dependency, so
    the same source function appears under several mangled symbols with
    DIFFERENT crate hashes. Keying on a demangled name split `check_id_header`
    across buckets and reported it as entirely unreached, while llvm-cov's own
    summary for that file says 160 of 161 regions are covered. The name is a
    display concern; the identity of a region is where it is in the source.

    So coverage is merged over (file, line, column) with "covered" meaning ANY
    instantiation ran it, which is what "this code ran" means, and the result is
    checked independently from LLVM's max-per-instantiation summary. A disagreement is
    returned rather than printed, because a measurement that silently disagrees
    with its own source is the thing this repository keeps finding.
    """
    data = export["data"][0]
    measured_files = {relative(entry["filename"]) for entry in data.get("files", [])}
    # (file, start line/column, end line/column) -> covered by anything
    positions: dict[tuple[str, int, int, int, int], bool] = {}
    # (file, line, col) -> the function span that owns it, for display
    owner: dict[tuple[str, int, int, int, int], tuple[int, int]] = {}
    names: dict[tuple[str, int, int], str] = {}
    # LLVM merges region SUMMARY COUNTS with max, not the set union used by
    # our source-position worklist. Complementary instantiations can therefore
    # cover more distinct positions than LLVM reports. Reconstruct its metric
    # separately before checking it; never discard those functions as corrupt.
    # See llvm/tools/llvm-cov/CoverageSummaryInfo.h, RegionCoverageInfo::merge.
    summaries: dict[tuple[str, int, int], tuple[int, int]] = {}

    for function in data.get("functions", []):
        filenames = [relative(name) for name in function.get("filenames", [])]
        if not filenames or not filenames[0].startswith(scope):
            continue
        file = filenames[0]
        if sources.is_generated(file):
            continue
        regions = [r for r in function.get("regions", []) if r[7] == REGION_KIND_CODE]
        if not regions:
            continue
        by_file: dict[str, list[list[int]]] = {}
        for region in regions:
            region_file = filenames[region[5]]
            by_file.setdefault(region_file, []).append(region)
        for region_file, file_regions in by_file.items():
            first = file_regions[0]
            key = (region_file, first[0], first[1])
            covered = sum(r[4] > 0 for r in file_regions)
            previous = summaries.get(key, (0, 0))
            summaries[key] = (
                max(previous[0], covered),
                max(previous[1], len(file_regions)),
            )
        span = (min(r[0] for r in regions), max(r[2] for r in regions))
        for region in regions:
            # A region names its OWN file by index into `filenames`, because a
            # macro expansion puts a function's regions in the file the macro
            # was defined in. Attributing every region to `filenames[0]` moved
            # coverage from those files into this one and reported 474/506 where
            # llvm-cov said 451/506. The self-check caught it; nothing else
            # would have.
            region_file = filenames[region[5]] if region[5] < len(filenames) else file
            if (
                region_file not in measured_files
                or not region_file.startswith(scope)
                or sources.is_generated(region_file)
            ):
                continue
            # The full span, not the start: `if c { a } else { b }` puts two
            # regions at one start position, and keying on the start merged
            # them. The self-check below is what caught that one.
            at = (region_file, region[0], region[1], region[2], region[3])
            positions[at] = positions.get(at, False) or region[4] > 0
            owner[at] = span
            names.setdefault(
                (region_file, span[0], span[1]), readable_path(function["name"])
            )

    rows: dict[tuple[str, int, int], FunctionRow] = {}
    for at, covered in positions.items():
        file, line, column = at[0], at[1], at[2]
        span = owner[at]
        key = (file, span[0], span[1])
        row = rows.setdefault(
            key, FunctionRow(file=file, path=names.get(key, f"{file}:{span[0]}"))
        )
        row.total += 1
        if not covered:
            row.uncovered += 1
            row.uncovered_region_starts.add((line, column))

    # Self-check against llvm-cov's own arithmetic, per file.
    disagreements: list[str] = []
    mine: dict[str, tuple[int, int]] = {}
    for (file, _line, _column), (covered, count) in summaries.items():
        got, total = mine.get(file, (0, 0))
        mine[file] = (got + covered, total + count)
    for file_entry in data.get("files", []):
        file = relative(file_entry["filename"])
        if not file.startswith(scope) or sources.is_generated(file):
            continue
        theirs = file_entry["summary"]["regions"]
        got, total = mine.get(file, (0, 0))
        if (got, total) != (theirs["covered"], theirs["count"]):
            disagreements.append(
                f"{file}: this tool says {got}/{total}, llvm-cov says "
                f"{theirs['covered']}/{theirs['count']}"
            )

    return {k: v for k, v in rows.items() if v.uncovered}, disagreements


def covered_positions(
    export: CoverageExport,
    sources: CoverageSources,
    scope: str,
    exclude: set[tuple[str, int, int, int, int]] | None = None,
) -> set[tuple[str, int, int, int, int]]:
    """Every (file, line, column) this export covered, within `scope`.

    Positions rather than counts, because the question is WHICH regions a run
    reaches, and two runs reaching different halves of a function report the
    same count.
    """
    covered: set[tuple[str, int, int, int, int]] = set()
    measured_files = {
        relative(entry["filename"]) for entry in export["data"][0].get("files", [])
    }
    for function in export["data"][0].get("functions", []):
        filenames = [relative(name) for name in function.get("filenames", [])]
        if not filenames:
            continue
        for region in function.get("regions", []):
            if region[7] != REGION_KIND_CODE or region[4] <= 0:
                continue
            # The region's OWN file and its FULL span, for the reasons
            # `build_rows` states: `filenames[0]` mis-attributes macro
            # expansions, and a start position alone merges the two arms of an
            # `if`. This function had both bugs after `build_rows` was fixed,
            # and they showed up as a scope reporting 117.5% coverage.
            region_file = (
                filenames[region[5]] if region[5] < len(filenames) else filenames[0]
            )
            if (
                region_file not in measured_files
                or not region_file.startswith(scope)
                or sources.is_generated(region_file)
            ):
                continue
            at = (region_file, region[0], region[1], region[2], region[3])
            if exclude is None or at not in exclude:
                covered.add(at)
    return covered


def region_spans(
    export: CoverageExport, sources: CoverageSources, scope: str
) -> tuple[set[tuple[str, int, int, int, int]], set[tuple[str, int, int, int, int]]]:
    """(every region span in `scope`, the covered subset), from ONE walk.

    Numerator and denominator must come from the same pass. Taking the
    denominator from llvm-cov's per-file summary and the numerator from a walk
    of the functions reported 118.4% coverage for the validator, because a
    region can be expanded into an in-scope file from a function defined
    elsewhere and the two counts do not agree about whose it is.
    """
    every: set[tuple[str, int, int, int, int]] = set()
    covered: set[tuple[str, int, int, int, int]] = set()
    measured_files = {
        relative(entry["filename"]) for entry in export["data"][0].get("files", [])
    }
    for function in export["data"][0].get("functions", []):
        filenames = [relative(name) for name in function.get("filenames", [])]
        if not filenames:
            continue
        for region in function.get("regions", []):
            if region[7] != REGION_KIND_CODE:
                continue
            region_file = (
                filenames[region[5]] if region[5] < len(filenames) else filenames[0]
            )
            if (
                region_file not in measured_files
                or not region_file.startswith(scope)
                or sources.is_generated(region_file)
            ):
                continue
            at = (region_file, region[0], region[1], region[2], region[3])
            every.add(at)
            if region[4] > 0:
                covered.add(at)
    return every, covered


def relative(path: str) -> str:
    marker = "/chatter/"
    index = path.find(marker)
    return path[index + len(marker) :] if index >= 0 else path


def branch_outcomes(
    export: CoverageExport, sources: CoverageSources, scope: str
) -> dict[RegionSpan, tuple[bool, bool]]:
    """Independent true/false outcomes, unioned by complete source span.

    Branch records have two counters, so their file index is 6, not the code
    region's index 5. This is a residual inventory, not LLVM's max-per-group
    summary and not a replacement for the line or region measurements.
    """
    outcomes: dict[tuple[str, int, int, int, int], tuple[bool, bool]] = {}
    measured_files = {
        relative(entry["filename"]) for entry in export["data"][0].get("files", [])
    }
    for function in export["data"][0].get("functions", []):
        filenames = function.get("filenames", [])
        for branch in function.get("branches", []):
            file = relative(filenames[branch[6]])
            if (
                file not in measured_files
                or not file.startswith(scope)
                or sources.is_generated(file)
            ):
                continue
            key = (file, branch[0], branch[1], branch[2], branch[3])
            previous = outcomes.get(key, (False, False))
            outcomes[key] = (previous[0] or branch[4] > 0, previous[1] or branch[5] > 0)
    return outcomes


class TestSource:
    """Explicit test ranges admitted only against the source they describe."""

    def __init__(self, source: bytes, evidence: RangeEvidence) -> None:
        if hashlib.sha256(source).hexdigest() != evidence["source_sha256"]:
            raise ValueError("inline-test range inventory is stale; regenerate it")
        self.line_starts = [0] + [i + 1 for i, byte in enumerate(source) if byte == 10]
        self.ranges = evidence["test_byte_ranges"]
        for span in self.ranges:
            if not 0 <= span["start"] <= span["end"] <= len(source):
                raise ValueError("inline-test range is outside its source")

    def contains(self, line: int, column: int) -> bool:
        offset = self.line_starts[line - 1] + column - 1
        return any(span["start"] <= offset < span["end"] for span in self.ranges)


# An export cannot say how it was produced, and I tried to make it.
#
# The first draft looked for a covered region under a `tests/` path and treated
# its absence as proof of a `--lib` run. Measured: llvm-cov reports no test
# source at all, so a `--tests` export has zero such files too, and the check
# refused every input for the same wrong reason. There is no field in the export
# that distinguishes `--lib` from `--tests`, and inventing one from a heuristic
# is precisely the fabricated measurement this repository keeps finding.
#
# So the caller states it, and the artifact records it. Which run produced a
# number is exactly the provenance an artifact is supposed to carry beside
# itself, and it is the difference between a floor and a figure.
PROVENANCE_HELP = (
    "the exact command that produced the export, recorded in the output. "
    "`--lib` runs cannot see the spec system (436 error fixtures, 138 construct "
    "tests, 107 reference files, all in integration binaries) and `-p <crate>` "
    "runs report only that crate's own files; both produce floors, and a floor "
    "read as a figure turns every verdict into NEEDS_SPEC_EXAMPLE for rules a "
    "fixture already reaches."
)


def main(
    argv: list[str] | None = None,
    *,
    files: CoverageFiles | None = None,
    stdout: TextIO | None = None,
    stderr: TextIO | None = None,
) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("export", type=Path, help="llvm-cov --json output")
    parser.add_argument(
        "--scope",
        default="crates/",
        help="repository-relative path prefix to report on",
    )
    parser.add_argument("--limit", type=int, default=25, help="rows to print")
    parser.add_argument(
        "--produced-by",
        required=True,
        help=PROVENANCE_HELP,
    )
    parser.add_argument(
        "--fabrication-floor",
        type=Path,
        help=(
            "a second export produced by the FABRICATING tests alone, typically "
            "`-p talkbank-model --lib`. Any region covered there and nowhere "
            "else was reached by a hand-built model rather than by parsing "
            "CHAT, which inflates the number while proving nothing."
        ),
    )
    parser.add_argument(
        "--without-fabrication",
        type=Path,
        help=(
            "a third export: the same suite with the fabricating tests excluded "
            "from the RUN but not the REPORT "
            "(`--workspace --tests --exclude-from-test talkbank-model`). Only "
            "with this is the fabrication-only set exact rather than bounded."
        ),
    )
    parser.add_argument("--json", type=Path, help="write the full row set here")
    parser.add_argument(
        "--branches-json", type=Path, help="write uncovered true/false outcomes here"
    )
    parser.add_argument(
        "--test-ranges",
        type=Path,
        help="source-bound inventory from coverage_source_ranges",
    )
    args = parser.parse_args(argv)
    effects = files if files is not None else NativeCoverageFiles()
    stdout = stdout if stdout is not None else sys.stdout
    stderr = stderr if stderr is not None else sys.stderr

    repo_root = Path(__file__).resolve().parent.parent
    sources = CoverageSources(lambda relative: effects.header(repo_root / relative))
    export = EXPORT.validate_json(effects.read_text(args.export), strict=True)
    print(f"Export produced by: {args.produced_by}", file=stdout)

    # "Nothing to report" has two causes and they are opposite verdicts: the
    # scope is fully covered, or the scope is not in this export at all. The
    # first draft of this printed "no uncovered regions" for both and exited 0,
    # which is the vacuity this tool exists to find, in the tool.
    measured = sum(
        1
        for file in export["data"][0].get("files", [])
        if relative(file["filename"]).startswith(args.scope)
    )
    if measured == 0:
        print(
            f"REFUSING: no file under {args.scope} is in this export, so it was\n"
            f"not instrumented and this is not a coverage result about it. An\n"
            f"export produced with `-p <crate>` reports only that crate's own\n"
            f"files, even when its tests exercise half the workspace; use\n"
            f"`--workspace` to attribute the code under test.",
            file=stderr,
        )
        return 2

    fabrication_only: set[RegionSpan] = set()
    if args.fabrication_floor:
        floor = EXPORT.validate_json(
            effects.read_text(args.fabrication_floor), strict=True
        )
        fabricated = covered_positions(floor, sources, args.scope)
        full = covered_positions(export, sources, args.scope)
        # Covered in the fabricating run, and covered in the full run ONLY
        # because the fabricating tests are part of it. The full run is a
        # superset, so the discriminator is what the REST of the suite reaches:
        # anything the fabricating tests reach that nothing else does.
        # WHAT TWO EXPORTS CAN AND CANNOT SAY, because the first draft of this
        # got it wrong in the direction that overstates. The full run INCLUDES
        # the fabricating tests, so `full` is a superset of `fabricated` and no
        # subtraction between them isolates what the fabricating tests alone
        # reach. `|fabricated|` is therefore an UPPER BOUND on the inflation,
        # not the figure.
        #
        # The exact set needs a third export: the same suite with the
        # fabricating tests excluded from the RUN but not from the REPORT, and
        # then it is `fabricated - that`. Pass it as --without-fabrication.
        only_rest = full - fabricated
        print(f"FABRICATION EXPOSURE under {args.scope}:", file=stdout)
        print(f"  {len(full)} region(s) covered by the full suite", file=stdout)
        print(
            f"  {len(fabricated)} of them are reached by the fabricating tests, "
            f"an UPPER BOUND of {100 * len(fabricated) / len(full):.1f}% on how "
            f"much of this coverage could rest on a model no parse produces",
            file=stdout,
        )
        print(
            f"  {len(only_rest)} are reached by the rest of the suite and NOT by "
            f"the selected tests; this alone does not establish parse-backed coverage",
            file=stdout,
        )
        if args.without_fabrication:
            without = covered_positions(
                EXPORT.validate_json(
                    effects.read_text(args.without_fabrication), strict=True
                ),
                sources,
                args.scope,
            )
            fabrication_only = fabricated - without
            print(
                f"  {len(fabrication_only)} are reached ONLY by fabricating "
                f"tests, exactly: {100 * len(fabrication_only) / len(full):.1f}% "
                f"of this scope's covered regions require test-contract attribution",
                file=stdout,
            )
        print(file=stdout)

    rows, disagreements = build_rows(export, sources, args.scope)
    test_sources = None
    if args.test_ranges:
        test_sources = {
            file: TestSource(effects.read_bytes(repo_root / file), evidence)
            for file, evidence in RANGES.validate_json(
                effects.read_text(args.test_ranges), strict=True
            ).items()
        }
        test_starts = sum(
            test_sources[row.file].contains(line, column)
            for row in rows.values()
            for line, column in row.uncovered_region_starts
        )
        total_starts = sum(len(row.uncovered_region_starts) for row in rows.values())
        print(
            f"Uncovered region starts: {test_starts} explicit inline tests; {total_starts - test_starts} production or unclassified",
            file=stdout,
        )
    branches = branch_outcomes(export, sources, args.scope)
    missing_branches = [
        {
            "file": span[0],
            "span": span[1:],
            "outcome": outcome,
            "produced_by": args.produced_by,
            "source_class": (
                "explicit_inline_test"
                if test_sources[span[0]].contains(span[1], span[2])
                else "production_or_unclassified"
            )
            if test_sources is not None
            else "unclassified",
        }
        for span, covered in sorted(branches.items())
        for outcome, reached in zip(("true", "false"), covered)
        if not reached
    ]
    print(
        f"{len(missing_branches)} uncovered true/false outcomes across {len(branches)} source-union branch sites",
        file=stdout,
    )
    if args.branches_json:
        effects.write_text(
            args.branches_json, json.dumps(missing_branches, indent=2) + "\n"
        )
    # THREE BUCKETS, never two. A file this tool and llvm-cov disagree about is
    # neither reported nor silently folded in: it is named and excluded, with
    # its numbers, so a reader can see the size of what is not being claimed.
    # Reporting them anyway would be wrong in an unknown direction; dropping
    # them quietly would be a completeness this method does not have.
    if disagreements:
        excluded = {line.split(":")[0] for line in disagreements}
        rows = {key: row for key, row in rows.items() if row.file not in excluded}
        print(
            f"EXCLUDED, {len(disagreements)} file(s) where this tool's region "
            f"arithmetic disagrees with llvm-cov's own summary. Not reported "
            f"below, and not claimed either way:",
            file=stdout,
        )
        for line in disagreements:
            print(f"  {line}", file=stdout)
        print(file=stdout)

    if not rows:
        if disagreements:
            print(
                "No attributable residual rows; excluded files prevent a completeness claim.",
                file=stdout,
            )
            return 2
        if args.json:
            effects.write_text(args.json, "[]\n")
        print(
            f"{measured} file(s) under {args.scope} measured; no uncovered source-union code regions",
            file=stdout,
        )
        print(
            "This is not a completeness claim for LLVM line, region or branch summaries.",
            file=stdout,
        )
        return 0

    dead = [r for r in rows.values() if r.ratio == 1.0]
    partial = [r for r in rows.values() if r.ratio < 1.0]
    print(
        f"{len(rows)} function(s) with uncovered regions under {args.scope}",
        file=stdout,
    )
    print(
        f"  {len(dead)} entirely unreached (ratio 1.00): delete candidates, or "
        f"nothing in the suite calls them",
        file=stdout,
    )
    print(f"  {len(partial)} partially reached: fixture candidates", file=stdout)
    print(file=stdout)

    print(
        "ENTIRELY UNREACHED, largest first. A function nothing runs is the", file=stdout
    )
    print(
        "cheapest verdict to assign: it is dead code or it is missing a caller.",
        file=stdout,
    )
    for row in sorted(dead, key=lambda r: -r.total)[: args.limit]:
        print(f"  {row.total:5} regions  {row.path:50} {row.file}", file=stdout)

    print(file=stdout)
    print("PARTIALLY REACHED, most uncovered region starts first.", file=stdout)
    print("These are source regions, not LLVM true/false branch outcomes.", file=stdout)
    for row in sorted(partial, key=lambda r: -len(r.uncovered_region_starts))[
        : args.limit
    ]:
        if not row.uncovered_region_starts:
            continue
        where = ", ".join(
            f"{line}:{column}"
            for line, column in sorted(row.uncovered_region_starts)[:4]
        )
        print(
            f"  {len(row.uncovered_region_starts):4} region starts  {row.ratio:4.2f}  {row.path:40} "
            f"{row.file}  at {where}",
            file=stdout,
        )

    if args.json:
        effects.write_text(
            args.json,
            json.dumps(
                [
                    {
                        "file": row.file,
                        "produced_by": args.produced_by,
                        "function": row.path,
                        "function_region_total": row.total,
                        "function_regions_uncovered": row.uncovered,
                        "uncovered_region_starts": sorted(row.uncovered_region_starts),
                        "explicit_inline_test_region_starts": (
                            sorted(
                                (line, column)
                                for line, column in row.uncovered_region_starts
                                if test_sources[row.file].contains(line, column)
                            )
                            if test_sources is not None
                            else None
                        ),
                        "verdict": None,
                    }
                    for row in sorted(rows.values(), key=lambda r: (-r.ratio, -r.total))
                ],
                indent=2,
            )
            + "\n",
        )
        print(f"\nrows written to {args.json}", file=stdout)
    return 2 if disagreements else 0


if __name__ == "__main__":
    sys.exit(main())
