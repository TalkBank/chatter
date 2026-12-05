"""Regression contracts for the local-loop and candidate-CI sync check.

The recipe graphs are read from real `just --dump --dump-format json` output of
small justfiles, because the dump format is just's, not ours; everything after
that boundary is pure, and the tests compare finding values, never message
text.
"""

import json
import subprocess
import tempfile
import unittest
from pathlib import Path

import check_ci_gate_sync as sync

# Test state just-dump: a temporary directory holding one small justfile, read
#   back through the installed just's JSON dump. The dump format belongs to just,
#   so a hand-written imitation of it would test this checker against our guess.
# Test concurrency just-dump: each test creates its own temporary directory and
#   runs one just process with an explicit --justfile; nothing on disk is shared.


def graph_of(justfile: str) -> sync.RecipeGraph:
    """The admitted graph of `justfile`, through the real `just --dump`."""
    with tempfile.TemporaryDirectory() as directory:
        path = Path(directory) / "justfile"
        path.write_text(justfile, encoding="utf-8")
        dumped = subprocess.run(
            ["just", "--justfile", str(path), "--dump", "--dump-format", "json"],
            check=True,
            capture_output=True,
            text=True,
        )
    return sync.RecipeGraph(json.loads(dumped.stdout))


def names(graph: sync.RecipeGraph, *wanted: str) -> frozenset[sync.RecipeName]:
    resolved = [graph.resolve(name) for name in wanted]
    assert all(name is not None for name in resolved), wanted
    return frozenset(name for name in resolved if name is not None)


def workflow(
    jobs: str, push: str = "    branches: ['candidate/**']\n", file: str = "ci.yml"
) -> sync.Workflow:
    """A gated workflow with the given jobs block, read through the real YAML
    loader."""
    return sync.read_workflow(
        file,
        f"on:\n  push:\n{push}  pull_request:\n    branches: [main]\njobs:\n{jobs}",
    )


#: A job that sets up, skips candidate pull requests and runs the given lines.
def job(key: str, *lines: str) -> str:
    run = "".join(f"          {line}\n" for line in lines)
    return (
        f"  {key}:\n"
        f"    if: github.event_name != 'pull_request' || {sync.CANDIDATE_PR_SKIP}\n"
        f"    runs-on: ubuntu-latest\n"
        f"    steps:\n"
        f"      - uses: ./.github/actions/setup\n"
        f"      - run: |\n{run}"
    )


class RecipeGraphTests(unittest.TestCase):
    def test_follows_dependencies_with_arguments_and_body_calls(self) -> None:
        """
        Guards: The closure follows bare dependencies, dependencies with arguments to a
          private recipe and body calls, transitively, and records the private flag and the
          arguments as just reports them.
        Kind: boundary
        Not a type: RecipeGraph admits names only from the dump, but which edges a justfile
          declares, and in which spelling, is external text that only just itself can read; the
          fixture uses every spelling the real justfile does.
        State: [just-dump]
        Concurrency: [just-dump]
        """
        graph = graph_of(
            "gate:\n    just suite\n\n"
            "suite: workspace\n    just docs\n\n"
            'workspace: (_test "strict" "a" "b")\n\n'
            "_test tier *packages:\n    cargo test {{ packages }}\n\n"
            "docs:\n    cargo test --doc\n\n"
            "unreached:\n    true\n"
        )
        gate = names(graph, "gate")
        self.assertEqual(
            graph.closure(gate),
            names(graph, "gate", "suite", "workspace", "_test", "docs"),
        )
        (test,) = names(graph, "_test")
        (workspace,) = names(graph, "workspace")
        self.assertTrue(graph.recipe(test).private)
        self.assertEqual(
            graph.recipe(workspace).dependencies,
            (sync.Invocation(test, ("strict", "a", "b")),),
        )
        self.assertTrue(graph.recipe(workspace).aggregator)
        self.assertFalse(graph.recipe(test).aggregator)
        self.assertEqual(graph.undefined, frozenset())

    def test_only_a_command_starting_with_just_calls_a_recipe(self) -> None:
        """
        Guards: A recipe mentioned in an error message or comment is not a call, while a call
          nested inside a shebang body's `if` is. The real `node-types-check` prints "just
          regen" in an error message, which an earlier version read as a call.
        Kind: policy
        Not a type: The distinction lives in the bytes of one shell command line inside a
          dumped recipe body; no type over recipe names can see whether `just` began it.
        State: [just-dump]
        Concurrency: [just-dump]
        """
        graph = graph_of(
            "check:\n"
            "    #!/usr/bin/env bash\n"
            "    # see just comment-only\n"
            '    echo "  just regen" >&2\n'
            "    if true; then\n"
            "        just real\n"
            "    fi\n\n"
            "real:\n    true\n\n"
            "regen:\n    true\n"
        )
        self.assertEqual(
            graph.closure(names(graph, "check")), names(graph, "check", "real")
        )

    def test_a_call_to_an_undefined_recipe_is_recorded_not_followed(self) -> None:
        """
        Guards: A body call to a recipe the justfile does not define is recorded once in
          `undefined` and contributes no edge, so the closure neither crashes nor invents it.
        Kind: boundary
        Not a type: just accepts a body line naming any recipe, because a body is shell text;
          only reading that text against the defined names can find the dangling one.
        State: [just-dump]
        Concurrency: [just-dump]
        """
        graph = graph_of("check:\n    just missing\n    just missing\n")
        self.assertEqual(graph.undefined, frozenset({"missing"}))
        self.assertEqual(graph.closure(names(graph, "check")), names(graph, "check"))


