#!/usr/bin/env python3
"""Attribute authored coverage gaps to one exact test in the recorded executable."""

import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

from coverage_worklist import DocumentSuite, ROOT, Report, repo_path
from measure_authored_coverage import CoverageInputs, CoverageObject, TestRunLog, llvm_tools, run
from summarize_coverage_regions import region_sets


def measure(report: Report, scratch: Path, suite: DocumentSuite, test: str, scope: str) -> None:
    snapshot = report.bind_checkout(scratch)
    binary = report.document_binary(suite)
    targets = report.observations().in_scope(scope).gaps
    if not targets:
        raise ValueError("the scoped baseline has no uncovered language regions")
    sources = tuple(str(ROOT / path) for path in sorted({gap.file for gap in targets}))
    with TemporaryDirectory(dir=scratch) as temp:
        folder = Path(temp)
        env = {**os.environ, "LLVM_PROFILE_FILE": str(folder / "%p.profraw")}
        log_path = folder / "test.log"
        try:
            with log_path.open("x", encoding="utf-8") as log:
                run([str(binary.path), "--exact", test], env, log, cwd=suite.package_dir())
        except subprocess.CalledProcessError as error:
            raise ValueError(log_path.read_text(encoding="utf-8")[-4000:]) from error
        if (counts := TestRunLog.read(log_path).counts) != (1,):
            raise ValueError(f"expected exactly one passing test, got runs {counts}")
        export = folder / "coverage.json"
        with (folder / "llvm.log").open("x", encoding="utf-8") as log:
            CoverageInputs.collect((binary,), folder).export(
                export, llvm_tools(), env, log, sources=sources
            )
        execution = region_sets([json.loads(export.read_bytes())], ROOT)

    observed = {
        gap: file[gap.span]
        for gap in targets
        if (file := execution.get(gap.file)) is not None and gap.span in file
    }
    snapshot.verify(scratch)
    if CoverageObject.observe(binary.path) != binary:
        raise ValueError(f"document executable changed during measurement: {binary.path}")

    hits = sorted(gap for gap, ran in observed.items() if ran)
    print(f"# {report.commit}\t{binary.sha256}\t{suite}\t{test}\t{scope}")
    print(
        f"# {len(hits)} reached, {len(observed) - len(hits)} observed but missed, "
        f"{len(targets) - len(observed)} without matching instrumentation, {len(targets)} targets"
    )
    print("file\tregion")
    for hit in hits:
        print(f"{hit.file}\t{hit.coordinates()}")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("report", type=Path, help="full authored coverage receipt")
    parser.add_argument("scratch", type=Path, help="existing directory for disposable profiles")
    parser.add_argument("scope", help="repository-relative file or directory containing targets")
    parser.add_argument("suite", type=DocumentSuite, choices=tuple(DocumentSuite))
    parser.add_argument("test", help="exact, non-ignored Rust test in the selected suite")
    args = parser.parse_args()
    scope = args.scope.removesuffix("/")
    if not repo_path(scope) or not args.test or any(char.isspace() for char in args.test):
        parser.error("provide a repository-relative scope and one exact test name")
    try:
        report = Report.read(args.report)
        measure(report, args.scratch.resolve(), args.suite, args.test, scope)
        return 0
    except (OSError, ValueError, RuntimeError, subprocess.CalledProcessError) as error:
        print(f"could not measure {args.test}: {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
