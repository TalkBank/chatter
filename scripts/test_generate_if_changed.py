"""Exercise generator publication through its actual command-line seam."""

import os
import io
from contextlib import redirect_stderr
from dataclasses import dataclass
from typing import assert_never
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

import generate_grammar
from git_test_support import git_environment

SCRIPT = Path(__file__).with_name("generate_if_changed.py")


@dataclass(frozen=True)
class AbsentOutput:
    """The failed producer must leave its proposed output absent."""


@dataclass(frozen=True)
class ExistingOutput:
    """Existing output owns the exact bytes that failure must preserve."""

    content: bytes


type OutputExpectation = AbsentOutput | ExistingOutput


class GeneratorOutputTests(unittest.TestCase):
    def run_generator(
        self, output: Path, code: str
    ) -> subprocess.CompletedProcess[bytes]:
        return subprocess.run(
            [sys.executable, str(SCRIPT), str(output), sys.executable, "-c", code],
            capture_output=True,
            check=False,
        )

    # Test concurrency generate-if-changed-isolation: a unique temporary directory isolates each
    #   journey. Children run sequentially and explicit nanosecond timestamps replace clock waits.
    # Test state generate-if-changed-state: each journey owns one temporary destination and runs
    #   real generation children to qualify stdout staging exit propagation permissions modification
    #   time and atomic publication.
    def test_creation_changes_and_identical_output(self) -> None:
        """
        Guards: Successful generation creates and replaces bytes while equal output retains
          modification time and mode.
        Kind: journey
        Not a type: The complete stdout stage is admitted before any install. Actual chmod,
          synchronized publication and byte comparison must retain the observed mode and mtime.
        State: [generate-if-changed-state]
        Concurrency: [generate-if-changed-isolation]
        """
        with tempfile.TemporaryDirectory() as directory:
            output = Path(directory) / "generated.rs"
            self.assertEqual(self.run_generator(output, "print('first')").returncode, 0)
            self.assertEqual(output.read_text(), "first\n")
            output.chmod(0o640)
            os.utime(output, ns=(1_000_000_000, 1_000_000_000))
            before = output.stat()
            self.assertEqual(self.run_generator(output, "print('first')").returncode, 0)
            self.assertEqual(output.stat().st_mtime_ns, before.st_mtime_ns)
            self.assertEqual(
                self.run_generator(output, "print('second')").returncode, 0
            )
            self.assertEqual(output.read_text(), "second\n")
            self.assertEqual(output.stat().st_mode, before.st_mode)
            self.assertEqual(list(output.parent.iterdir()), [output])

    def test_failed_generator_preserves_existing_or_missing_target(self) -> None:
        """
        Guards: Failed child generation preserves either genuine absence or the held original bytes.
        Kind: journey
        Not a type: Publication consumes a completed stdout stage. A real child emits partial
          output and exits seven. Existing and absent destinations must both survive that failure.
        State: [generate-if-changed-state]
        Concurrency: [generate-if-changed-isolation]
        """
        with tempfile.TemporaryDirectory() as directory:
            output = Path(directory) / "generated.rs"
            cases: tuple[OutputExpectation, ...] = (
                AbsentOutput(),
                ExistingOutput(b"original"),
            )
            for expected in cases:
                match expected:
                    case ExistingOutput(content):
                        output.write_bytes(content)
                    case AbsentOutput():
                        pass
                    case unexpected:
                        assert_never(unexpected)
                result = self.run_generator(
                    output, "print('partial'); raise SystemExit(7)"
                )
                self.assertEqual(result.returncode, 7)
                match expected:
                    case ExistingOutput(content):
                        self.assertEqual(output.read_bytes(), content)
                        self.assertEqual(list(output.parent.iterdir()), [output])
                    case AbsentOutput():
                        self.assertFalse(output.exists())
                        self.assertEqual(list(output.parent.iterdir()), [])
                    case unexpected:
                        assert_never(unexpected)

    def stage(
        self,
        grammar: Path,
        names: tuple[str, ...],
        outcome: generate_grammar.GenerationOutcome,
        mode: generate_grammar.Mode,
    ) -> tuple[int, str]:
        """Run staging with a producer that supplies exact paths and an outcome."""

        @dataclass(frozen=True)
        class ScriptedProducer:
            files: tuple[str, ...]
            outcome: generate_grammar.GenerationOutcome

            def generate(
                self, stage: generate_grammar.GrammarStage
            ) -> generate_grammar.GenerationOutcome:
                for name in self.files:
                    (stage.directory / name).write_text("changed")
                return self.outcome

        diagnostics = io.StringIO()
        with redirect_stderr(diagnostics):
            status = generate_grammar.stage_and_publish(
                ScriptedProducer(names, outcome), mode, grammar
            )
        return status, diagnostics.getvalue()

    def test_grammar_checks_failures_and_retry_preserve_outputs(self) -> None:
        """
        Guards: Check mode leaves published files alone. A refused producer or a blocked
          destination leaves earlier outputs intact. A repaired retry publishes the batch.
        Kind: contract
        Not a type: CompleteGrammarOutput requires producer success and all required files.
          The native filesystem supplies destination kinds and modes before the synchronized
          stage can install. A directory and a read-only file at the last target must each
          refuse publication of earlier files.
        State: An in-process producer double emits complete files or status seven. A temporary
          tree supplies real target bytes, a directory obstruction and read-only permissions.
        Concurrency: The tree, producer and captured diagnostics belong to this invocation.
        """
        with tempfile.TemporaryDirectory() as directory:
            grammar = Path(directory)
            target = grammar / "src" / "parser.c"
            target.parent.mkdir()
            target.write_text("original")
            status, diagnostics = self.stage(
                grammar,
                generate_grammar.REQUIRED,
                generate_grammar.Produced(),
                generate_grammar.Mode.CHECK,
            )
            self.assertEqual(status, 1)
            self.assertIn("stale grammar/src/parser.c", diagnostics)
            self.assertEqual(target.read_text(), "original")
            self.assertEqual(list(target.parent.iterdir()), [target])
            status, _ = self.stage(
                grammar,
                generate_grammar.REQUIRED,
                generate_grammar.ProducerFailed(7),
                generate_grammar.Mode.PUBLISH,
            )
            self.assertEqual(status, 7)
            self.assertEqual(target.read_text(), "original")
            self.assertEqual(list(grammar.iterdir()), [target.parent])

            # The parser sorts after the other artifacts.
            target.unlink()
            target.mkdir()
            earlier = target.parent / "grammar.json"
            earlier.write_text("prior grammar")
            status, diagnostics = self.stage(
                grammar,
                generate_grammar.REQUIRED,
                generate_grammar.Produced(),
                generate_grammar.Mode.PUBLISH,
            )
            self.assertEqual(earlier.read_text(), "prior grammar")
            self.assertEqual(status, 1)
            self.assertIn("parser.c", diagnostics)

            target.rmdir()
            target.write_text("prior parser")
            target.chmod(0o444)
            try:
                status, diagnostics = self.stage(
                    grammar,
                    generate_grammar.REQUIRED,
                    generate_grammar.Produced(),
                    generate_grammar.Mode.PUBLISH,
                )
                self.assertEqual(status, 1)
                self.assertIn("read-only", diagnostics)
                self.assertEqual(target.read_text(), "prior parser")
                self.assertEqual(earlier.read_text(), "prior grammar")
                self.assertEqual(set(target.parent.iterdir()), {earlier, target})
            finally:
                target.chmod(0o644)

            status, _ = self.stage(
                grammar,
                generate_grammar.REQUIRED,
                generate_grammar.Produced(),
                generate_grammar.Mode.PUBLISH,
            )
            self.assertEqual(status, 0)
            self.assertEqual(
                set(path.name for path in target.parent.iterdir()),
                set(generate_grammar.REQUIRED),
            )
            for name in generate_grammar.REQUIRED:
                self.assertEqual((target.parent / name).read_text(), "changed")

    def test_an_incomplete_producer_fails_closed(self) -> None:
        """
        Guards: Every mode refuses an incomplete producer population before writing any destination.
        Kind: contract
        Not a type: Producer success alone cannot admit a complete output set. A producer double
          creates two of the three required Tree-sitter files. The native inventory must refuse
          and preserve the empty destination in both modes.
        State: The finite in-process producer double replaces the external generator. One temporary
          grammar tree per contract is necessary to observe real file admission comparison cleanup
          and destination preservation.
        Concurrency: Each invocation owns its producer script temporary tree and captured diagnostic
          stream. Source roots are explicit arguments and subprocess execution is never globally
          patched.
        """
        with tempfile.TemporaryDirectory() as directory:
            grammar = Path(directory)
            (grammar / "src").mkdir()
            partial = ("parser.c", "grammar.json")
            for mode in generate_grammar.Mode:
                status, diagnostics = self.stage(
                    grammar, partial, generate_grammar.Produced(), mode
                )
                self.assertEqual(status, 1)
                self.assertIn("generator omitted node-types.json", diagnostics)
                self.assertEqual(list((grammar / "src").iterdir()), [])

    def test_an_unset_producer_selection_fails_closed(self) -> None:
        """
        Guards: The grammar script refuses missing producer selection before performing generation.
        Kind: journey
        Not a type: UpstreamCli is made only by admitting the selected executable against the
          pinned release. Missing selection fails before that producer capability exists. The
          actual script must return one and name TREE_SITTER_STOCK_CLI from a child-only
          environment with that variable absent.
        State: One read-only script child is required to qualify argument selection and
          error-to-exit wiring. It starts without producer authority and creates no grammar output.
        Concurrency: The child receives a controlled Git environment and an explicit variable
          omission. Parent argv environment and subprocess functions are never patched.
        """
        environment = git_environment()
        environment.pop(generate_grammar.STOCK_CLI, None)
        result = subprocess.run(
            [
                sys.executable,
                str(Path(__file__).with_name("generate_grammar.py")),
                "--check",
            ],
            env=environment,
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(result.returncode, 1)
        self.assertIn("TREE_SITTER_STOCK_CLI must name the upstream", result.stderr)


if __name__ == "__main__":
    unittest.main()
