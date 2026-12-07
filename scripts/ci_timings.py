#!/usr/bin/env python3
"""Read GitHub Actions timing receipts without running or downloading a build."""

from __future__ import annotations

import argparse
from collections import defaultdict
from dataclasses import dataclass
from datetime import datetime
import json
import re
from statistics import median
import subprocess
from typing import Any


FIELDS = "attempt,conclusion,databaseId,event,headBranch,headSha,jobs,startedAt,status,url,workflowDatabaseId,workflowName"


@dataclass(frozen=True)
class RunRef:
    id: int
    attempt: int

    @classmethod
    def parse(cls, text: str) -> RunRef:
        match = re.fullmatch(r"([1-9][0-9]*)(?:/([1-9][0-9]*))?", text)
        if match is None:
            raise argparse.ArgumentTypeError("use a run ID or run-id/attempt")
        return cls(int(match[1]), int(match[2] or 1))


@dataclass(frozen=True)
class Finished:
    start: datetime
    end: datetime

    def __post_init__(self) -> None:
        if (
            self.start.utcoffset() is None
            or self.end.utcoffset() is None
            or self.end < self.start
        ):
            raise ValueError("timing requires ordered, timezone-aware timestamps")

    @classmethod
    def read(cls, row: dict[str, Any]) -> Finished:
        return cls(
            datetime.fromisoformat(row["startedAt"]),
            datetime.fromisoformat(row["completedAt"]),
        )

    @property
    def seconds(self) -> int:
        return round((self.end - self.start).total_seconds())


@dataclass(frozen=True)
class Step:
    number: int
    name: str
    elapsed: Finished


@dataclass(frozen=True)
class Job:
    name: str
    elapsed: Finished
    conclusion: str
    successful_steps: tuple[Step, ...]

    @classmethod
    def read(cls, wire: dict[str, Any]) -> Job:
        return cls(
            wire["name"],
            Finished.read(wire),
            wire["conclusion"],
            tuple(
                Step(step["number"], step["name"], Finished.read(step))
                for step in wire["steps"]
                if step["conclusion"] == "success"
            ),
        )


@dataclass(frozen=True)
class Run:
    ref: RunRef
    workflow: int
    name: str
    event: str
    branch: str
    sha: str
    conclusion: str
    url: str
    started: datetime
    jobs: tuple[Job, ...]

    @classmethod
    def read(cls, ref: RunRef, wire: dict[str, Any]) -> Run:
        if (wire["databaseId"], wire["attempt"]) != (ref.id, ref.attempt):
            raise ValueError(f"GitHub returned a different run or attempt for {ref}")
        if wire["status"] != "completed":
            raise ValueError(f"run {ref.id}/{ref.attempt} is still {wire['status']}")
        jobs = tuple(
            Job.read(row) for row in wire["jobs"] if row["conclusion"] != "skipped"
        )
        if not jobs:
            raise ValueError(f"run {ref.id}/{ref.attempt} executed no jobs")
        if len({job.name for job in jobs}) != len(jobs):
            raise ValueError(f"run {ref.id}/{ref.attempt} has ambiguous job names")
        return cls(
            ref,
            wire["workflowDatabaseId"],
            wire["workflowName"],
            wire["event"],
            wire["headBranch"],
            wire["headSha"],
            wire["conclusion"],
            wire["url"],
            datetime.fromisoformat(wire["startedAt"]),
            jobs,
        )

    @property
    def last_job(self) -> Job:
        return max(self.jobs, key=lambda job: job.elapsed.end)

    @property
    def wall(self) -> Finished:
        return Finished(self.started, self.last_job.elapsed.end)


def fetch(repo: str, ref: RunRef) -> Run:
    wire = subprocess.check_output(
        [
            "gh",
            "run",
            "view",
            str(ref.id),
            "--repo",
            repo,
            "--attempt",
            str(ref.attempt),
            "--json",
            FIELDS,
        ],
        timeout=60,
    )
    return Run.read(ref, json.loads(wire))


def summarize(runs: list[Run], limit: int) -> None:
    for run in runs:
        expensive = max(run.jobs, key=lambda job: job.elapsed.seconds)
        summed = sum(job.elapsed.seconds for job in run.jobs)
        print(f"{run.name} {run.branch} {run.sha} [{run.conclusion}] {run.url}")
        print(f"  Run {run.wall.seconds}s, total job time {summed}s")
        print(
            f"  Last to finish: {run.last_job.name}; longest job: {expensive.name} ({expensive.elapsed.seconds}s)"
        )
        for job in sorted(run.jobs, key=lambda item: -item.elapsed.seconds)[:limit]:
            print(f"  {job.elapsed.seconds:4}s  {job.name} [{job.conclusion}]")

    cohorts: dict[tuple[int, str, str], list[Run]] = defaultdict(list)
    for run in runs:
        if run.conclusion == "success":
            branch = (
                "candidate/*" if run.branch.startswith("candidate/") else run.branch
            )
            cohorts[run.workflow, run.event, branch].append(run)
    for (_, event, branch), cohort in cohorts.items():
        samples: dict[tuple[str, int, str], list[int]] = defaultdict(list)
        for run in cohort:
            for job in run.jobs:
                if job.conclusion != "success":
                    continue
                for step in job.successful_steps:
                    samples[job.name, step.number, step.name].append(
                        step.elapsed.seconds
                    )
        ranked = sorted(samples.items(), key=lambda item: (-median(item[1]), item[0]))
        print(f"\n{cohort[0].name} {event} {branch}, {len(cohort)} successful runs")
        print("Median   Range     Runs  Job / Step")
        for (job, _, step), times in ranked[:limit]:
            print(
                f"{median(times):6g}s  {min(times):4d}–{max(times):<4d} {len(times):4d}  {job} / {step}"
            )


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("runs", nargs="+", type=RunRef.parse)
    parser.add_argument("--repo", default="TalkBank/chatter")
    parser.add_argument("--limit", type=int, default=5)
    args = parser.parse_args()
    if args.limit < 1 or len(set(args.runs)) != len(args.runs):
        parser.error("provide distinct attempts and a positive limit")
    try:
        summarize([fetch(args.repo, ref) for ref in args.runs], args.limit)
    except (
        OSError,
        TypeError,
        ValueError,
        KeyError,
        subprocess.SubprocessError,
    ) as error:
        parser.exit(1, f"CI timings: {error}\n")


if __name__ == "__main__":
    main()
