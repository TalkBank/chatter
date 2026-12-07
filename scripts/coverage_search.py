#!/usr/bin/env python3
"""Find small authored CHAT witnesses for a scoped coverage worklist."""

from __future__ import annotations

import argparse
from collections import deque
from collections.abc import Callable, Iterator
from dataclasses import dataclass
import json
from itertools import islice
import os
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory

from coverage_worklist import DocumentSuite, ROOT, Region, Report, repo_path
from grammar_minima import literal_alternatives
from measure_authored_coverage import (
    CoverageInputs,
    CoverageObject,
    llvm_tools,
)
from summarize_coverage_regions import region_sets


ENTRY = "equivalence_tests::coverage_probe::authored_witness_batch"
SEED_TREES = ("spec/rules/", "spec/notation/", "spec/gallery/", "corpus/reference/")


@dataclass(frozen=True)
class Candidate:
    source: str
    edit: str
    claim: TerminatorTarget | SemanticRefusal | None = None

    @property
    def terminator(self) -> TerminatorTarget | None:
        return self.claim if isinstance(self.claim, TerminatorTarget) else None

    def expectation(self) -> dict:
        if isinstance(self.claim, SemanticRefusal):
            return {
                "expect": "semantic_refusal",
                "code": self.claim.code,
                "line": self.claim.line,
            }
        return {
            "expect": "valid",
            "terminator": self.terminator.wire()
            if self.terminator is not None
            else None,
        }


@dataclass(frozen=True)
class SemanticRefusal:
    code: str
    line: int


@dataclass(frozen=True)
class TerminatorTarget:
    start: int
    end: int
    spelling: str

    def wire(self) -> dict:
        return {
            "range": {"start": self.start, "end": self.end},
            "spelling": self.spelling,
        }


@dataclass(frozen=True)
class PauseMutation:
    duration: str

    @property
    def name(self) -> str:
        return f"retime pause to {self.duration!r}"

    def wire(self) -> dict:
        return {"pause": self.duration}


@dataclass(frozen=True)
class TerminatorMutation:
    spellings: tuple[str, ...]

    @classmethod
    def from_grammar(cls) -> TerminatorMutation:
        spellings: dict[str, None] = {}
        for choice in literal_alternatives("terminator"):
            if choice.literal is None or not choice.literal.text:
                raise ValueError(
                    "each terminator alternative must have a nonempty literal derivation"
                )
            spellings[choice.literal.text] = None
        return cls(tuple(spellings))

    @property
    def name(self) -> str:
        return "replace main-tier terminator"

    def wire(self) -> dict:
        return {"terminators": self.spellings}


type Mutation = PauseMutation | TerminatorMutation


@dataclass(frozen=True)
class Edit:
    start: int
    end: int
    replacement: str

    @classmethod
    def from_wire(cls, wire: dict) -> Edit:
        return cls(wire["range"]["start"], wire["range"]["end"], wire["replacement"])

    def render(
        self, candidate: Candidate, action: str, target: TerminatorTarget | None
    ) -> Candidate:
        source = candidate.source.encode()
        if not 0 <= self.start < self.end <= len(source):
            raise ValueError("a model edit extends outside its source")
        result = source[: self.start] + self.replacement.encode() + source[self.end :]
        return Candidate(
            result.decode(), f"{candidate.edit}; {action} at byte {self.start}", target
        )

    def mutate(self, candidate: Candidate, mutation: Mutation) -> Candidate:
        target = (
            TerminatorTarget(
                self.start,
                self.start + len(self.replacement.encode()),
                self.replacement,
            )
            if isinstance(mutation, TerminatorMutation)
            else None
        )
        return self.render(
            candidate, f"{mutation.name} with {self.replacement!r}", target
        )


@dataclass(frozen=True)
class UtteranceRemoval:
    start: int
    end: int

    @classmethod
    def from_wire(cls, wire: dict) -> UtteranceRemoval:
        if wire["replacement"] != "":
            raise ValueError("an utterance removal must have no replacement")
        return cls(wire["range"]["start"], wire["range"]["end"])


