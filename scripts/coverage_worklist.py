#!/usr/bin/env python3
"""Rank the gaps in a clean authored coverage receipt and verify coverage changes."""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import subprocess
from collections import defaultdict
from dataclasses import dataclass
from enum import StrEnum
from pathlib import Path

from measure_authored_coverage import CoverageObject, SourceSnapshot, capture
from summarize_coverage_regions import Range, region_sets


ROOT = Path(__file__).resolve().parent.parent
MEASUREMENT_FILES = (
    "scripts/coverage-scope.toml",
    "scripts/measure_authored_coverage.py",
    "scripts/summarize_coverage_regions.py",
)
EXPORTS = ("coverage-with-reference.json", "deck.json")
INVENTORY = "uncovered-full-authored.tsv"
SUMMARY = "summary-full-authored.txt"
OBJECT_ID = re.compile(r"(?:[0-9a-f]{40}|[0-9a-f]{64})")
SUM_LINE = re.compile(r"([0-9a-f]{64})  ([a-zA-Z0-9_.-]+)")
SPAN = re.compile(r"([1-9]\d*):([1-9]\d*)-([1-9]\d*):([1-9]\d*)")


def git(*args: str) -> str:
    return subprocess.check_output(["git", *args], cwd=ROOT).decode("utf-8")


@dataclass(frozen=True, order=True)
class Region:
    file: str
    span: Range

    def coordinates(self) -> str:
        a, b, c, d = self.span
        return f"{a}:{b}-{c}:{d}"

    def __str__(self) -> str:
        return f"{self.file}:{self.coordinates()}"


def repo_path(path: str) -> bool:
    return "\\" not in path and all(
        part not in {"", ".", ".."} for part in path.split("/")
    )


def read_inventory(data: str) -> frozenset[Region]:
    gaps: set[Region] = set()
    for row in data.splitlines():
        path, _, coordinates = row.partition("\t")
        match = SPAN.fullmatch(coordinates)
        if not repo_path(path) or match is None:
            raise ValueError(f"invalid inventory row {row!r}")
        a, b, c, d = (int(group) for group in match.groups())
        gap = Region(path, (a, b, c, d))
        if (a, b) > (c, d) or gap in gaps:
            raise ValueError(f"reversed or duplicate inventory region {gap}")
        gaps.add(gap)
    return frozenset(gaps)


@dataclass(frozen=True)
class Manifest:
    directory: Path
    digests: dict[str, str]

    @classmethod
    def read(cls, directory: Path) -> Manifest:
        digests: dict[str, str] = {}
        for row in (directory / "SHA256SUMS").read_text(encoding="utf-8").splitlines():
            match = SUM_LINE.fullmatch(row)
            if match is None or match[2] in digests:
                raise ValueError(
                    f"invalid or duplicate manifest entry {row!r} in {directory}"
                )
            digests[match[2]] = match[1]
        return cls(directory, digests)

    def verified(self, name: str) -> bytes:
        path = self.directory / name
        if name not in self.digests:
            raise ValueError(f"missing receipt digest for {path}")
        data = path.read_bytes()
        if hashlib.sha256(data).hexdigest() != self.digests[name]:
            raise ValueError(f"digest mismatch for {path}")
        return data


class DocumentSuite(StrEnum):
    REFERENCE = "reference"
    PEER = "peer"

    def package_dir(self) -> Path:
        package = {
            DocumentSuite.REFERENCE: "talkbank-parser-tests",
            DocumentSuite.PEER: "talkbank-parser-re2c",
        }[self]
        return ROOT / "crates" / package


@dataclass(frozen=True)
class Report:
    """The full authored population admitted against its clean Git tree."""

    manifest: Manifest
    commit: str
    toolchain: tuple[str, str]
    language_total: str
    gaps: frozenset[Region]

    @classmethod
    def read(cls, directory: Path) -> Report:
        manifest = Manifest.read(directory)
        identity = dict(
            row.split(": ", 1)
            for row in manifest.verified("identity.txt").decode().splitlines()
            if ": " in row
        )
        commit = identity.get("commit", "")
        if identity.get("source") != "clean commit" or not OBJECT_ID.fullmatch(commit):
            raise ValueError(f"expected a clean commit receipt in {directory}")
        if git("rev-parse", "--verify", f"{commit}^{{commit}}").strip() != commit:
            raise ValueError(f"receipt must name the commit object in {directory}")
        if git("rev-parse", f"{commit}^{{tree}}").strip() != identity.get("tree"):
            raise ValueError(f"receipt tree does not match {commit} in {directory}")
        toolchain = (identity.get("rustc", ""), identity.get("cargo-llvm-cov", ""))
        if not all(toolchain):
            raise ValueError(f"missing receipt toolchain in {directory}")
        gaps = read_inventory(manifest.verified(INVENTORY).decode())
        summary = manifest.verified(SUMMARY).decode()
        total = re.search(
            r"^language less writer failure +\d+ +\d+ +(\d+) +.*$", summary, re.M
        )
        if total is None or int(total[1]) != len(gaps):
            raise ValueError(
                f"language summary and gap inventory disagree in {directory}"
            )
        return cls(manifest, commit, toolchain, total[0], gaps)

    def bind_checkout(self, scratch: Path) -> SourceSnapshot:
        snapshot = SourceSnapshot.observe(scratch)
        compiler = (capture("rustc", "--version"), capture("cargo", "llvm-cov", "--version"))
        if snapshot.changed or snapshot.commit != self.commit or compiler != self.toolchain:
            raise ValueError("measurement requires the same clean checkout and toolchain as the receipt")
        return snapshot

    def document_binary(self, suite: DocumentSuite) -> CoverageObject:
        index = self.manifest.verified("coverage-with-reference.objects.txt").decode().splitlines()
        if len(index) != len(DocumentSuite):
            raise ValueError("expected the two authored document integration executables")
        # The coverage collector records the reference suite first and the peer suite second.
        digest, path = dict(zip(DocumentSuite, index, strict=True))[suite].split("  ", 1)
        binary = CoverageObject.observe(Path(path))
        if binary.sha256 != digest:
            raise ValueError(f"changed document executable: {binary.path}")
        return binary

    def observations(self) -> Observations:
        """Anchor range observations in the union of the exact instrumented exports."""
        regions = region_sets(
            (json.loads(self.manifest.verified(name)) for name in EXPORTS), ROOT
        )
        observed = Observations(self.gaps, regions)
        for gap in self.gaps:
            if observed.execution(gap) is not False:
                raise ValueError(
                    f"inventory gap {gap} is not uncovered in {self.manifest.directory}'s "
                    "exports; use the checkout path where coverage was measured"
                )
        return observed


