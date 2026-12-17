"""One command for a Chatter release: `just release X.Y.Z`.

WHY THIS EXISTS. The release used to be six commands run by hand, each started,
waited for and inspected in turn (book: contributing/ci-and-release.md). Every
gap between "finished" and "someone noticed" went onto the wall clock, and a
background watch that died with a session left a red run unseen. This script
runs the whole sequence and does the waiting itself, so the only human steps
left are writing the CHANGELOG section first and reading the result.

THE PHASES ARE TYPES. A release moves through four observable states, each a
frozen dataclass, and one transition function per edge consumes the earlier
state and returns the next:

    Unreleased --commit_release--> Committed --pass_gate--> Green
    Green --publish_main--> OnMain --tag_release--> Tagged

`Green` is the one state git cannot show: only `pass_gate` makes it, after the
gated workflows passed on the exact commit, so `publish_main` cannot be called
on a commit nobody waited for. The other states are read back from git and
GitHub by `observe`, which makes the command resumable: if it dies while
waiting (a closed terminal, a session boundary), running it again picks up at
the phase the repository is in, and every transition is safe to repeat.

THE AUTHORITIES STAY WHERE THEY ARE. This script decides nothing the existing
checks already own: `sync-app-version.py` owns version copies and the
CHANGELOG, `just check` and `just push-candidate` own the receipts and the
`local-only` status, `scripts/release/require-green-workflows.sh` owns "the
gate passed on this commit", the pre-push hook owns what may reach `main`, and
`scripts/release-tag.sh` owns the tag. It only runs them in order, earlier
than a person would (the CHANGELOG before anything changes, `dist plan` before
the candidate is pushed) and waits on CI.

Usage: just release X.Y.Z   (write the `## [X.Y.Z]` CHANGELOG section first)
"""

from __future__ import annotations

import importlib.util
import json
import subprocess
import sys
import time
import tomllib
from dataclasses import dataclass
from pathlib import Path
from types import ModuleType

REPO = Path(__file__).resolve().parent.parent
GATED_WORKFLOWS = REPO / "scripts" / "gated-workflows.txt"

# How often to ask GitHub about the candidate's runs, how long a workflow may
# take to appear after the push, and how long the whole gate may take. The
# slowest gated workflow (Cross-platform) took 22 minutes on 2026-12-04.
POLL_SECONDS = 30
FIRST_RUN_DEADLINE_SECONDS = 10 * 60
GATE_DEADLINE_SECONDS = 120 * 60


class ReleaseRefused(Exception):
    """The repository is not in a state this command may move forward from."""


def _load_version_sync() -> ModuleType:
    """sync-app-version.py, the one owner of version and CHANGELOG rules.

    Its file name has a hyphen (it is run as a script everywhere else), so it is
    loaded by path rather than imported by name.
    """
    path = REPO / "scripts" / "sync-app-version.py"
    spec = importlib.util.spec_from_file_location("sync_app_version", path)
    if spec is None or spec.loader is None:
        raise ReleaseRefused(f"cannot load {path}")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


# ---------------------------------------------------------------------------
# Values admitted once at the boundary.


@dataclass(frozen=True)
class Version:
    """A release version X.Y.Z, admitted by sync-app-version's own rule."""

    value: str

    @classmethod
    def admit(cls, raw: str) -> Version:
        sync = _load_version_sync()
        try:
            sync.AppVersion(raw)
        except sync.VersionIdentityError as error:
            raise ReleaseRefused(str(error)) from error
        return cls(raw)

    @property
    def tag(self) -> str:
        return f"v{self.value}"


@dataclass(frozen=True)
class Commit:
    """A full commit hash, as git printed it."""

    sha: str


# ---------------------------------------------------------------------------
# The states. Only `classify` (from an observation) and the transitions below
# construct them.


@dataclass(frozen=True)
class Unreleased:
    """HEAD does not carry the version yet; only CHANGELOG.md may be edited."""

    version: Version
    head: Commit


@dataclass(frozen=True)
class Committed:
    """HEAD carries the version, the tree is clean, and `main` on GitHub is behind."""

    version: Version
    head: Commit


@dataclass(frozen=True)
class Green:
    """The gate passed on `head`: made only by `pass_gate`, never observed."""

    version: Version
    head: Commit


@dataclass(frozen=True)
class OnMain:
    """`main` on GitHub is HEAD, which carries the version; no tag yet."""

    version: Version
    head: Commit


@dataclass(frozen=True)
class Tagged:
    """The release tag on GitHub names HEAD. Nothing is left to do here."""

    version: Version
    head: Commit


Observed = Unreleased | Committed | OnMain | Tagged


@dataclass(frozen=True)
class Observation:
    """What git and GitHub say, gathered once by `observe`."""

    version: Version
    head: Commit
    head_version: str
    origin_main: Commit
    remote_tag: Commit | None
    dirty: frozenset[str]


# The one file a person edits before running the command.
CHANGELOG = "CHANGELOG.md"


