#!/usr/bin/env python3
"""Decide whether `just check` should run `just cross-build` for this change.

`just cross-build` lints the workspace for Linux and Windows from any host. It
is an early warning, not a gate: candidate CI lints all three platforms
natively. It is also slow (one full Clippy pass per target), so `just check`
runs it only when the change can plausibly break another platform:

- a changed file is covered by scripts/platform-allowlist.txt, the files
  allowed to hold platform-conditional code, `unsafe` or FFI (read through
  check_platform_allowlist.py's own parser, so there is one list and one
  reading of it); or
- a changed file is a `Cargo.toml` or `Cargo.lock`, since a dependency or
  feature change can pull platform-specific code in.

"The change" is every file that differs from the merge base with
`origin/main`: commits since then, staged and unstaged edits, and untracked
files that are not ignored. When there is no `origin/main` to compare with,
the change cannot be bounded, so the decision is to run.

Prints one line, `run: <why>` or `skip: <why>`, for the `cross-build-if-needed`
recipe to act on. Exit codes: 0 decided; 1 git or the allowlist failed.
"""

from __future__ import annotations

import subprocess
import sys
from collections.abc import Iterable
from dataclasses import dataclass
from pathlib import Path, PurePosixPath

from check_platform_allowlist import ALLOWLIST, Allowlist

REPO_ROOT = Path(__file__).resolve().parent.parent

#: The ref a change is measured from.
BASE_REF = "origin/main"

#: File names whose change alone warrants the cross-build.
MANIFESTS = frozenset({"Cargo.toml", "Cargo.lock"})


@dataclass(frozen=True)
class Run:
    """Run the cross-build, for this reason."""

    why: str


@dataclass(frozen=True)
class Skip:
    """Skip it, for this reason."""

    why: str


Decision = Run | Skip


@dataclass(frozen=True)
class Unbounded:
    """The change could not be measured: there is no base to compare with."""

    why: str


def _git(root: Path, *args: str) -> str:
    return subprocess.run(
        ["git", "-C", str(root), *args], check=True, capture_output=True, text=True
    ).stdout


def changed_paths(root: Path) -> tuple[PurePosixPath, ...] | Unbounded:
    """Every file that differs from the merge base with `BASE_REF`, untracked
    files included, as repository-relative `/` paths."""
    found = subprocess.run(
        ["git", "-C", str(root), "merge-base", "HEAD", BASE_REF],
        capture_output=True,
        text=True,
    )
    if found.returncode != 0:
        return Unbounded(f"no merge base with {BASE_REF}")
    base = found.stdout.strip()
    tracked = _git(root, "diff", "--name-only", "-z", base).split("\0")
    untracked = _git(root, "ls-files", "--others", "--exclude-standard", "-z").split(
        "\0"
    )
    return tuple(sorted({PurePosixPath(p) for p in [*tracked, *untracked] if p}))


def decide(
    changed: Iterable[PurePosixPath] | Unbounded, allowlist: Allowlist
) -> Decision:
    """Run when any changed file is platform-allowlisted or a Cargo manifest."""
    if isinstance(changed, Unbounded):
        return Run(f"{changed.why}, so the change cannot be bounded")
    paths = tuple(changed)
    for path in paths:
        if allowlist.entry_for(path) is not None:
            return Run(f"{path} is on the platform allowlist")
        if path.name in MANIFESTS:
            return Run(f"{path} changed")
    return Skip(
        f"none of the {len(paths)} changed file(s) is platform-allowlisted "
        f"or a Cargo manifest"
    )


def main() -> int:
    allowlist = Allowlist.parse(ALLOWLIST.read_text(encoding="utf-8"))
    match decide(changed_paths(REPO_ROOT), allowlist):
        case Run(why):
            print(f"run: {why}")
        case Skip(why):
            print(f"skip: {why}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