@dataclass(frozen=True)
class Observations:
    gaps: frozenset[Region]
    execution_by_file: dict[str, dict[Range, bool]]

    def execution(self, region: Region) -> bool | None:
        return self.execution_by_file.get(region.file, {}).get(region.span)

    def in_scope(self, scope: str) -> Observations:
        return Observations(
            frozenset(gap for gap in self.gaps if select(gap.file, scope)),
            self.execution_by_file,
        )


@dataclass(frozen=True)
class Delta:
    hits: tuple[Region, ...]
    losses: tuple[Region, ...]
    changed_source: int
    unmatched: int

    @classmethod
    def compare(
        cls, before: Observations, after: Observations, changed: set[str]
    ) -> Delta:
        hits: list[Region] = []
        losses: list[Region] = []
        changed_source = 0
        unmatched = 0
        for current, other, transitions in (
            (before, after, hits),
            (after, before, losses),
        ):
            for region in current.gaps:
                if region.file in changed:
                    changed_source += 1
                elif region in other.gaps:
                    continue
                elif (executed := other.execution(region)) is None:
                    unmatched += 1
                elif executed:
                    transitions.append(region)
                else:
                    raise ValueError(
                        f"uncovered region missing from peer inventory: {region}"
                    )
        return cls(
            tuple(sorted(hits)), tuple(sorted(losses)), changed_source, unmatched
        )


def select(file: str, prefix: str) -> bool:
    return not prefix or file == prefix or file.startswith(prefix + "/")


def print_worklist(gaps: list[Region], limit: int) -> None:
    grouped: dict[str, list[Region]] = defaultdict(list)
    for gap in gaps:
        grouped[gap.file].append(gap)
    ranked = sorted(grouped.values(), key=lambda group: (-len(group), group[0].file))
    print(f"{sum(map(len, ranked))} uncovered regions in {len(ranked)} files in scope")
    print("count\tfirst uncovered span")
    for group in ranked[:limit]:
        print(f"{len(group)}\t{min(group)}")


def print_comparison(before: Report, after: Report, scope: str, limit: int) -> None:
    cmd = (
        "diff",
        "--name-only",
        "--no-renames",
        "-z",
        before.commit,
        after.commit,
        "--",
    )
    changed = set(git(*cmd).split("\0"))
    if before.toolchain != after.toolchain or changed.intersection(MEASUREMENT_FILES):
        raise ValueError(
            "comparison requires the same coverage tooling and measurement scope"
        )
    first = before.observations().in_scope(scope)
    second = after.observations().in_scope(scope)
    delta = Delta.compare(first, second, changed)
    print(
        f"{len(delta.hits)} newly covered regions, {len(delta.losses)} regressions in scope"
    )
    print(
        f"{delta.changed_source} gap records in changed files and "
        f"{delta.unmatched} unmatched gap records were incomparable"
    )
    for label, regions in (("hit", delta.hits), ("loss", delta.losses)):
        for region in regions[:limit]:
            print(f"{label}\t{region}")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "report", type=Path, help="directory from just coverage-authored"
    )
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--before", type=Path, help="compare with this earlier report")
    mode.add_argument(
        "--targets", action="store_true", help="emit scoped probe targets as TSV"
    )
    parser.add_argument(
        "--scope", default="", help="repository-relative file or directory"
    )
    parser.add_argument("--limit", type=int, default=20, help="maximum rows per list")
    args = parser.parse_args()
    scope = args.scope.removesuffix("/")
    if (args.scope and not repo_path(scope)) or args.limit < 1:
        parser.error("use a repository-relative scope and a positive limit")
    try:
        after = Report.read(args.report)
        if args.before is not None:
            before = Report.read(args.before)
            print(f"Before {before.commit} full authored {before.language_total}")
            print(f"After  {after.commit} full authored {after.language_total}")
            print_comparison(before, after, scope, args.limit)
        else:
            gaps = [gap for gap in after.gaps if select(gap.file, scope)]
            if args.targets:
                for gap in sorted(gaps):
                    print(f"{gap.file}\t{gap.coordinates()}")
            else:
                print(f"{after.commit} full authored {after.language_total}")
                print_worklist(gaps, args.limit)
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        parser.exit(1, f"coverage worklist: {error}\n")


if __name__ == "__main__":
    main()
