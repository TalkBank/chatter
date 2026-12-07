#!/usr/bin/env python3
"""Measure checked-in CHAT examples, parser fragments and reference journeys."""

from __future__ import annotations

import argparse
from dataclasses import dataclass
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
from typing import TextIO

from summarize_coverage_regions import IGNORE_FILENAME_REGEX


ROOT = Path(__file__).resolve().parents[1]
ROOT_CASES = (
    (
        "--package", "talkbank-parser-tests", "--test", "integration",
        "--", "example_specification",
    ),
    (
        "--package", "talkbank-parser-re2c", "--test", "integration",
        "--", "--exact",
        "equivalence_tests::equivalence_legal_specification_examples",
        "error_parity::backends_reject_each_invalid_authored_example",
    ),
)
REFERENCE_FILTER = "roundtrip_reference_corpus::roundtrip_reference::"
JOURNEY_CONTROLS = (
    "roundtrip_reference_corpus::strict_linker_conversation_roundtrips",
    "roundtrip_reference_corpus::reference_wor_projection::generated_wor_retains_its_projection_and_inline_timing",
    "transform_corpus::language_contracts::whole_utterance_rewrite_matches_authored_spec_controls",
    "transform_corpus::source_edit_contracts::untouched_lines_are_copied_and_changes_rendered",
)
ALIGNMENT_FILTER = "transform_corpus::alignment_diagnostic_contracts"
DECK_CASES = (
    "every_valid_example_agrees_through_each_public_api",
    "no_error_example_fragment_fails_either_parser",
)

TEST_RESULTS = re.compile(r"^test result: ok\. (\d+) passed;", re.MULTILINE)
DOCUMENT_EXECUTION = re.compile(
    r"^ +Running tests/integration/main\.rs \(([^\r\n]+)\)$", re.MULTILINE,
)


def capture(*command: str) -> str:
    return subprocess.check_output(command, cwd=ROOT, text=True).strip()


def run(
    command: list[str],
    environment: dict[str, str],
    log: TextIO,
    *,
    cwd: Path = ROOT,
) -> None:
    print(f"  {subprocess.list2cmdline(command)}", file=log, flush=True)
    subprocess.run(
        command, cwd=cwd, env=environment, stdout=log,
        stderr=subprocess.STDOUT, check=True,
    )


@dataclass(frozen=True)
class TestRunLog:
    path: Path
    counts: tuple[int, ...]
    document_executables: tuple[Path, ...]

    @classmethod
    def read(cls, path: Path) -> TestRunLog:
        text = path.read_text(encoding="utf-8")
        return cls(
            path, tuple(map(int, TEST_RESULTS.findall(text))),
            tuple(map(Path, DOCUMENT_EXECUTION.findall(text))),
        )

    def require_minimums(self, minimums: tuple[int, ...]) -> None:
        """Cargo can succeed with a test filter that matched nothing."""
        if len(self.counts) != len(minimums) or any(
            actual < required
            for actual, required in zip(self.counts, minimums, strict=True)
        ):
            raise RuntimeError(
                f"{self.path.name}: expected test counts of at least {minimums}, "
                f"found {self.counts}"
            )

    def require_references(self, source_count: int) -> None:
        expected = source_count + len(JOURNEY_CONTROLS)
        if len(self.counts) != 2 or self.counts[0] != expected or self.counts[1] < 1:
            raise RuntimeError(
                f"{self.path.name}: expected {expected} reference journeys and at least "
                f"one alignment contract, found {self.counts}"
            )

    def document_objects(self) -> tuple[CoverageObject, ...]:
        if len(self.document_executables) != len(self.counts):
            raise RuntimeError(
                f"{self.path.name}: expected one executed binary per document suite"
            )
        return tuple(
            CoverageObject.observe(path)
            for path in dict.fromkeys(self.document_executables)
        )


