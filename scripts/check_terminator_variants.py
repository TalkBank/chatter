#!/usr/bin/env python3
"""Qualify grammar-derived terminator variants without a coverage build."""

import argparse
from collections import Counter
from itertools import islice
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from coverage_search import (
    NativeProbe,
    TerminatorMutation,
    authored_seed,
    clan_accepts,
    clan_wrapper,
    variants,
)
from coverage_worklist import ROOT
from measure_authored_coverage import CoverageObject, SourceSnapshot


def native_executable() -> CoverageObject:
    output = subprocess.check_output(
        [
            "cargo",
            "test",
            "--locked",
            "--no-run",
            "--package",
            "talkbank-parser-re2c",
            "--test",
            "integration",
            "--message-format=json",
        ],
        cwd=ROOT,
    )
    paths = {
        Path(event["executable"])
        for line in output.splitlines()
        if (event := json.loads(line))["reason"] == "compiler-artifact"
        and event["target"]["name"] == "integration"
        and event.get("executable")
    }
    if len(paths) != 1:
        raise ValueError(
            "Cargo did not produce exactly one integration test executable"
        )
    return CoverageObject.observe(paths.pop())


def qualify(seed: str, scratch: Path, limit: int) -> None:
    wrapper = clan_wrapper()
    snapshot = SourceSnapshot.observe(scratch)
    source = authored_seed(snapshot.commit, seed)
    mutation = TerminatorMutation.from_grammar()
    binary = native_executable()
    name = Path(seed).name
    probe = NativeProbe(binary, scratch, name, mutation)
    admitted = probe.qualify((source,))
    if not admitted:
        raise ValueError(
            "the authored seed did not pass the peer model and roundtrip checks"
        )
    candidates = tuple(islice(variants(admitted, {source.source}, mutation), limit))
    if not candidates:
        raise ValueError("the source has no distinct modeled terminator substitutions")
    observations = probe.qualify(candidates)
    counts: Counter[str] = Counter()
    for item in observations:
        target = item.candidate.terminator
        if target is None:
            raise ValueError(
                "a terminator candidate lost its target before qualification"
            )
        if clan_accepts(wrapper, name, scratch, item.candidate):
            counts[target.spelling] += 1
    snapshot.verify(scratch)
    if CoverageObject.observe(binary.path) != binary:
        raise ValueError("the probe binary changed during qualification")
    print(f"{snapshot.commit} {seed} executable {binary.sha256}")
    if snapshot.changed:
        print(f"Working tree changes SHA-256 {snapshot.dirty_digest}")
    print(
        f"{len(candidates)} proposed, {len(observations)} peer-qualified, {sum(counts.values())} also accepted by CHECK"
    )
    for spelling in mutation.spellings:
        if spelling in counts:
            print(f"{spelling!r}\t{counts[spelling]}")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("seed")
    parser.add_argument(
        "scratch", type=Path, help="existing directory for temporary inputs"
    )
    parser.add_argument("--limit", type=int, default=64)
    args = parser.parse_args()
    if args.limit < 1:
        parser.error("choose a positive variant limit")
    try:
        with TemporaryDirectory(dir=args.scratch.resolve(strict=True)) as tmp:
            qualify(args.seed, Path(tmp), args.limit)
    except (
        OSError,
        KeyError,
        RuntimeError,
        ValueError,
        subprocess.SubprocessError,
    ) as error:
        if isinstance(error, subprocess.CalledProcessError) and error.stdout:
            print(
                error.stdout.decode(errors="replace")
                if isinstance(error.stdout, bytes)
                else error.stdout
            )
        parser.exit(1, f"terminator qualification: {error}\n")


if __name__ == "__main__":
    main()
