#!/usr/bin/env python3
"""Stage generator stdout; replace its target only on success and byte changes."""

import argparse
import os
from collections.abc import Iterable, Iterator
from dataclasses import dataclass
from pathlib import Path
import stat
import subprocess
import sys
import tempfile
from typing import assert_never


def generate(output: Path, command: list[str]) -> None:
    """A failed child never overwrites the target; identical bytes retain mtime."""
    output = Path(os.path.abspath(output))
    with tempfile.TemporaryDirectory(
        dir=output.parent, prefix=f".{output.name}."
    ) as directory:
        temporary = Path(directory) / "output"
        with temporary.open("xb") as staged:
            subprocess.run(command, stdout=staged, check=True)
        PublicationPlan(output.parent, (StagedOutput(temporary, output),)).publish()


def exit_status(returncode: int) -> int:
    """A child's status as this process's: a signal (negative) becomes 128+n."""
    return returncode if returncode > 0 else 128 - returncode


@dataclass(frozen=True)
class StagedOutput:
    """A producer's completed output and its intended consumer path."""

    source: Path
    target: Path


@dataclass(frozen=True)
class _Create:
    output: StagedOutput


@dataclass(frozen=True)
class _Replace:
    output: StagedOutput
    previous: os.stat_result


type _Change = _Create | _Replace


def _lstat(path: Path) -> os.stat_result | None:
    try:
        return path.lstat()
    except FileNotFoundError:
        return None


class _DestinationTree:
    """Read actual directory-entry spellings once under the selected root."""

    def __init__(self, root: Path) -> None:
        self._root = root
        self._directories: dict[Path, frozenset[str] | None] = {}

    def _directory(self, path: Path) -> frozenset[str] | None:
        if path not in self._directories:
            info = _lstat(path) if path == self._root else self.entry(path)
            if info is None:
                self._directories[path] = None
            else:
                if not stat.S_ISDIR(info.st_mode):
                    raise ValueError(
                        f"expected a directory for generated output at {path}"
                    )
                names = frozenset(entry.name for entry in path.iterdir())
                if ".human-authored" in names:
                    raise ValueError(
                        f"generated output directory {path} is human-authored"
                    )
                self._directories[path] = names
        return self._directories[path]

    def entry(self, path: Path) -> os.stat_result | None:
        names = self._directory(path.parent)
        if names is None:
            return None
        info = _lstat(path)
        if info is not None and path.name not in names:
            raise ValueError(
                f"generated path {path} does not match its spelling on disk"
            )
        return info


def _same_bytes(output: StagedOutput) -> bool:
    # Compare this observation directly. filecmp caches results from path and
    # stat fields, so a same-size edit that restores mtime can hide drift.
    with output.source.open("rb") as source, output.target.open("rb") as target:
        while chunk := source.read(256 * 1024):
            if chunk != target.read(len(chunk)):
                return False
        return not target.read(1)


@dataclass(frozen=True, init=False)
class PublicationPlan:
    """Observe the entire set without writing and retain only changed outputs."""

    _changes: tuple[_Change, ...]

    def __init__(self, root: Path, outputs: Iterable[StagedOutput]) -> None:
        tree = _DestinationTree(root)
        seen: set[Path] = set()
        changes: list[_Change] = []
        for output in outputs:
            relative = output.target.relative_to(root)
            if not relative.parts or ".." in relative.parts:
                raise ValueError(f"invalid generated output path {output.target}")
            if output.target in seen:
                raise ValueError(f"duplicate generated output {output.target}")
            seen.add(output.target)
            source = output.source.lstat()
            if not stat.S_ISREG(source.st_mode):
                raise ValueError(f"expected a regular staged file at {output.source}")
            target = tree.entry(output.target)
            if target is None:
                changes.append(_Create(output))
            elif not stat.S_ISREG(target.st_mode):
                raise ValueError(
                    f"expected a regular generated file at {output.target}"
                )
            elif source.st_size != target.st_size or not _same_bytes(output):
                changes.append(_Replace(output, target))
        object.__setattr__(self, "_changes", tuple(changes))

    def changed_paths(self) -> Iterator[Path]:
        return (change.output.target for change in self._changes)

    def publish(self) -> None:
        _SynchronizedOutputs(self._changes).install()


@dataclass(frozen=True, init=False)
class _SynchronizedOutputs:
    """Only a fully synchronized set can begin installing directory entries."""

    _changes: tuple[_Change, ...]

    def __init__(self, changes: tuple[_Change, ...]) -> None:
        for change in changes:
            match change:
                case _Create():
                    mode = 0o644
                case _Replace(output, previous):
                    mode = stat.S_IMODE(previous.st_mode)
                    if not mode & 0o222:
                        raise ValueError(
                            f"generated output {output.target} is read-only"
                        )
                case unexpected:
                    assert_never(unexpected)
            try:
                with change.output.source.open("r+b") as staged:
                    change.output.source.chmod(mode)
                    os.fsync(staged.fileno())
            except OSError as error:
                raise OSError(
                    f"synchronizing generated output {change.output.target}: {error}"
                ) from error
        object.__setattr__(self, "_changes", changes)

    def install(self) -> None:
        parents: set[Path] = set()
        for change in self._changes:
            output = change.output
            if output.target.parent not in parents:
                output.target.parent.mkdir(parents=True, exist_ok=True)
                parents.add(output.target.parent)
            match change:
                case _Create():
                    os.link(output.source, output.target)
                case _Replace(previous=previous):
                    current = output.target.lstat()
                    if (
                        not os.path.samestat(previous, current)
                        or current.st_ctime_ns != previous.st_ctime_ns
                        or current.st_mtime_ns != previous.st_mtime_ns
                        or current.st_mode != previous.st_mode
                        or current.st_size != previous.st_size
                    ):
                        raise ValueError(
                            f"generated output changed during staging: {output.target}"
                        )
                    os.replace(output.source, output.target)
                case unexpected:
                    assert_never(unexpected)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("command", nargs=argparse.REMAINDER)
    args = parser.parse_args()
    if not args.command:
        parser.error("a generator command is required")
    try:
        generate(args.output, args.command)
    except subprocess.CalledProcessError as error:
        return exit_status(error.returncode)
    except (OSError, ValueError) as error:
        print(f"generation failed for {args.output}: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