@dataclass(frozen=True)
class Admitted:
    candidate: Candidate
    mutations: tuple[Edit, ...]
    reductions: tuple[UtteranceRemoval, ...]

    def __post_init__(self) -> None:
        source = self.candidate.source.encode()
        previous_end = 0
        for cut in self.reductions:
            if not previous_end <= cut.start < cut.end <= len(source) or any(
                index < len(source) and source[index] & 0b11000000 == 0b10000000
                for index in (cut.start, cut.end)
            ):
                raise ValueError("unordered or invalid utterance removal range")
            previous_end = cut.end

    def reduction_proposals(self) -> Iterator[Candidate]:
        target = self.candidate.terminator
        removable = tuple(
            cut
            for cut in self.reductions
            if target is None or cut.end <= target.start or cut.start >= target.end
        )
        if not removable:
            return
        # Bisect the ordered removal sites. Start with the two halves so a
        # candidate with no protected marker keeps some of its utterances.
        pending: deque[tuple[UtteranceRemoval, ...]] = deque()
        if len(removable) == 1:
            pending.append(removable)
        else:
            middle = (len(removable) + 1) // 2
            pending.extend((removable[:middle], removable[middle:]))
        source = self.candidate.source.encode()
        while pending:
            cuts = pending.popleft()
            if len(cuts) > 1:
                middle = (len(cuts) + 1) // 2
                pending.extend((cuts[:middle], cuts[middle:]))
            parts = []
            cursor = 0
            removed_before = 0
            for cut in cuts:
                parts.append(source[cursor : cut.start])
                cursor = cut.end
                if target is not None and cut.end <= target.start:
                    removed_before += cut.end - cut.start
            parts.append(source[cursor:])
            rebased = (
                TerminatorTarget(
                    target.start - removed_before,
                    target.end - removed_before,
                    target.spelling,
                )
                if target is not None
                else None
            )
            yield Candidate(
                b"".join(parts).decode(),
                f"{self.candidate.edit}; remove {len(cuts)} utterance(s) at byte {cuts[0].start}",
                rebased,
            )


@dataclass(frozen=True)
class Batch:
    admitted: tuple[Admitted, ...]
    hits: frozenset[Region]
    instrumented: frozenset[Region] = frozenset()


@dataclass(frozen=True)
class Witness:
    observed: Admitted
    hits: frozenset[Region]


def variants(
    parents: tuple[Admitted, ...], seen: set[str], mutation: Mutation
) -> Iterator[Candidate]:
    for parent in parents:
        for edit in parent.mutations:
            case = edit.mutate(parent.candidate, mutation)
            if case.source not in seen:
                seen.add(case.source)
                yield case


class NativeProbe:
    def __init__(
        self,
        binary: CoverageObject,
        scratch: Path,
        filename: str,
        mutation: Mutation,
    ):
        self.binary = binary
        self.scratch = scratch
        self.filename = filename
        self.mutation = mutation
        self.runs = 0

    def qualify(self, batch: tuple[Candidate, ...]) -> tuple[Admitted, ...]:
        with TemporaryDirectory(dir=self.scratch) as temp:
            return self._observe(batch, Path(temp))

    def _observe(
        self, batch: tuple[Candidate, ...], folder: Path
    ) -> tuple[Admitted, ...]:
        cases = []
        for index, candidate in enumerate(batch):
            path = folder / str(index) / self.filename
            path.parent.mkdir()
            path.write_bytes(candidate.source.encode())
            cases.append(
                {
                    "path": str(path),
                    **candidate.expectation(),
                }
            )
        manifest = folder / "input.json"
        manifest.write_text(
            json.dumps({"cases": cases, "mutation": self.mutation.wire()}),
            encoding="utf-8",
        )
        results = folder / "result.json"
        env = {
            **os.environ,
            "CHATTER_COVERAGE_BATCH": str(manifest),
            "CHATTER_COVERAGE_RESULTS": str(results),
            "LLVM_PROFILE_FILE": str(folder / "%p.profraw"),
        }
        self.runs += 1
        subprocess.run(
            [self.binary.path, "--ignored", "--exact", ENTRY],
            cwd=ROOT,
            env=env,
            check=True,
            capture_output=True,
            timeout=120,
        )
        if not results.is_file():
            raise ValueError("the test executable has no coverage probe entry")
        outcomes = json.loads(results.read_bytes())
        if not isinstance(outcomes, list) or len(outcomes) != len(batch):
            raise ValueError("the probe did not report one verdict per candidate")
        admitted = []
        for case, outcome in zip(batch, outcomes, strict=True):
            if "Ok" in outcome:
                plan = outcome["Ok"]
                admitted.append(
                    Admitted(
                        case,
                        tuple(Edit.from_wire(edit) for edit in plan["mutations"]),
                        tuple(
                            UtteranceRemoval.from_wire(edit)
                            for edit in plan["reductions"]
                        ),
                    )
                )
            else:
                print(
                    f"Peer contract refused {case.edit}: {outcome['Err'].splitlines()[0]}"
                )
        return tuple(admitted)


