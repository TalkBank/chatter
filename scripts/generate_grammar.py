#!/usr/bin/env python3
"""Generate grammar artifacts in staging, then check or publish changed files.

The producer is the upstream Tree-sitter CLI, at the release the file
`tree-sitter-version` pins. `TREE_SITTER_STOCK_CLI` names its executable and
has no default: the producer is never chosen by `PATH` order. The executable
is admitted by what it reports about itself, its version, and by not being
the retired fork that wrote a grammar contract.
"""

import argparse
import enum
import json
import os
import re
import subprocess
import sys
import tempfile
import tomllib
from collections.abc import Mapping
from dataclasses import dataclass
from typing import Never, Protocol, assert_never
from pathlib import Path

from generate_if_changed import PublicationPlan, StagedOutput, exit_status

ROOT = Path(__file__).resolve().parents[1]
GRAMMAR = ROOT / "grammar"

#: The file holding the upstream Tree-sitter release that generates.
VERSION_FILE = "tree-sitter-version"

#: The variable naming the upstream CLI executable. It has no default.
STOCK_CLI = "TREE_SITTER_STOCK_CLI"

#: Every file the producer must write; a missing one fails closed.
REQUIRED = ("parser.c", "grammar.json", "node-types.json")


class ProducerSelectionError(Exception):
    """The upstream CLI was not selected, or is not the pinned release."""


@dataclass(frozen=True)
class PinnedRelease:
    """The upstream release read from `tree-sitter-version`."""

    version: str

    def __post_init__(self) -> None:
        if re.fullmatch(r"\d+\.\d+\.\d+", self.version) is None:
            raise ProducerSelectionError(
                f"{VERSION_FILE} must contain one major.minor.patch release number"
            )

    @classmethod
    def read(cls, root: Path) -> "PinnedRelease":
        """Admit the local CLI and linked runtime releases before generation."""
        pin = cls((root / VERSION_FILE).read_text(encoding="utf-8").strip())
        cargo = tomllib.loads((root / "Cargo.lock").read_text(encoding="utf-8"))
        npm_lock = root / "grammar/package-lock.json"
        npm = json.loads(npm_lock.read_text(encoding="utf-8"))
        for name in ("tree-sitter", "tree-sitter-highlight"):
            versions = [
                pkg["version"] for pkg in cargo["package"] if pkg["name"] == name
            ]
            if versions != [pin.version]:
                raise ProducerSelectionError(
                    f"Cargo.lock resolves {name} to {versions}, "
                    f"expected exactly one {pin.version} from {VERSION_FILE}"
                )
        cli = npm["packages"]["node_modules/tree-sitter-cli"]["version"]
        if cli != pin.version:
            raise ProducerSelectionError(
                f"{npm_lock} resolves tree-sitter-cli to {cli}, "
                f"expected {pin.version} from {VERSION_FILE}"
            )
        return pin


class Mode(enum.Enum):
    """What to do with the staged files."""

    #: Report a stale or missing file without writing anything.
    CHECK = "check"
    #: Replace each changed file; identical files keep their modification time.
    PUBLISH = "publish"


@dataclass(frozen=True)
class Produced:
    """A producer completed successfully; required-file admission follows."""


@dataclass(frozen=True)
class ProducerFailed:
    status: int

    def __post_init__(self) -> None:
        if self.status <= 0:
            raise ValueError("a producer failure needs a positive exit status")


type GenerationOutcome = Produced | ProducerFailed


@dataclass(frozen=True)
class GrammarStage:
    """One consumer grammar and its temporary output directory stay associated."""

    grammar: Path
    directory: Path


class GrammarProducer(Protocol):
    def generate(self, stage: GrammarStage) -> GenerationOutcome:
        """Finish one producer effect before any output can be admitted."""
        ...


