"""Refuse a Cargo workspace that does not enforce the strict lint baseline.

Usage:
    python3 -I scripts/check_rust_strict_lints.py [<repo-root>]

The baseline is scripts/rust_strict_lints.toml. For the repository root
(default: the checkout this script is in) the check:

  1. finds every tracked Cargo.toml with `git ls-files`;
  2. requires each workspace root to declare every baseline lint under
     [workspace.lints.rust] / [workspace.lints.clippy] at least as strictly
     as the baseline (deny is stricter than warn);
  3. requires each member package to inherit with `[lints] workspace = true`;
  4. requires each standalone package (not inside any workspace) to declare
     the baseline itself under [lints.rust] / [lints.clippy].

It prints every violation and exits 1 if there is any. It reads manifests
only; Clippy at `-D warnings` in the same gate is what turns the declared
levels into build failures. A new crate that forgets to inherit, or a level
quietly weakened, therefore fails here before Clippy is reached.
"""

from __future__ import annotations

import enum
import subprocess
import sys
import tomllib
from dataclasses import dataclass
from pathlib import Path

BASELINE_PATH = Path(__file__).with_name("rust_strict_lints.toml")
TOOLS = ("rust", "clippy")


class Level(enum.IntEnum):
    """Lint levels ordered by strictness, so `>=` means "at least as strict"."""

    ALLOW = 0
    WARN = 1
    DENY = 2
    FORBID = 3

    @classmethod
    def parse(cls, value: object) -> Level | None:
        """Read a level written as a string or as {level = ..., priority = ...}."""
        raw = value.get("level") if isinstance(value, dict) else value
        if not isinstance(raw, str):
            return None
        try:
            return cls[raw.upper()]
        except KeyError:
            return None


@dataclass(frozen=True)
class Baseline:
    """The required lint levels per tool table."""

    tables: dict[str, dict[str, Level]]

    @classmethod
    def load(cls, path: Path) -> Baseline:
        data = tomllib.loads(path.read_text(encoding="utf-8"))
        tables: dict[str, dict[str, Level]] = {}
        for tool in TOOLS:
            required: dict[str, Level] = {}
            for name, value in data[tool].items():
                level = Level.parse(value)
                if level is None:
                    raise ValueError(f"{path}: [{tool}] {name} has no readable level")
                required[name] = level
            tables[tool] = required
        return cls(tables=tables)

    def shortfalls(self, declared: object, where: str) -> list[str]:
        """List every baseline lint missing from, or weaker in, a lints table."""
        tables = declared if isinstance(declared, dict) else {}
        problems: list[str] = []
        for tool, required in self.tables.items():
            table = tables.get(tool)
            have = table if isinstance(table, dict) else {}
            for name, need in required.items():
                got = Level.parse(have.get(name))
                if got is None:
                    problems.append(
                        f"{where}: {tool}::{name} missing (need {need.name.lower()})"
                    )
                elif got < need:
                    problems.append(
                        f"{where}: {tool}::{name} is {got.name.lower()}, need {need.name.lower()}"
                    )
        return problems


def tracked_manifests(root: Path) -> list[Path]:
    """Every Cargo.toml git tracks under `root`."""
    out = subprocess.run(
        ["git", "-C", str(root), "ls-files", "Cargo.toml", "**/Cargo.toml"],
        capture_output=True,
        text=True,
        check=True,
    ).stdout.split()
    return sorted(root / path for path in out)


def check(root: Path, baseline: Baseline) -> list[str]:
    """Every way the manifests under `root` fall short of the baseline."""
    manifests = {
        path: tomllib.loads(path.read_text(encoding="utf-8"))
        for path in tracked_manifests(root)
    }
    workspaces = {
        path.parent for path, data in manifests.items() if "workspace" in data
    }
    problems: list[str] = []
    for path, data in manifests.items():
        relative = path.relative_to(root)
        workspace = data.get("workspace")
        if isinstance(workspace, dict):
            problems += baseline.shortfalls(
                workspace.get("lints", {}), f"{relative} [workspace.lints]"
            )
        if "package" not in data:
            continue
        lints = data.get("lints", {})
        inside = any(path.parent == ws or ws in path.parents for ws in workspaces)
        if inside:
            if not (isinstance(lints, dict) and lints.get("workspace") is True):
                problems.append(
                    f"{relative}: member does not set `[lints] workspace = true`"
                )
        else:
            problems += baseline.shortfalls(lints, f"{relative} [lints]")
    return problems


def main(argv: list[str]) -> int:
    root = Path(argv[0]).resolve() if argv else Path(__file__).resolve().parent.parent
    problems = check(root, Baseline.load(BASELINE_PATH))
    print(f"strict lint manifests: {len(problems)} problem(s)")
    for problem in problems:
        print(f"  {problem}")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
