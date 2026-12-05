"""The two decisions `just release` makes itself, tested as pure functions.

Everything else the command does is delegated to checks that own their rules
and have their own tests (sync-app-version, the gate receipts, the pre-push
hook, require-green-workflows.sh, release-tag.sh). What is left here is which
phase an observed repository is in, and when to stop waiting for CI.
"""

import unittest
from dataclasses import replace

import release
from release import Commit, Observation, Version

HEAD = Commit("a" * 40)
OLDER = Commit("b" * 40)
VERSION = Version("1.2.3")


# A repository one release commit ahead of GitHub's main, tree clean; each case
# below changes only what it is about with `replace`.
BASE = Observation(
    version=VERSION,
    head=HEAD,
    head_version="1.2.3",
    origin_main=OLDER,
    remote_tag=None,
    dirty=frozenset(),
)


def run(
    path: str, status: str, conclusion: str | None, started: str, event: str = "push"
) -> dict[str, object]:
    """One Actions run, with only the fields the GitHub runs API gives that the decision reads."""
    return {
        "path": f".github/workflows/{path}",
        "status": status,
        "conclusion": conclusion,
        "run_started_at": started,
        "event": event,
        "html_url": f"https://example.test/{path}/{started}",
    }


class ReleaseDecisions(unittest.TestCase):
    def test_the_phase_is_read_back_from_the_repository_or_refused(self) -> None:
        """
        Guards: A rerun after an interruption resumes at the phase git and GitHub show,
          and refuses rather than guesses when the repository fits no phase: edits other
          than the CHANGELOG before the bump would be swept into the release commit, and a
          tag already on another commit must never be moved.
        Kind: policy
        Not a type: The observation is read from git and GitHub at run time; the phase
          types exist only after this decision admits it.
        State: none
        Concurrency: none
        """
        self.assertEqual(
            release.classify(
                replace(BASE, head_version="1.2.2", dirty=frozenset({"CHANGELOG.md"}))
            ),
            release.Unreleased(VERSION, HEAD),
        )
        with self.assertRaises(release.ReleaseRefused):
            release.classify(
                replace(
                    BASE,
                    head_version="1.2.2",
                    dirty=frozenset({"CHANGELOG.md", "src/x.rs"}),
                )
            )
        self.assertEqual(release.classify(BASE), release.Committed(VERSION, HEAD))
        with self.assertRaises(release.ReleaseRefused):
            release.classify(replace(BASE, dirty=frozenset({"CHANGELOG.md"})))
        self.assertEqual(
            release.classify(replace(BASE, origin_main=HEAD)),
            release.OnMain(VERSION, HEAD),
        )
        self.assertEqual(
            release.classify(replace(BASE, origin_main=HEAD, remote_tag=HEAD)),
            release.Tagged(VERSION, HEAD),
        )
        with self.assertRaises(release.ReleaseRefused):
            release.classify(replace(BASE, origin_main=HEAD, remote_tag=OLDER))

    def test_waiting_ends_at_the_first_red_workflow_or_when_all_are_green(self) -> None:
        """
        Guards: The wait stops on the first finished red workflow instead of holding it behind
          a slower sibling, keeps waiting while any run of a workflow is unfinished, and
          ignores pull-request runs, which skip every job and conclude success.
          On 2026-12-04 a red CI run sat unseen for minutes because the watch had died.
        Kind: policy
        Not a type: The runs are GitHub's JSON for one commit, fetched while they change.
        State: none
        Concurrency: none
        """
        gated = ("ci.yml", "cross-platform.yml")
        self.assertEqual(
            release.gate_progress([run("ci.yml", "completed", "success", "1")], gated),
            release.Waiting(("cross-platform.yml",)),
        )
        red = run("ci.yml", "completed", "failure", "1")
        self.assertEqual(
            release.gate_progress(
                [red, run("cross-platform.yml", "in_progress", None, "1")], gated
            ),
            release.Failed("ci.yml", "failure", "https://example.test/ci.yml/1"),
        )
        rerun = [
            red,
            run("ci.yml", "queued", None, "2"),
            run("cross-platform.yml", "completed", "success", "1"),
        ]
        self.assertEqual(
            release.gate_progress(rerun, gated), release.Waiting(("ci.yml",))
        )
        green = [
            red,
            run("ci.yml", "completed", "success", "2"),
            run("cross-platform.yml", "completed", "success", "1"),
            run("ci.yml", "completed", "skipped", "3", event="pull_request"),
        ]
        self.assertEqual(release.gate_progress(green, gated), release.Passed())


if __name__ == "__main__":
    unittest.main()