class CommandLineTests(unittest.TestCase):
    def test_each_logical_line_is_a_call_provisioning_or_raw(self) -> None:
        """
        Guards: A `run:` script splits into logical lines (continuations joined, comments and
          blanks dropped), and each is exactly one of a recipe call, provisioning or a raw
          command; a `just` call chained to another command is raw.
        Kind: policy
        Not a type: The script is external shell text inside YAML; the closed union is the
          type for the result, and these cases pin which bytes land in which variant.
        State: none
        Concurrency: none
        """
        step = sync.Step(
            uses=None,
            run=(
                "# a comment\n"
                "just test-workspace --flag\n"
                "\n"
                "cargo install \\\n  mdbook@1 \\\n  --locked\n"
                'echo "version=1" >> "$GITHUB_OUTPUT"\n'
                "just fmt-check && rm -rf target\n"
                "cargo test --workspace\n"
            ),
        )
        self.assertEqual(
            step.commands(),
            (
                sync.JustCall("test-workspace"),
                sync.Provisioning("cargo install mdbook@1 --locked"),
                sync.Provisioning('echo "version=1" >> "$GITHUB_OUTPUT"'),
                sync.Raw("just fmt-check && rm -rf target"),
                sync.Raw("cargo test --workspace"),
            ),
        )


class WorkflowReaderTests(unittest.TestCase):
    def test_reads_the_push_trigger_under_yaml_1_2(self) -> None:
        """
        Guards: The `on:` key is read as the string "on" (YAML 1.1 reads it as True), both
          spellings of a branch list are read, a pull request's branch filter is not taken for
          the push's, and a path filter on the push is seen.
        Kind: boundary
        Not a type: The trigger is external workflow YAML; PushTrigger is the typed result, and
          these cases pin the YAML-to-value reading of the spellings this repository writes.
        State: none
        Concurrency: none
        """
        inline = sync.read_workflow(
            "a.yml", "on:\n  push:\n    branches: [main, 'candidate/**']\njobs: {}\n"
        )
        self.assertEqual(
            inline.push, sync.PushTrigger(frozenset({"main", "candidate/**"}), False)
        )
        block = sync.read_workflow(
            "b.yml",
            "on:\n  pull_request:\n    branches:\n      - 'candidate/**'\n"
            "  push:\n    branches:\n      - main\n    paths:\n      - 'book/**'\njobs: {}\n",
        )
        self.assertEqual(block.push, sync.PushTrigger(frozenset({"main"}), True))
        scheduled = sync.read_workflow(
            "c.yml", "on:\n  schedule:\n    - cron: '0 1 * * *'\n"
        )
        self.assertIsNone(scheduled.push)