@dataclass(frozen=True)
class SourceSnapshot:
    commit: str
    tree: str
    changed: str
    dirty_digest: str | None

    @classmethod
    def observe(cls, out: Path) -> SourceSnapshot:
        pathspec = ["--", "."]
        if out.is_relative_to(ROOT):
            pathspec.append(f":(exclude){out.relative_to(ROOT).as_posix()}/**")
        changed = capture(
            "git", "status", "--porcelain=v1", "--untracked-files=normal", *pathspec,
        )
        return cls(
            commit=capture("git", "rev-parse", "HEAD"),
            tree=capture("git", "rev-parse", "HEAD^{tree}"),
            changed=changed,
            dirty_digest=cls.digest_changes(pathspec) if changed else None,
        )

    @staticmethod
    def digest_changes(pathspec: list[str]) -> str:
        diff = subprocess.check_output(
            ["git", "diff", "--no-ext-diff", "--no-textconv", "--binary", "HEAD", *pathspec],
            cwd=ROOT,
        )
        digest = hashlib.sha256(hashlib.sha256(diff).digest())
        untracked = subprocess.check_output(
            ["git", "ls-files", "-z", "--others", "--exclude-standard", *pathspec],
            cwd=ROOT,
        )
        for name in untracked.removesuffix(b"\0").split(b"\0") if untracked else ():
            path = ROOT / os.fsdecode(name)
            digest.update(name)
            digest.update(b"\0")
            if path.is_symlink():
                digest.update(b"link")
                digest.update(hashlib.sha256(os.fsencode(os.readlink(path))).digest())
            else:
                digest.update(b"file")
                with path.open("rb") as source:
                    digest.update(hashlib.file_digest(source, "sha256").digest())
        return digest.hexdigest()

    def verify(self, out: Path) -> None:
        if self != self.observe(out):
            raise RuntimeError("the source changed during coverage measurement")


@dataclass(frozen=True)
class DocumentProfiles:
    examples: Path
    with_reference: Path


@dataclass(frozen=True)
class Profiles:
    documents: DocumentProfiles
    fragments: Path


@dataclass(frozen=True)
class CoverageObject:
    path: Path
    sha256: str

    @classmethod
    def observe(cls, path: Path) -> CoverageObject:
        with path.open("rb") as binary:
            return cls(path, hashlib.file_digest(binary, "sha256").hexdigest())


@dataclass(frozen=True)
class CoverageInputs:
    objects: tuple[CoverageObject, ...]
    profiles: tuple[Path, ...]

    @classmethod
    def collect(cls, objects: tuple[CoverageObject, ...], profile_root: Path) -> CoverageInputs:
        profiles = tuple(sorted(profile_root.rglob("*.profraw")))
        if not profiles:
            raise RuntimeError(f"no coverage profiles under {profile_root}")
        return cls(objects, profiles)

    def export(
        self, path: Path, tools: Path, env: dict[str, str], log: TextIO,
        *, sources: tuple[str, ...] = (),
    ) -> None:
        inputs = path.with_suffix(".profiles.txt")
        inputs.write_text("".join(f"{profile}\n" for profile in self.profiles), encoding="utf-8")
        path.with_suffix(".objects.txt").write_text(
            "".join(f"{binary.sha256}  {binary.path}\n" for binary in self.objects),
            encoding="utf-8",
        )
        combined = path.with_suffix(".profdata")
        run(
            [
                str(tools / "llvm-profdata"), "merge", "-sparse", "-o", str(combined),
                f"--input-files={inputs}",
            ],
            env,
            log,
        )
        first, *other = self.objects
        command = [
            str(tools / "llvm-cov"), "export", f"-instr-profile={combined}",
            f"-ignore-filename-regex={IGNORE_FILENAME_REGEX}", str(first.path),
            *(f"-object={binary.path}" for binary in other),
        ]
        if sources:
            command.extend(("-sources", *sources))
        print(f"  {subprocess.list2cmdline(command)}", file=log, flush=True)
        with path.open("x", encoding="utf-8") as output:
            subprocess.run(
                command, cwd=ROOT, env=env, stdout=output, stderr=log, check=True,
            )


