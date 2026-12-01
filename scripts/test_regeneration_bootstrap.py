"""Exercise regeneration's build boundary without modifying checkout inputs."""

from pathlib import Path
import subprocess
import unittest


ROOT = Path(__file__).resolve().parents[1]


class RegenerationBootstrapTests(unittest.TestCase):
    # Test concurrency regeneration-bootstrap-isolation: children use the immutable source
    #   checkout and captured output. Commands are sequential and the Cargo metadata query runs
    #   independently of artifact-producing builds.
    # Test state regeneration-bootstrap-state: read-only just dry-run children expose recipe
    #   expansion. One offline Cargo tree query exposes resolved dependency edges. No generator
    #   build or publication occurs.
    def test_regen_runs_producers_once_before_compiled_consumers(self) -> None:
        """
        Guards: The regeneration recipe orders each producer before its compiled consumers and
          bootstraps model sources once.
        Kind: contract
        Not a type: ConsumerInputs and pinned producer owners carry successful bootstrap products
          into compiled consumers. These contracts inspect the actual task/dependency graph exposed
          by the installed tools. Actual just dry-run expansion must place producers before consumers
          and run the shared model-source producer once.
        State: [regeneration-bootstrap-state]
        Concurrency: [regeneration-bootstrap-isolation]
        """
        result = subprocess.run(
            ["just", "--dry-run", "regen"],
            cwd=ROOT,
            text=True,
            capture_output=True,
            check=True,
        )
        commands = result.stderr
        ordered = [
            "validate_symbol_registry.js",
            "generate_grammar.py",
            "--bin gen_form_markers",
            "--bin model_sources_gen",
            "generate-node-types.js",
            "check_chat_manual_anchors.py",
            "regenerate_traversal.py",
            "generate_chat_file_schema",
            "--bin spec_gen",
            "--bin audit_check_parity",
        ]
        positions = [commands.index(command) for command in ordered]
        self.assertEqual(positions, sorted(positions))
        self.assertEqual(commands.count("--bin model_sources_gen"), 1)

    def test_standalone_spec_generation_bootstraps_before_runtime_build(self) -> None:
        """
        Guards: Standalone spec generation writes model sources before compiling its runtime
          consumer.
        Kind: contract
        Not a type: ConsumerInputs and pinned producer owners carry successful bootstrap products
          into compiled consumers. These contracts inspect the actual task/dependency graph exposed
          by the installed tools. Actual just dependency expansion must place model_sources_gen
          before spec_gen.
        State: [regeneration-bootstrap-state]
        Concurrency: [regeneration-bootstrap-isolation]
        """
        result = subprocess.run(
            ["just", "--dry-run", "spec-gen"],
            cwd=ROOT,
            text=True,
            capture_output=True,
            check=True,
        )
        self.assertLess(
            result.stderr.index("--bin model_sources_gen"),
            result.stderr.index("--bin spec_gen"),
        )

    def test_source_generator_does_not_link_the_production_model(self) -> None:
        """
        Guards: Core source generation retains a dependency boundary independent of live model and
          parser crates.
        Kind: contract
        Not a type: ConsumerInputs and pinned producer owners carry successful bootstrap products
          into compiled consumers. These contracts inspect the actual task/dependency graph exposed
          by the installed tools. Offline Cargo dependency resolution must exclude talkbank-model
          and talkbank-parser from the actual generators normal-edge graph.
        State: [regeneration-bootstrap-state]
        Concurrency: [regeneration-bootstrap-isolation]
        """
        result = subprocess.run(
            [
                "cargo",
                "tree",
                "--offline",
                "--manifest-path",
                "spec/Cargo.toml",
                "-p",
                "generators",
                "--edges",
                "normal",
                "--prefix",
                "none",
            ],
            cwd=ROOT,
            text=True,
            # Keep dependency-resolution diagnostics in the test runner's
            # captured stderr; CalledProcessError alone omits that evidence.
            stdout=subprocess.PIPE,
            check=True,
        )
        packages = {line.split()[0] for line in result.stdout.splitlines() if line}
        self.assertNotIn("talkbank-model", packages)
        self.assertNotIn("talkbank-parser", packages)


if __name__ == "__main__":
    unittest.main()