class CheckTests(unittest.TestCase):
    JUSTFILE = (
        "check:\n    just fast\n    just local\n\n"
        "check-local-only:\n    just local\n\n"
        "gate:\n    just fast\n    just local\n\n"
        "fast:\n    just lint\n    just only-here\n\n"
        "lint:\n    cargo fmt --check\n\n"
        "only-here:\n    ./script\n\n"
        "local:\n    ./needs-private-input\n\n"
        "ci-extra:\n    ./more\n\n"
        "_private:\n    true\n"
    )

    def test_a_local_check_ci_never_runs_is_reported(self) -> None:
        """
        Guards: A recipe the local loop runs that no gated workflow runs, and that is not
          local-only or a preview, is one finding naming it; an aggregator whose callees are
          covered is not.
          This direction went unchecked until 2026-12-02, when a dozen gate checks ran on one
          machine only.
        Kind: policy
        Not a type: Which recipes a workflow runs is external YAML and which the local loop
          runs is external justfile text; their relation exists only once both are read.
        State: [just-dump]
        Concurrency: [just-dump]
        """
        graph = graph_of(self.JUSTFILE)
        ci = {"ci.yml": workflow(job("lint", "just lint"))}
        findings = sync.check(graph, ["ci.yml"], ci, ["local"])
        (only_here,) = names(graph, "only-here")
        self.assertEqual(findings, [sync.LocalNotRunByCi(only_here)])
        # Named as a preview of a check CI runs natively, it is covered.
        self.assertEqual(
            sync.check(graph, ["ci.yml"], ci, ["local"], ["only-here"]), []
        )

    def test_stale_local_only_entries_and_gate_gaps_are_reported(self) -> None:
        """
        Guards: A local-only entry that CI runs, a local-only entry nothing local reaches,
          and a recipe CI runs that `gate` does not, are each one finding; the one exceptions
          table cannot outlive its reason and CI cannot run what the full local run skips.
        Kind: policy
        Not a type: LOCAL_ONLY names recipes in external justfile text; whether they are still
          reached, and by whom, is known only after reading the justfile and the workflows.
        State: [just-dump]
        Concurrency: [just-dump]
        """
        graph = graph_of(self.JUSTFILE)
        ci = {
            "ci.yml": workflow(
                job("all", "just lint", "just only-here", "just local", "just ci-extra")
            )
        }
        findings = sync.check(
            graph, ["ci.yml"], ci, ["local", "ci-extra"], ci_only=["ci-extra"]
        )
        (local,) = names(graph, "local")
        (extra,) = names(graph, "ci-extra")
        self.assertEqual(
            sorted(findings, key=repr),
            sorted(
                [
                    sync.ExemptionRunByCi(sync.Exemption.LOCAL_ONLY, local),
                    sync.ExemptionUnreached(sync.Exemption.LOCAL_ONLY, extra),
                    sync.CiNotInGate(extra),
                ],
                key=repr,
            ),
        )

    def test_a_ci_check_the_everyday_loop_never_runs_is_reported(self) -> None:
        """
        Guards: A recipe a gated workflow calls that `check` does not reach is one finding
          unless CI_ONLY names it; a CI_ONLY entry that `check` now reaches, and one no gated
          workflow calls, are each one finding naming why it is stale.
          candidate/0.37.0 went red on 2026-12-04 on a one-second hook test that only `gate`
          and CI ran, so the first `just check` after the hook change could not see it.
        Kind: policy
        Not a type: Which recipes a workflow calls is external YAML and which `check` reaches
          is external justfile text; their relation exists only once both are read.
        State: [just-dump]
        Concurrency: [just-dump]
        """
        graph = graph_of(self.JUSTFILE)
        ci = {"ci.yml": workflow(job("all", "just lint", "just ci-extra"))}
        (extra,) = names(graph, "ci-extra")
        (lint,) = names(graph, "lint")
        (private,) = names(graph, "_private")
        self.assertIn(
            sync.CiNotInCheck(extra), sync.check(graph, ["ci.yml"], ci, ["local"])
        )
        listed = sync.check(graph, ["ci.yml"], ci, ["local"], ci_only=["ci-extra"])
        self.assertNotIn(sync.CiNotInCheck(extra), listed)
        stale = sync.check(
            graph, ["ci.yml"], ci, ["local"], ci_only=["ci-extra", "lint", "_private"]
        )
        self.assertIn(
            sync.CiOnlyEntryStale(lint, sync.CiOnlyStale.REACHED_BY_CHECK), stale
        )
        self.assertIn(
            sync.CiOnlyEntryStale(private, sync.CiOnlyStale.NOT_RUN_BY_CI), stale
        )

    def test_raw_commands_and_undefined_names_fail(self) -> None:
        """
        Guards: A raw command in a gated workflow is a finding, with no baseline to absorb it;
          a private recipe called by CI is a finding; and names nothing defines, from a
          workflow and from the exceptions table, are reported together in one finding.
        Kind: policy
        Not a type: The admission step mints RecipeName only for defined recipes; which names
          a workflow and the exceptions table spell is external text checked against the dump.
        State: [just-dump]
        Concurrency: [just-dump]
        """
        graph = graph_of(self.JUSTFILE)
        ci = {
            "ci.yml": workflow(
                job(
                    "all",
                    "just lint",
                    "just only-here",
                    "just nowhere",
                    "just _private",
                    "cargo test --workspace",
                )
            )
        }
        findings = sync.check(graph, ["ci.yml"], ci, ["local", "gone"])
        (private,) = names(graph, "_private")
        self.assertEqual(findings[0], sync.UndefinedRecipes(("gone", "nowhere")))
        self.assertIn(
            sync.RawCommand("ci.yml", "all", "cargo test --workspace"), findings
        )
        self.assertIn(sync.PrivateRecipeInCi("ci.yml", private), findings)

    def test_triggers_and_jobs_of_a_gated_workflow_are_held_to_the_gate(self) -> None:
        """
        Guards: A gated workflow whose candidate push is path-filtered, one with no candidate
          push, a missing gated workflow, a job without the candidate pull-request skip and a
          job that runs `just` without the setup action are each one finding.
        Kind: policy
        Not a type: Triggers, job conditions and setup steps are external workflow YAML whose
          meaning GitHub decides at run time; only reading them can hold them to the rule.
        State: [just-dump]
        Concurrency: [just-dump]
        """
        graph = graph_of(self.JUSTFILE)
        bare_job = (
            "  bare:\n    runs-on: ubuntu-latest\n    steps:\n      - run: just lint\n"
        )
        workflows = {
            "ci.yml": workflow(
                job("all", "just lint", "just only-here") + bare_job,
                push="    branches: ['candidate/**']\n    paths-ignore: ['docs/**']\n",
            ),
            "other.yml": workflow(
                job("x", "just lint"), push="    branches: [main]\n", file="other.yml"
            ),
        }
        findings = sync.check(
            graph, ["ci.yml", "other.yml", "gone.yml"], workflows, ["local"]
        )
        self.assertEqual(
            findings,
            [
                sync.CandidateTriggerFiltered("ci.yml"),
                sync.CandidatePullRequestNotSkipped("ci.yml", "bare"),
                sync.JobWithoutSetup("ci.yml", "bare"),
                sync.NoCandidateTrigger("other.yml"),
                sync.MissingWorkflow("gone.yml"),
            ],
        )