def measure_documents(out: Path, env: dict[str, str], tools: Path) -> DocumentProfiles:
    reference_root = ROOT / "corpus/reference"
    source_count = sum(
        path.is_file() and not path.is_symlink()
        for path in reference_root.rglob("*.cha")
    )
    if source_count == 0:
        raise RuntimeError(f"no authored CHAT under {reference_root}")

    target = out / "examples-target"
    env = {
        **env,
        "CARGO_TARGET_DIR": str(target),
        "CARGO_TERM_VERBOSE": "false",
        "CARGO_TERM_COLOR": "never",
    }
    env.pop("CARGO_LLVM_COV_TARGET_DIR", None)
    examples = out / "coverage.json"
    results = out / "run.log"
    with results.open("x", encoding="utf-8") as log:
        for case in ROOT_CASES:
            run(["cargo", "llvm-cov", "--locked", "--no-report", *case], env, log)
        completed = TestRunLog.read(results)
        completed.require_minimums((1, 2))
        example_inputs = CoverageInputs.collect(completed.document_objects(), target)
        example_inputs.export(examples, tools, env, log)

    # Append journey profiles in the same instrumented workspace. The
    # earlier export preserves the specification-only comparison population.
    with_reference = out / "coverage-with-reference.json"
    results = out / "reference.log"
    with results.open("x", encoding="utf-8") as log:
        print(f"Authored reference CHAT inputs: {source_count}", file=log, flush=True)
        for filters in ((REFERENCE_FILTER, *JOURNEY_CONTROLS), (ALIGNMENT_FILTER,)):
            run(
                [
                    "cargo", "llvm-cov", "--locked", "--no-report", "--package",
                    "talkbank-parser-tests", "--test", "integration", "--", *filters,
                ],
                env,
                log,
            )
        completed = TestRunLog.read(results)
        completed.require_references(source_count)
        # References run only the first document suite. The two exports
        # must use the same bytes for every executable they have in common.
        if completed.document_objects() != example_inputs.objects[:1]:
            raise RuntimeError("reference journeys did not reuse the examples test executable")
        CoverageInputs.collect(example_inputs.objects, target).export(with_reference, tools, env, log)
    return DocumentProfiles(examples, with_reference)


def llvm_tools() -> Path:
    compiler = capture("rustc", "-vV")
    host = next(
        line.removeprefix("host: ")
        for line in compiler.splitlines()
        if line.startswith("host: ")
    )
    return Path(capture("rustc", "--print", "sysroot")) / "lib" / "rustlib" / host / "bin"


def deck_artifact(messages: Path) -> Path:
    with messages.open(encoding="utf-8") as data:
        found = [
            Path(event["executable"])
            for text in data
            if (event := json.loads(text)).get("reason") == "compiler-artifact"
            and event.get("target", {}).get("name") == "example_fragments"
            and "test" in event["target"]["kind"]
            and event.get("executable")
        ]
    if len(found) != 1 or not found[0].is_file():
        raise RuntimeError("Cargo did not produce one example_fragments test binary")
    return found[0]


def measure_fragments(out: Path, env: dict[str, str], tools: Path) -> Path:
    export = out / "deck.json"
    profile_dir = out / "fragment-profiles"
    profile_dir.mkdir()
    env = {
        **env,
        "CARGO_TARGET_DIR": str(out / "fragment-target"),
        "RUSTFLAGS": "-C instrument-coverage --cfg=coverage",
        "LLVM_PROFILE_FILE": str(profile_dir / "deck-%p-%m.profraw"),
    }
    messages = out / "deck-build.jsonl"
    results = out / "deck.log"
    with results.open("x", encoding="utf-8") as log:
        with messages.open("x", encoding="utf-8") as build:
            subprocess.run(
                [
                    "cargo", "test", "--locked",
                    "--package", "spec-runtime-tools", "--test", "example_fragments",
                    "--no-run", "--message-format=json",
                ],
                cwd=ROOT, env=env, stdout=build, stderr=log, check=True,
            )
        deck = deck_artifact(messages)
        run([str(deck), "--exact", *DECK_CASES], env, log, cwd=ROOT / "spec/runtime-tools")
        TestRunLog.read(results).require_minimums((len(DECK_CASES),))
        CoverageInputs.collect((CoverageObject.observe(deck),), profile_dir).export(
            export, tools, env, log,
        )
    return export