def classify(seen: Observation) -> Observed:
    """The phase the repository is in, or why it is in none of them.

    Pure, so the decision table is tested without git (test_release.py).
    """
    if seen.remote_tag is not None:
        if seen.remote_tag == seen.head and seen.head_version == seen.version.value:
            return Tagged(seen.version, seen.head)
        raise ReleaseRefused(
            f"{seen.version.tag} already exists on GitHub at {seen.remote_tag.sha},"
            f" not at HEAD {seen.head.sha}"
        )
    if seen.head_version != seen.version.value:
        stray = sorted(seen.dirty - {CHANGELOG})
        if stray:
            raise ReleaseRefused(
                "only CHANGELOG.md may be changed before a release; commit or"
                f" discard: {', '.join(stray)}"
            )
        return Unreleased(seen.version, seen.head)
    if seen.dirty:
        raise ReleaseRefused(
            f"HEAD carries {seen.version.value} but the tree is not clean:"
            f" {', '.join(sorted(seen.dirty))}"
        )
    if seen.origin_main == seen.head:
        return OnMain(seen.version, seen.head)
    return Committed(seen.version, seen.head)


# ---------------------------------------------------------------------------
# Effects.


def run(*argv: str) -> None:
    """Run a command in the repository, its output shown; refuse on failure."""
    print(f"release: $ {' '.join(argv)}", flush=True)
    if subprocess.run(argv, cwd=REPO).returncode != 0:
        raise ReleaseRefused(f"`{' '.join(argv)}` failed")


def read(*argv: str) -> str:
    """A command's standard output, stripped; refuse on failure."""
    done = subprocess.run(argv, cwd=REPO, capture_output=True, text=True)
    if done.returncode != 0:
        raise ReleaseRefused(f"`{' '.join(argv)}` failed: {done.stderr.strip()}")
    return done.stdout.strip()


def observe(version: Version) -> Observed:
    """Read the repository's state and classify it."""
    branch = read("git", "symbolic-ref", "--quiet", "--short", "HEAD")
    if branch != "main":
        raise ReleaseRefused(f"releases are cut on the local main, not {branch!r}")
    # A squash can preserve the code without retaining the topic tip. List
    # such branches for human review, never merge or delete by ancestry alone.
    omitted = read(
        "git", "for-each-ref", "--no-merged=HEAD",
        "--format=%(refname:short) %(objectname:short) %(subject)", "refs/heads/",
    )
    if omitted:
        print(f"release: local branch tips outside main (review for omitted work):\n{omitted}", flush=True)
    read("git", "fetch", "--quiet", "origin", "main")
    head = Commit(read("git", "rev-parse", "HEAD"))
    origin_main = Commit(read("git", "rev-parse", "origin/main"))
    ancestor = subprocess.run(
        ["git", "merge-base", "--is-ancestor", origin_main.sha, head.sha], cwd=REPO
    )
    if ancestor.returncode != 0:
        raise ReleaseRefused("origin/main is not an ancestor of HEAD; pull first")
    manifest = tomllib.loads(read("git", "show", "HEAD:Cargo.toml"))
    peeled = read("git", "ls-remote", "origin", f"refs/tags/{version.tag}^{{}}")
    dirty = frozenset(
        line[3:] for line in read("git", "status", "--porcelain").splitlines()
    )
    return classify(
        Observation(
            version=version,
            head=head,
            head_version=manifest["workspace"]["package"]["version"],
            origin_main=origin_main,
            remote_tag=Commit(peeled.split()[0]) if peeled else None,
            dirty=dirty,
        )
    )


# ---------------------------------------------------------------------------
# Waiting for the gate.


@dataclass(frozen=True)
class Waiting:
    """Some gated workflow has no finished run yet."""

    pending: tuple[str, ...]


@dataclass(frozen=True)
class Passed:
    """Every gated workflow's newest push run finished green."""


@dataclass(frozen=True)
class Failed:
    """A gated workflow's newest push run finished, not green."""

    workflow: str
    conclusion: str
    url: str


GateProgress = Waiting | Passed | Failed


def gated_workflows() -> tuple[str, ...]:
    """scripts/gated-workflows.txt, the list require-green-workflows.sh reads."""
    lines = GATED_WORKFLOWS.read_text(encoding="utf-8").splitlines()
    return tuple(line for line in lines if line and not line.startswith("#"))


def gate_progress(
    runs: list[dict[str, object]], workflows: tuple[str, ...]
) -> GateProgress:
    """Where the gate stands for one commit, from its Actions runs.

    Pull-request runs are ignored, as require-green-workflows.sh ignores them
    (a candidate pull request skips every job and concludes success). Per
    workflow, a run still queued or in progress means wait, even when an older
    one finished; otherwise the newest finished run decides. The first red
    workflow is reported at once, so a 6-minute failure is not held behind a
    22-minute sibling. This only decides when to stop waiting: the final word
    is require-green-workflows.sh, run afterwards.
    """
    pending: list[str] = []
    for workflow in workflows:
        mine = [
            r
            for r in runs
            if r.get("event") != "pull_request"
            and str(r.get("path", "")).split("@")[0] == f".github/workflows/{workflow}"
        ]
        if not mine or any(r.get("status") != "completed" for r in mine):
            pending.append(workflow)
            continue
        newest = max(
            mine, key=lambda r: str(r.get("run_started_at") or r.get("created_at"))
        )
        conclusion = str(newest.get("conclusion"))
        if conclusion != "success":
            return Failed(workflow, conclusion, str(newest.get("html_url")))
    return Waiting(tuple(pending)) if pending else Passed()