class ProvisioningTests(unittest.TestCase):
    def test_reads_package_lines_and_skips_comments_and_blanks(self) -> None:
        """
        Guards: Package listing retains declared names and excludes blank or commented entries.
        Kind: boundary
        Not a type: Package-file interpretation is a pure external-text boundary. Raw package
          names, comments and a comment containing the actual WebKit marker must preserve the
          installer-aligned byte interpretation.
        State: none
        Concurrency: none
        """
        listed = sync.listed_packages(
            "# owner of the list\nlibwebkit2gtk-4.1-dev\n\npkg-config\n"
        )
        self.assertEqual(listed, ["libwebkit2gtk-4.1-dev", "pkg-config"])
        commented = sync.listed_packages("# libwebkit2gtk-4.1-dev\npkg-config\n")
        self.assertEqual(commented, ["pkg-config"])

    def test_the_setup_action_must_install_just_and_the_library_list_has_one_owner(
        self,
    ) -> None:
        """
        Guards: A setup action without a taiki-e step installing `just`, an owner file that
          lists no WebKit package, and a workflow naming the libraries inline are each one
          finding; GitHub's runners ship no `just`, so a missing install fails only in CI.
        Kind: policy
        Not a type: The action and the package list are external YAML and text read by the
          runner; which step installs which tool is decided by their bytes, not by our types.
        State: none
        Concurrency: none
        """
        installs = (
            "runs:\n  using: composite\n  steps:\n"
            "    - uses: taiki-e/install-action@v2\n      with:\n        tool: just\n"
        )
        inline = sync.read_workflow(
            "deps.yml",
            "on: push\njobs:\n  a:\n    steps:\n      - run: apt-get install libwebkit2gtk-4.1-dev\n",
        )
        self.assertEqual(
            sync.provisioning_findings({}, "libwebkit2gtk-4.1-dev\n", installs), []
        )
        self.assertEqual(
            sync.provisioning_findings(
                {"deps.yml": inline},
                "pkg-config\n",
                installs.replace("just", "nextest"),
            ),
            [
                sync.TauriOwnerLacksMarker(),
                sync.TauriListInline("deps.yml"),
                sync.SetupLacksJust(),
            ],
        )


if __name__ == "__main__":
    unittest.main()