def summarize(profiles: Profiles, out: Path) -> None:
    for title, inventory, exports in (
        ("summary.txt", "uncovered.tsv", [profiles.documents.examples]),
        (
            "summary-with-deck.txt", "uncovered-with-deck.tsv",
            [profiles.documents.examples, profiles.fragments],
        ),
        (
            "summary-full-authored.txt", "uncovered-full-authored.tsv",
            [profiles.documents.with_reference, profiles.fragments],
        ),
    ):
        with (out / title).open("x", encoding="utf-8") as report:
            subprocess.run(
                [
                    sys.executable, str(ROOT / "scripts/summarize_coverage_regions.py"),
                    *(str(path) for path in exports), str(ROOT),
                    "--scope", str(ROOT / "scripts/coverage-scope.toml"),
                    "--ignore-filename-regex", IGNORE_FILENAME_REGEX,
                    "--uncovered", str(out / inventory),
                ],
                cwd=ROOT, stdout=report, check=True,
            )


def write_receipt(out: Path) -> None:
    files = [
        "identity.txt", "run.log", "reference.log", "deck.log",
        "coverage.json", "coverage-with-reference.json", "deck.json",
        "coverage.objects.txt", "coverage-with-reference.objects.txt", "deck.objects.txt",
        "coverage.profiles.txt", "coverage-with-reference.profiles.txt", "deck.profiles.txt",
        "summary.txt", "summary-with-deck.txt", "summary-full-authored.txt",
        "uncovered.tsv", "uncovered-with-deck.tsv", "uncovered-full-authored.tsv",
        "uncovered.writer-failure.tsv", "uncovered-with-deck.writer-failure.tsv",
        "uncovered-full-authored.writer-failure.tsv",
    ]
    with (out / "SHA256SUMS").open("x", encoding="utf-8") as receipt:
        for name in files:
            with (out / name).open("rb") as artifact:
                digest = hashlib.file_digest(artifact, "sha256").hexdigest()
            receipt.write(f"{digest}  {name}\n")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("report_directory", type=Path)
    out = parser.parse_args().report_directory.resolve()
    try:
        snapshot = SourceSnapshot.observe(out)
        out.mkdir(parents=True, exist_ok=False)
        with (out / "identity.txt").open("x", encoding="utf-8") as log:
            log.write(f"commit: {snapshot.commit}\ntree: {snapshot.tree}\n")
            log.write(f"rustc: {capture('rustc', '--version')}\n")
            log.write(f"cargo-llvm-cov: {capture('cargo', 'llvm-cov', '--version')}\n")
            if snapshot.changed:
                log.write("source: working tree (exploratory)\n")
                log.write(f"working tree changes SHA-256: {snapshot.dirty_digest}\n")
                log.write(f"{snapshot.changed}\n")
            else:
                log.write("source: clean commit\n")
        env = os.environ.copy()
        env.setdefault("CARGO_BUILD_BUILD_DIR", str(out / "build/{workspace-path-hash}"))
        tools = llvm_tools()
        print(f"Measuring authored CHAT in {out}", flush=True)
        profiles = Profiles(
            documents=measure_documents(out, env, tools),
            fragments=measure_fragments(out, env, tools),
        )
        summarize(profiles, out)
        snapshot.verify(out)
        write_receipt(out)
        print("Full authored population (including reference journeys):", flush=True)
        print((out / "summary-full-authored.txt").read_text(encoding="utf-8"), end="")
        return 0
    except (OSError, ValueError, subprocess.CalledProcessError, RuntimeError) as error:
        print(f"coverage measurement failed: {error}. Report directory: {out}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
