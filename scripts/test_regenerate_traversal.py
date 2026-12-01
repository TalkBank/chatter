"""Traversal regeneration's own admission; checkout admission is tested with
its module in `test_pinned_checkout.py`."""

import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

from regenerate_traversal import TSGU


class SelectionTests(unittest.TestCase):
    def run_script(
        self, environment: dict[str, str]
    ) -> subprocess.CompletedProcess[str]:
        return subprocess.run(
            [sys.executable, str(Path(__file__).with_name("regenerate_traversal.py"))],
            capture_output=True,
            text=True,
            check=False,
            env=environment,
        )

    # Test concurrency regenerate-traversal-isolation: each child receives an explicit environment
    #   copy. Temporary paths are unique and the parent process environment and source files remain
    #   unmodified.
    # Test state regenerate-traversal-state: real traversal-script children qualify script-level
    #   selection and refusal wiring. The missing-path control owns one temporary namespace, while
    #   the unset control needs only the immutable consumer checkout.
    def test_an_unset_generator_selection_has_no_default(self) -> None:
        """
        Guards: Traversal regeneration refuses missing producer selection before reporting a
          generator.
        Kind: journey
        Not a type: BuiltGenerator retains the pinned producer through actual command execution,
          with source-scoped Git environment at each producer phase. A child-only environment without TSGU_DIR must exit unsuccessfully with
          attributable selection text.
        State: [regenerate-traversal-state]
        Concurrency: [regenerate-traversal-isolation]
        """
        environment = {
            key: value for key, value in os.environ.items() if key != TSGU.variable
        }
        result = self.run_script(environment)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("TSGU_DIR must name", result.stderr)
        self.assertNotIn("generator source", result.stdout)

    def test_a_missing_selected_checkout_is_refused(self) -> None:
        """
        Guards: Traversal regeneration refuses an explicitly selected missing checkout.
        Kind: journey
        Not a type: BuiltGenerator retains the pinned producer through actual command execution,
          with source-scoped Git environment at each producer phase. An owned absent path must cause the actual script to fail before any
          generator source is reported.
        State: [regenerate-traversal-state]
        Concurrency: [regenerate-traversal-isolation]
        """
        with tempfile.TemporaryDirectory() as directory:
            result = self.run_script(
                {**os.environ, TSGU.variable: str(Path(directory) / "missing")}
            )
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("traversal regeneration failed", result.stderr)
        self.assertNotIn("generator source", result.stdout)


if __name__ == "__main__":
    unittest.main()