@dataclass(frozen=True, init=False)
class UpstreamCli:
    """The selected executable, admitted as the pinned upstream release.

    Admission asks the executable two things: its version, which must be the
    pinned one, and its `generate` options, which must not offer
    `--grammar-contract` (the retired fork reports an upstream version too).
    Only an admitted executable can generate.
    """

    executable: Path
    release: PinnedRelease

    def __init__(self, environment: Mapping[str, str], release: PinnedRelease) -> None:
        selected = environment.get(STOCK_CLI)
        if not selected:
            raise ProducerSelectionError(
                f"{STOCK_CLI} must name the upstream tree-sitter {release.version} executable"
            )
        executable = Path(selected)
        reported = self._ask(executable, "--version").split()
        if len(reported) < 2 or reported[0] != "tree-sitter" or reported[1] != release.version:
            raise ProducerSelectionError(
                f"{STOCK_CLI} names {' '.join(reported[:2]) or 'no tree-sitter'}; "
                f"{VERSION_FILE} pins {release.version}"
            )
        if "--grammar-contract" in self._ask(executable, "generate", "--help"):
            raise ProducerSelectionError(
                f"{STOCK_CLI} names a build that writes a grammar contract, not upstream"
            )
        object.__setattr__(self, "executable", executable)
        object.__setattr__(self, "release", release)

    @staticmethod
    def _ask(executable: Path, *arguments: str) -> str:
        try:
            return subprocess.run(
                [str(executable), *arguments],
                check=True,
                capture_output=True,
                text=True,
            ).stdout
        except (OSError, subprocess.CalledProcessError) as error:
            raise ProducerSelectionError(
                f"{STOCK_CLI} does not name a runnable tree-sitter: {error}"
            ) from error

    def generate(self, stage: GrammarStage) -> GenerationOutcome:
        result = subprocess.run(
            [str(self.executable), "generate", "--output", str(stage.directory)],
            cwd=stage.grammar,
            check=False,
        )
        if result.returncode:
            return ProducerFailed(exit_status(result.returncode))
        return Produced()


def _raise_walk_error(error: OSError) -> Never:
    raise error


class ProducerRefusal(Exception):
    def __init__(self, status: int) -> None:
        super().__init__(f"producer failed with status {status}")
        self.status = status


@dataclass(frozen=True, init=False)
class CompleteGrammarOutput:
    """Retain the producer's complete files and their observed destinations."""

    _destination: Path
    _publication: PublicationPlan

    def __init__(self, stage: GrammarStage, producer: GrammarProducer) -> None:
        match producer.generate(stage):
            case ProducerFailed(status):
                raise ProducerRefusal(status)
            case Produced():
                pass
            case unexpected:
                assert_never(unexpected)
        names = {
            (directory / name).relative_to(stage.directory)
            for directory, _, files in stage.directory.walk(on_error=_raise_walk_error)
            for name in files
        }
        for required in REQUIRED:
            if Path(required) not in names:
                raise ValueError(f"generator omitted {required}")
        destination = stage.grammar / "src"
        publication = PublicationPlan(
            stage.grammar,
            (
                StagedOutput(stage.directory / relative, destination / relative)
                for relative in sorted(names)
            ),
        )
        object.__setattr__(self, "_destination", destination)
        object.__setattr__(self, "_publication", publication)

    def finish(self, mode: Mode) -> int:
        match mode:
            case Mode.CHECK:
                stale = tuple(self._publication.changed_paths())
                for target in stale:
                    relative = target.relative_to(self._destination)
                    print(
                        f"stale grammar/src/{relative}; run just regen", file=sys.stderr
                    )
                return int(bool(stale))
            case Mode.PUBLISH:
                self._publication.publish()
                return 0
            case _:
                assert_never(mode)


def stage_and_publish(producer: GrammarProducer, mode: Mode, grammar: Path) -> int:
    """Consume the producer verdict and complete-file admission before effects."""
    with tempfile.TemporaryDirectory(dir=grammar, prefix=".generated-") as directory:
        stage = GrammarStage(grammar, Path(directory))
        try:
            completed = CompleteGrammarOutput(stage, producer)
            return completed.finish(mode)
        except ProducerRefusal as error:
            return error.status
        except (OSError, ValueError) as error:
            print(f"grammar generation failed: {error}", file=sys.stderr)
            return 1


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Generate grammar artifacts in staging, then check or publish changed files."
    )
    parser.add_argument(
        "--check", action="store_true", help="report staleness without writing"
    )
    args = parser.parse_args()
    mode = Mode.CHECK if args.check else Mode.PUBLISH
    try:
        producer = UpstreamCli(os.environ, PinnedRelease.read(ROOT))
        print(f"producer tree-sitter {producer.release.version}: {producer.executable}")
        return stage_and_publish(producer, mode, GRAMMAR)
    except subprocess.CalledProcessError as error:
        print(f"grammar generation failed: {error}", file=sys.stderr)
        return exit_status(error.returncode)
    except (OSError, ValueError, KeyError, TypeError, ProducerSelectionError) as error:
        print(f"grammar generation failed: {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
