"""Contracts for the decision whether `just check` runs `just cross-build`."""

import subprocess
import tempfile
import unittest
from pathlib import Path, PurePosixPath

import cross_build_needed as needed
from check_platform_allowlist import Allowlist

ALLOWLIST = Allowlist.parse(
    "crates/send2clan/  # native bridge\n"
    "crates/talkbank-cache/src/cache_utils.rs  # Unix OsStr\n"
)


def paths(*names: str) -> tuple[PurePosixPath, ...]:
    return tuple(PurePosixPath(name) for name in names)


class DecideTests(unittest.TestCase):
    def test_runs_for_allowlisted_files_and_manifests_and_skips_otherwise(self) -> None:
        """
        Guards: A change touching a file or directory on the platform allowlist, or any
          Cargo.toml or Cargo.lock, runs the cross-build; a change touching neither skips it;
          a change that cannot be bounded runs it.
        Kind: policy
        Not a type: The decision is a policy over repository paths that git reports at run
          time; Run, Skip and Unbounded are its types, and these cases pin which paths fall
          on which side of the rule.
        State: none
        Concurrency: none
        """
        self.assertEqual(
            needed.decide(paths("crates/send2clan/src/lib.rs"), ALLOWLIST),
            needed.Run("crates/send2clan/src/lib.rs is on the platform allowlist"),
        )
        self.assertEqual(
            needed.decide(paths("crates/talkbank-model/Cargo.toml"), ALLOWLIST),
            needed.Run("crates/talkbank-model/Cargo.toml changed"),
        )
        self.assertIsInstance(
            needed.decide(paths("Cargo.lock", "book/src/x.md"), ALLOWLIST), needed.Run
        )
        self.assertIsInstance(
            needed.decide(
                paths("crates/talkbank-cache/src/lib.rs", "justfile"), ALLOWLIST
            ),
            needed.Skip,
        )
        self.assertIsInstance(
            needed.decide(needed.Unbounded("no merge base"), ALLOWLIST), needed.Run
        )


# Test state cross-build-repo: a temporary git repository whose `origin/main`
#   is a local ref to its first commit, then one commit, one unstaged edit and
#   one untracked file on top; real git is the thing whose report is measured.
# Test concurrency cross-build-repo: each test owns its temporary directory and
#   runs git with `-C`, so no working directory or repository is shared.
class ChangedPathsTests(unittest.TestCase):
    def test_counts_commits_since_the_merge_base_edits_and_untracked_files(
        self,
    ) -> None:
        """
        Guards: The change is everything since the merge base with origin/main: a later
          commit, an unstaged edit and an untracked file all count; an ignored file and an
          unchanged file do not; with no origin/main the change is unbounded.
        Kind: boundary
        Not a type: Which files differ is git's report about a working tree on disk; no
          type over paths can know it, so a real repository is measured.
        State: [cross-build-repo]
        Concurrency: [cross-build-repo]
        """
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)

            def git(*args: str) -> None:
                subprocess.run(
                    ["git", "-C", str(root), *args], check=True, capture_output=True
                )

            git("init", "-q", "-b", "work")
            git("config", "user.name", "Test")
            git("config", "user.email", "test@example.invalid")
            (root / ".gitignore").write_text("ignored.txt\n")
            (root / "same.txt").write_text("same\n")
            (root / "edited.txt").write_text("old\n")
            git("add", "-A")
            git("commit", "-qm", "base")
            self.assertIsInstance(needed.changed_paths(root), needed.Unbounded)
            git("update-ref", "refs/remotes/origin/main", "HEAD")
            (root / "committed.txt").write_text("new\n")
            git("add", "committed.txt")
            git("commit", "-qm", "later")
            (root / "edited.txt").write_text("new\n")
            (root / "untracked.txt").write_text("new\n")
            (root / "ignored.txt").write_text("new\n")
            self.assertEqual(
                needed.changed_paths(root),
                paths("committed.txt", "edited.txt", "untracked.txt"),
            )


if __name__ == "__main__":
    unittest.main()
