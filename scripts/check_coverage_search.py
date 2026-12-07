#!/usr/bin/env python3
"""Replay a positive witness-search control with a real authored coverage receipt."""

import argparse
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from coverage_search import (
    Candidate,
    NativeProbe,
    PauseMutation,
    Probe,
    clan_accepts,
    minimize,
    search,
    variants,
)
from coverage_worklist import DocumentSuite, ROOT, Region, Report
from measure_authored_coverage import CoverageObject


SEED = "corpus/reference/languages/dan-conversation.cha"
TIMED_PAUSE_PARSER = "crates/talkbank-parser/src/parser/tree_parsing/parser_helpers/node_dispatch/pause.rs"


def replay(report: Report, wrapper: Path) -> None:
    snapshot = report.bind_checkout(report.manifest.directory)
    seed = subprocess.check_output(
        ["git", "show", f"{report.commit}:{SEED}"], cwd=ROOT
    ).decode()
    binary = report.document_binary(DocumentSuite.PEER)
    executed = report.observations().execution_by_file[TIMED_PAUSE_PARSER]
    controls = frozenset(
        Region(TIMED_PAUSE_PARSER, span) for span, ran in executed.items() if ran
    )
    with TemporaryDirectory(dir=report.manifest.directory) as temp:
        scratch = Path(temp)
        name = Path(SEED).name
        mutation = PauseMutation("2:01.25")
        native = NativeProbe(binary, scratch, name, mutation)
        probe = Probe(native, controls)
        unchanged = probe.measure((Candidate(seed, "untimed authored seed"),))
        wanted = controls - unchanged.hits
        cases = tuple(variants(unchanged.admitted, {seed}, mutation))
        if not wanted or len(cases) < 2:
            raise ValueError(
                "the seed must expose multiple edits and leave a timed-pause target"
            )

        def check(case: Candidate) -> bool:
            return clan_accepts(wrapper, name, scratch, case)

        layer = probe.measure(cases)
        witness = next(search(layer, wanted, probe.measure, check), None)
        if witness is None:
            raise ValueError("the control found no CHECK-qualified timed-pause witness")
        search_runs = native.runs
        reduced = minimize(witness, probe.measure, check, 12)
        before = len(witness.observed.candidate.source.splitlines())
        after = len(reduced.observed.candidate.source.splitlines())
        if after >= before:
            raise ValueError(
                "the control did not retain the hit through an utterance removal"
            )
        print(
            f"{len(layer.admitted)} admitted variants, "
            f"{search_runs} native search runs and {native.runs - search_runs} reduction runs"
        )
        print(
            f"CHECK-qualified and reduced from {before} to {after} lines, keeping {len(reduced.hits)} timed-pause regions"
        )
    snapshot.verify(report.manifest.directory)
    if CoverageObject.observe(binary.path) != binary:
        raise ValueError("the probe executable changed during the control")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("report", type=Path)
    args = parser.parse_args()
    try:
        wrapper = Path(os.environ["CHATTER_CLAN_RUN"]).resolve(strict=True)
        replay(Report.read(args.report), wrapper)
    except (
        OSError,
        ValueError,
        RuntimeError,
        KeyError,
        subprocess.SubprocessError,
    ) as error:
        parser.exit(1, f"coverage search control: {error}\n")


if __name__ == "__main__":
    main()