class Probe:
    """Measure one receipt-bound native binary with isolated profiles."""

    def __init__(self, native: NativeProbe, scope: frozenset[Region]):
        self.native = native
        self.scope = scope
        self.sources = tuple(
            str(ROOT / name) for name in sorted({gap.file for gap in scope})
        )
        self.tools = llvm_tools()

    def measure(self, batch: tuple[Candidate, ...]) -> Batch:
        with TemporaryDirectory(dir=self.native.scratch) as temp:
            folder = Path(temp)
            admitted = self.native._observe(batch, folder)
            if len(admitted) == len(batch):
                export = folder / "coverage.json"
                with (folder / "llvm.log").open("w", encoding="utf-8") as log:
                    inputs = CoverageInputs.collect((self.native.binary,), folder)
                    inputs.export(
                        export, self.tools, os.environ.copy(), log, sources=self.sources
                    )
                ran = region_sets([json.loads(export.read_bytes())], ROOT)
                observed = {
                    gap: file[gap.span]
                    for gap in self.scope
                    if (file := ran.get(gap.file)) is not None and gap.span in file
                }
                return Batch(
                    admitted,
                    frozenset(gap for gap, hit in observed.items() if hit),
                    frozenset(observed),
                )
        # Refused cases can execute target code. Never use their shared profile
        # to infer a hit from a candidate with an admitted model.
        if not admitted:
            return Batch((), frozenset())
        measured = self.measure(tuple(case.candidate for case in admitted))
        if len(measured.admitted) != len(admitted):
            raise ValueError("peer admission changed on the same candidate bytes")
        return Batch(admitted, measured.hits, measured.instrumented)


type Measure = Callable[[tuple[Candidate, ...]], Batch]
type Check = Callable[[Candidate], bool]


def search(
    batch: Batch,
    wanted: frozenset[Region],
    measure: Measure,
    check: Check,
) -> Iterator[Witness]:
    witnessed: set[Region] = set()

    def visit(group: Batch, wanted: frozenset[Region]) -> Iterator[Witness]:
        new = (group.hits & wanted) - witnessed
        if not new:
            return
        admitted = group.admitted
        if len(admitted) == 1:
            case = admitted[0]
            if check(case.candidate):
                witnessed.update(new)
                yield Witness(case, new)
            return
        mid = len(admitted) // 2
        yield from visit(measure(tuple(case.candidate for case in admitted[:mid])), new)
        if new - witnessed:
            yield from visit(
                measure(tuple(case.candidate for case in admitted[mid:])), new
            )

    if wanted:
        yield from visit(batch, wanted)


def minimize(witness: Witness, measure: Measure, check: Check, limit: int) -> Witness:
    current = witness.observed
    # The iterator holds one round's source. Recreate it only after a successful
    # reduction, and keep the original claimed hits as the acceptance condition.
    options = current.reduction_proposals()
    for _ in range(limit):
        trial = next(options, None)
        if trial is None:
            break
        batch = measure((trial,))
        if batch.admitted and witness.hits <= batch.hits and check(trial):
            current = batch.admitted[0]
            options = current.reduction_proposals()
    return Witness(current, witness.hits)


def clan_accepts(wrapper: Path, filename: str, scratch: Path, case: Candidate) -> bool:
    with TemporaryDirectory(dir=scratch) as temp:
        path = Path(temp) / filename
        path.write_bytes(case.source.encode())
        result = subprocess.run(
            ["bash", wrapper, "check", path],
            stdin=subprocess.DEVNULL,
            capture_output=True,
            text=True,
            check=False,
            timeout=120,
        )
    output = result.stdout
    started = re.search(r"^check \(.+\) is conducting analyses on:$", output, re.M)
    accepted = "ALL FILES CHECKED OUT OK!" in output
    if started and result.returncode == 0 and accepted:
        return True
    refused = '*** File "' in output or "THERE WERE SOME ERROR(S) FOUND" in output
    if started and refused and not accepted:
        codes = sorted(
            set(re.findall(r"\((\d+)\)[ \t]*$", output, re.MULTILINE)), key=int
        )
        print(
            f"CLAN CHECK refused {case.edit} ({', '.join(codes) or 'no numbered diagnostic'})"
        )
        return False
    raise ValueError(f"CLAN wrapper did not produce a verdict: {result.stderr.strip()}")


def clan_wrapper() -> Path:
    name = os.environ.get("CHATTER_CLAN_RUN")
    if not name:
        raise ValueError("set CHATTER_CLAN_RUN to the newest CLAN CHECK wrapper")
    return Path(name).resolve(strict=True)