def wait_for_gate(head: Commit) -> None:
    """Poll GitHub until the gated workflows finish on `head`; refuse on red."""
    workflows = gated_workflows()
    started = time.monotonic()
    last: tuple[str, ...] = ()
    while True:
        pages = json.loads(
            read(
                "gh",
                "api",
                "--paginate",
                "--slurp",
                f"repos/{{owner}}/{{repo}}/actions/runs?head_sha={head.sha}&per_page=100",
            )
        )
        runs = [run for page in pages for run in page["workflow_runs"]]
        elapsed = int(time.monotonic() - started)
        match gate_progress(runs, workflows):
            case Passed():
                print(
                    f"release: the gated workflows passed on {head.sha} ({elapsed} s)"
                )
                return
            case Failed(workflow=workflow, conclusion=conclusion, url=url):
                raise ReleaseRefused(
                    f"{workflow} finished '{conclusion}' on {head.sha}: {url}"
                )
            case Waiting(pending=pending):
                started_any = {
                    str(r.get("path", ""))
                    .split("@")[0]
                    .removeprefix(".github/workflows/")
                    for r in runs
                }
                if (
                    elapsed > FIRST_RUN_DEADLINE_SECONDS
                    and not set(pending) <= started_any
                ):
                    missing = sorted(set(pending) - started_any)
                    raise ReleaseRefused(
                        f"no run of {', '.join(missing)} started for {head.sha}"
                    )
                if elapsed > GATE_DEADLINE_SECONDS:
                    raise ReleaseRefused(
                        f"still waiting on {', '.join(pending)} after {elapsed} s"
                    )
                if pending != last:
                    print(
                        f"release: waiting for {', '.join(pending)} ({elapsed} s)",
                        flush=True,
                    )
                    last = pending
        time.sleep(POLL_SECONDS)


# ---------------------------------------------------------------------------
# The transitions.


def commit_release(state: Unreleased) -> Committed:
    """Bump every version copy and commit the release, CHANGELOG first."""
    sync = _load_version_sync()
    gaps = sync.changelog_gaps(sync.AppVersion(state.version.value))
    if gaps:
        raise ReleaseRefused(
            f"write {' and '.join(gaps)} in CHANGELOG.md, then run again"
        )
    run("just", "release-bump", state.version.value)
    run("git", "commit", "--all", "--quiet", "-m", f"Release {state.version.value}")
    return Committed(state.version, Commit(read("git", "rev-parse", "HEAD")))


def pass_gate(state: Committed) -> Green:
    """Check locally, push the candidate, and wait until the gate passed on it."""
    run(
        "uv",
        "run",
        "--locked",
        "--project",
        "scripts",
        "python",
        "scripts/sync-app-version.py",
        "--check",
        "--release-tag",
        state.version.tag,
    )
    # The plan the Release workflow computes first, in about a second here;
    # a failure after the tag would leave a tag with no release.
    read("dist", "plan", f"--tag={state.version.tag}", "--output-format=json")
    covered = subprocess.run(
        [
            "bash",
            "-c",
            'source scripts/gate-receipt.sh && gate_receipt_covers check "$(git rev-parse "HEAD^{tree}")"',
        ],
        cwd=REPO,
    )
    if covered.returncode != 0:
        run("just", "check")
    run("just", "push-candidate", state.version.value)
    wait_for_gate(state.head)
    run("bash", "scripts/release/require-green-workflows.sh", state.head.sha)
    return Green(state.version, state.head)


def publish_main(state: Green) -> OnMain:
    """Push the local main; the pre-push hook applies the gate rule again."""
    run("git", "push", "origin", "main")
    return OnMain(state.version, state.head)


def tag_release(state: OnMain) -> Tagged:
    """Tag through release-tag.sh, which refuses unless every rule still holds."""
    run("just", "release-tag", state.version.value)
    return Tagged(state.version, state.head)


def advance(state: Observed) -> Tagged:
    """Drive the release from whatever phase it is in to the tag."""
    match state:
        case Unreleased():
            return advance(commit_release(state))
        case Committed():
            return tag_release(publish_main(pass_gate(state)))
        case OnMain():
            return tag_release(state)
        case Tagged():
            return state


def main(argv: list[str]) -> int:
    if len(argv) != 2:
        print("usage: release.py X.Y.Z", file=sys.stderr)
        return 2
    try:
        version = Version.admit(argv[1])
        done = advance(observe(version))
    except ReleaseRefused as refusal:
        print(f"release: REFUSED: {refusal}", file=sys.stderr)
        return 1
    print(
        f"release: {done.version.tag} is tagged at {done.head.sha}; the Release"
        " workflow now builds and publishes it"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