def authored_seed(commit: str, seed: str) -> Candidate:
    if (
        not repo_path(seed)
        or not seed.startswith(SEED_TREES)
        or not seed.endswith(".cha")
    ):
        raise ValueError("choose an authored spec or reference seed")
    source = subprocess.check_output(
        ["git", "show", f"{commit}:{seed}"], cwd=ROOT
    ).decode()
    return Candidate(source, "authored seed")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("report", type=Path)
    parser.add_argument(
        "seed", help="tracked CHAT path relative to the measured checkout"
    )
    parser.add_argument("out", type=Path, help="new directory for qualified witnesses")
    parser.add_argument("scope", help="repository-relative coverage file or directory")
    operation = parser.add_mutually_exclusive_group(required=True)
    operation.add_argument(
        "--pause", help="new timed pause payload without parentheses"
    )
    operation.add_argument(
        "--terminators",
        action="store_true",
        help="use the grammar's literal terminator alternatives",
    )
    parser.add_argument(
        "--depth", type=int, default=2, help="maximum successive model edits"
    )
    parser.add_argument(
        "--limit", type=int, default=32, help="maximum generated candidates"
    )
    parser.add_argument(
        "--shrink", type=int, default=12, help="maximum shrink attempts per witness"
    )
    args = parser.parse_args()
    scope = args.scope.removesuffix("/")
    if not repo_path(scope) or args.limit < 1 or args.shrink < 0 or args.depth < 1:
        parser.error("provide a valid scope and positive limits")
    try:
        out = args.out.resolve()
        wrapper = clan_wrapper()
        report = Report.read(args.report)
        snapshot = report.bind_checkout(out)
        name = Path(args.seed).name
        source = authored_seed(report.commit, args.seed)
        uncovered = report.observations().in_scope(scope).gaps
        if not uncovered:
            raise ValueError("the chosen scope has no uncovered regions")
        binary = report.document_binary(DocumentSuite.PEER)
        mutation = (
            TerminatorMutation.from_grammar()
            if args.terminators
            else PauseMutation(args.pause)
        )
        out.mkdir(parents=True, exist_ok=False)
        native = NativeProbe(binary, out, name, mutation)
        probe = Probe(native, uncovered)

        def check(case: Candidate) -> bool:
            return clan_accepts(wrapper, name, out, case)

        seed = probe.measure((source,))
        if not seed.admitted:
            raise ValueError(
                "the authored seed must pass the peer model and roundtrip checks"
            )
        remaining = seed.instrumented - seed.hits
        frontier = seed.admitted
        seen = {source.source}
        tried = 0
        witnesses = []
        for _ in range(args.depth):
            if not remaining:
                break
            cases = tuple(
                islice(variants(frontier, seen, mutation), args.limit - tried)
            )
            if not cases:
                break
            tried += len(cases)
            layer = probe.measure(cases)
            frontier = layer.admitted
            for witness in search(layer, remaining, probe.measure, check):
                remaining -= witness.hits
                witnesses.append(minimize(witness, probe.measure, check, args.shrink))
        snapshot.verify(out)
        if CoverageObject.observe(binary.path) != binary:
            raise ValueError("the probe binary changed during the search")
        with (out / "witnesses.tsv").open("x", encoding="utf-8") as receipt:
            print(
                f"# {report.commit}\t{binary.sha256}\t{args.seed}\t{mutation.name}",
                file=receipt,
            )
            print("witness\tfile\tregion\tseed edit", file=receipt)
            for index, witness in enumerate(witnesses, 1):
                path = out / str(index) / name
                path.parent.mkdir()
                path.write_bytes(witness.observed.candidate.source.encode())
                for hit in sorted(witness.hits):
                    print(
                        f"{index}/{name}\t{hit.file}\t{hit.coordinates()}\t{witness.observed.candidate.edit}",
                        file=receipt,
                    )
        print(
            f"{len(seed.hits)} of {len(uncovered)} target regions already reached by the unchanged seed"
        )
        print(
            f"{len(uncovered - seed.instrumented)} target regions have no instrumentation in the seed profile"
        )
        print(
            f"{tried} candidates, {native.runs} native runs, {len(witnesses)} CHECK-qualified "
            f"witnesses, {sum(len(w.hits) for w in witnesses)} observed region hits"
        )
    except (
        OSError,
        ValueError,
        RuntimeError,
        KeyError,
        subprocess.SubprocessError,
    ) as error:
        if isinstance(error, subprocess.CalledProcessError) and error.stderr:
            print(
                error.stderr.decode(errors="replace")
                if isinstance(error.stderr, bytes)
                else error.stderr
            )
        parser.exit(1, f"coverage search: {error}\n")


if __name__ == "__main__":
    main()
