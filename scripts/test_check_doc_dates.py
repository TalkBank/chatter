#!/usr/bin/env python3
"""Exercise date admission before committing or squashing real Git changes."""

from __future__ import annotations

import datetime
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

from git_test_support import git, git_environment
from check_doc_dates import date_claim, HandwrittenDate, InvalidDateHeader


class ProspectiveDates(unittest.TestCase):
    def setUp(self) -> None:
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        scripts = self.root / "scripts"
        scripts.mkdir()
        self.script = scripts / "check_doc_dates.py"
        shutil.copyfile(Path(__file__).with_name("check_doc_dates.py"), self.script)
        self.page = self.root / "a page.md"
        self.page.write_text("# Page\n\n**Last modified:** 2020-01-01\n")
        git(["init", "-q", "-b", "main"], self.root)
        git(["add", "."], self.root)
        git(["commit", "-qm", "published"], self.root, date="2020-01-01")
        git(["branch", "published"], self.root)
        git(["config", "branch.main.remote", "."], self.root)
        git(["config", "branch.main.merge", "refs/heads/published"], self.root)

    def check(self, *args: str) -> subprocess.CompletedProcess[str]:
        return subprocess.run(
            [sys.executable, str(self.script), *args],
            cwd=self.root,
            env=git_environment(),
            capture_output=True,
            text=True,
            check=False,
        )

    # Test concurrency check-doc-dates-isolation: each test owns its repository and explicit child
    #   Git environment with system/global config and inherited repository variables isolated. Hook
    #   files and any soft reset belong only to that disposable repository. No parent environment or
    #   user checkout is mutated.
    # Test state check-doc-dates-state: each journey owns a real temporary repository copied
    #   checker and fixed old commit history. Real native index worktree branch hook and squash
    #   behavior requires Git. Date-repair steps observe the current local day used by the actual
    #   child policy.
    def test_pending_files_are_checked_before_commit_and_deleted_files_are_skipped(
        self,
    ) -> None:
        """
        Guards: Prospective checks observe edited and new files while dropping deleted documents.
        Kind: journey
        Not a type: DateClaim admits source metadata before prospective policy, and Snapshot
          distinguishes index from worktree observations. Native journeys retain actual Git history
          and child-reported outcomes. Actual worktree changes date repair and deletion must move
          the child report through stale and successful outcomes.
        State: [check-doc-dates-state]
        Concurrency: [check-doc-dates-isolation]
        """
        self.assertEqual(self.check("--prospective").returncode, 0)
        self.page.write_text(self.page.read_text() + "\nEdited.\n")
        new = self.root / "new page.md"
        new.write_text("# New\n\n**Last modified:** 2020-01-01\n")
        result = self.check("--prospective")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("STALE: a page.md", result.stderr)
        self.assertIn("STALE: new page.md", result.stderr)
        today = datetime.datetime.now().astimezone().date().isoformat()
        self.page.write_text(self.page.read_text().replace("2020-01-01", today))
        new.write_text(new.read_text().replace("2020-01-01", today))
        self.assertEqual(self.check("--prospective").returncode, 0)
        self.page.unlink()
        self.assertEqual(self.check("--prospective").returncode, 0)

    def test_clean_unpublished_commit_is_checked_for_its_future_squash(self) -> None:
        """
        Guards: Prospective review includes an unpublished clean commit against its upstream.
        Kind: journey
        Not a type: DateClaim admits source metadata before prospective policy, and Snapshot
          distinguishes index from worktree observations. Native journeys retain actual Git history
          and child-reported outcomes. A real old-dated unpublished commit must pass committed
          history review and fail the future-squash view.
        State: [check-doc-dates-state]
        Concurrency: [check-doc-dates-isolation]
        """
        self.page.write_text(self.page.read_text() + "\nUnpublished.\n")
        git(["add", "."], self.root)
        git(["commit", "-qm", "unpublished"], self.root, date="2020-01-01")
        self.assertEqual(self.check().returncode, 0)
        result = self.check("--prospective")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("STALE: a page.md", result.stderr)

    def test_index_commit_does_not_redate_untouched_unpublished_documents(self) -> None:
        """
        Guards: Index-only review excludes untouched unpublished documents from the current staged
          scope.
        Kind: journey
        Not a type: DateClaim admits source metadata before prospective policy, and Snapshot
          distinguishes index from worktree observations. Native journeys retain actual Git history
          and child-reported outcomes. An actual unrelated staged code change must pass the index
          view while the broader future-squash view still flags the old page.
        State: [check-doc-dates-state]
        Concurrency: [check-doc-dates-isolation]
        """
        self.page.write_text(self.page.read_text() + "\nUnpublished.\n")
        git(["add", "."], self.root)
        git(["commit", "-qm", "unpublished"], self.root, date="2020-01-01")
        hook = self.root / ".git" / "hooks" / "pre-commit"
        shutil.copyfile(
            Path(__file__).resolve().parents[1] / ".githooks/pre-commit", hook
        )
        hook.chmod(0o755)
        (self.root / "code.txt").write_text("unrelated change\n")
        git(["add", "code.txt"], self.root)
        self.assertEqual(
            self.check("--prospective", "--snapshot", "index").returncode, 0
        )
        git(["commit", "-qm", "ordinary checkpoint"], self.root)
        self.assertNotEqual(self.check("--prospective").returncode, 0)

    def test_detached_ci_checks_committed_history_without_redating_it(self) -> None:
        """
        Guards: Detached prospective review uses actual committed history without inventing a new
          edit.
        Kind: journey
        Not a type: DateClaim admits source metadata before prospective policy, and Snapshot
          distinguishes index from worktree observations. Native journeys retain actual Git history
          and child-reported outcomes. An actual detached HEAD must pass with its matching committed
          manual date.
        State: [check-doc-dates-state]
        Concurrency: [check-doc-dates-isolation]
        """
        git(["checkout", "--detach", "-q"], self.root)
        self.assertEqual(self.check("--prospective").returncode, 0)

    def test_commit_hooks_preserve_optional_local_protocol(self) -> None:
        """
        Guards: Real Git hooks preserve default success local argument forwarding and local refusal.
        Kind: journey
        Not a type: DateClaim admits source metadata before prospective policy, and Snapshot
          distinguishes index from worktree observations. Native journeys retain actual Git history
          and child-reported outcomes. One real hook pair must first accept stale metadata without
          local handlers then deliver zero and one arguments and propagate the installed handler
          refusal.
        State: [check-doc-dates-state]
        Concurrency: [check-doc-dates-isolation]
        """
        hooks = self.root / ".git" / "hooks"
        for name in ("pre-commit", "commit-msg"):
            hook = hooks / name
            shutil.copyfile(
                Path(__file__).resolve().parents[1] / ".githooks" / name, hook
            )
            hook.chmod(0o755)
        self.page.write_text(
            self.page.read_text() + "\nStale manual date remains explicit.\n"
        )
        (self.root / "sample.rs").write_text("fn main() {}\n")
        git(["add", "."], self.root)
        git(["commit", "-qm", "feat!: explicit review checkpoint"], self.root)
        hooks = self.root / ".git" / "hooks"
        for name in ("pre-commit", "commit-msg"):
            hook = hooks / name
            shutil.copyfile(
                Path(__file__).resolve().parents[1] / ".githooks" / name, hook
            )
            hook.chmod(0o755)
            local = hooks / f"{name}.local"
            local.write_text(
                f'#!/bin/sh\nprintf "%s\\n" "$#" > .git/{name}-argc\n'
                f'printf "%s\\n" "$@" > .git/{name}-args\n'
                "exit 0\n"
            )
            local.chmod(0o755)
        self.page.write_text(self.page.read_text() + "\nExplicitly reviewed edit.\n")
        git(["add", "."], self.root)
        git(["commit", "-qm", "local protocol"], self.root)
        self.assertEqual((self.root / ".git/pre-commit-argc").read_text(), "0\n")
        self.assertEqual((self.root / ".git/commit-msg-argc").read_text(), "1\n")
        self.assertEqual(
            (self.root / ".git/commit-msg-args").read_text(), ".git/COMMIT_EDITMSG\n"
        )
        # A contributor-owned hook's refusal must still reach Git unchanged.
        local = hooks / "pre-commit.local"
        local.write_text("#!/bin/sh\nexit 23\n")
        self.page.write_text(self.page.read_text() + "\nAnother edit.\n")
        git(["add", "."], self.root)
        with self.assertRaises(subprocess.CalledProcessError):
            git(["commit", "-qm", "local refusal"], self.root)

    def test_unstaged_repair_cannot_mask_stale_staged_content(self) -> None:
        """
        Guards: A worktree date repair cannot authorize an older staged snapshot.
        Kind: journey
        Not a type: DateClaim admits source metadata before prospective policy, and Snapshot
          distinguishes index from worktree observations. Native journeys retain actual Git history
          and child-reported outcomes. Actual staged old bytes must remain stale until the repaired
          header is staged and committed.
        State: [check-doc-dates-state]
        Concurrency: [check-doc-dates-isolation]
        """
        self.page.write_text(self.page.read_text() + "\nStaged change.\n")
        git(["add", "."], self.root)
        today = datetime.datetime.now().astimezone().date().isoformat()
        self.page.write_text(self.page.read_text().replace("2020-01-01", today))
        result = self.check("--prospective", "--snapshot", "index")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("prospective commit", result.stderr)
        git(["add", "."], self.root)
        git(["commit", "-qm", "admitted staged header"], self.root)
        self.assertEqual(self.check().returncode, 0)

    def test_baseline_does_not_excuse_a_new_edit(self) -> None:
        """
        Guards: Historical date debt cannot excuse a newly edited baseline document.
        Kind: journey
        Not a type: DateClaim admits source metadata before prospective policy, and Snapshot
          distinguishes index from worktree observations. Native journeys retain actual Git history
          and child-reported outcomes. An actual baseline page must pass before a new worktree edit
          and then produce its exact stale finding.
        State: [check-doc-dates-state]
        Concurrency: [check-doc-dates-isolation]
        """
        self.page.write_text("# Page\n\n**Last modified:** 2019-01-01\n")
        (self.root / "scripts/doc-dates-baseline.txt").write_text("a page.md\n")
        git(["add", "."], self.root)
        git(["commit", "-qm", "old backlog"], self.root, date="2020-01-01")
        git(["branch", "-f", "published"], self.root)
        self.assertEqual(self.check("--prospective").returncode, 0)
        self.page.write_text(self.page.read_text() + "\nNew edit.\n")
        result = self.check("--prospective")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("STALE: a page.md", result.stderr)

    def test_git_history_metadata_survives_a_real_squash_without_restamping(
        self,
    ) -> None:
        """
        Guards: Git-owned header metadata survives a content-preserving history rewrite.
        Kind: journey
        Not a type: DateClaim admits source metadata before prospective policy, and Snapshot
          distinguishes index from worktree observations. Native journeys retain actual Git history
          and child-reported outcomes. The actual Git-history URL commit soft reset and squash must
          retain successful metadata checks through real hook invocation.
        State: [check-doc-dates-state]
        Concurrency: [check-doc-dates-isolation]
        """
        self.page.write_text(
            "# Page\n\n**Last modified:** [Git history]"
            "(https://github.com/TalkBank/chatter/commits/main/a%20page.md)\n"
        )
        git(["add", "."], self.root)
        git(["commit", "-qm", "metadata owner"], self.root, date="2020-01-01")
        hook = self.root / ".git" / "hooks" / "pre-commit"
        shutil.copyfile(
            Path(__file__).resolve().parents[1] / ".githooks/pre-commit", hook
        )
        hook.chmod(0o755)
        self.assertEqual(self.check("--prospective").returncode, 0)
        git(["reset", "--soft", "published"], self.root)
        git(["commit", "-qm", "content-preserving squash"], self.root)
        self.assertEqual(self.check().returncode, 0)

    def test_a_rendered_chapter_uses_its_page_metadata(self) -> None:
        """
        Guards: Rendered chapters and the unrendered summary use their own supported publication
          metadata.
        Kind: journey
        Not a type: DateClaim admits source metadata before prospective policy, and Snapshot
          distinguishes index from worktree observations. Native journeys retain actual Git history
          and child-reported outcomes. Actual nested introduction and SUMMARY files must distinguish
          page placeholders from the summary HTML history link through the command adapter.
        State: [check-doc-dates-state]
        Concurrency: [check-doc-dates-isolation]
        """
        book = self.root / "book/src"
        book.mkdir(parents=True)
        chapter = book / "introduction.md"
        chapter.write_text(
            "# Intro\n\n**Book last changed:** {{git-dates:book}}\n"
            "**This page last changed:** {{git-dates:page}}\n"
        )
        self.assertEqual(self.check("--prospective").returncode, 0)
        summary = book / "SUMMARY.md"
        summary.write_text("# Summary\n\n**Last modified:** {{git-dates:page}}\n")
        self.assertNotEqual(self.check("--prospective").returncode, 0)
        summary.write_text(
            '# Summary\n\n**Last modified:** <a href="https://github.com/TalkBank/'
            'chatter/commits/main/book/src/SUMMARY.md">Git history</a>\n'
        )
        self.assertEqual(self.check("--prospective").returncode, 0)


class HeaderClaimTests(unittest.TestCase):
    def test_a_placeholder_example_cannot_excuse_an_edited_manual_header(self) -> None:
        """
        Guards: A body placeholder leaves an authored manual header classified as handwritten.
        Kind: policy
        Not a type: DateClaim is a closed immutable handwritten publication or invalid observation
          admitted from the actual document path and header. Pure claim policy consumes those values
          before any Git effect. The exact 2020 header plus a body example must retain its calendar
          date instead of acquiring Git-publication authority.
        State: none
        Concurrency: none
        """
        actual = date_claim(
            "a page.md",
            "# Page\n\n**Last modified:** 2020-01-01\n\nExample: {{git-dates:page}}\n",
        )
        self.assertEqual(actual, HandwrittenDate(datetime.date(2020, 1, 1)))

    def test_a_history_link_must_name_the_document_it_dates(self) -> None:
        """
        Guards: Git-history metadata must name the document whose header carries it.
        Kind: boundary
        Not a type: DateClaim is a closed immutable handwritten publication or invalid observation
          admitted from the actual document path and header. Pure claim policy consumes those values
          before any Git effect. The raw other.md link on a page.md source must produce
          InvalidDateHeader at admission.
        State: none
        Concurrency: none
        """
        actual = date_claim(
            "a page.md",
            "# Page\n\n**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/other.md)\n",
        )
        self.assertIsInstance(actual, InvalidDateHeader)

    def test_a_book_date_placeholder_is_not_a_nonbook_date(self) -> None:
        """
        Guards: A rendered-book placeholder cannot authorize a nonbook document date.
        Kind: policy
        Not a type: DateClaim is a closed immutable handwritten publication or invalid observation
          admitted from the actual document path and header. Pure claim policy consumes those values
          before any Git effect. The page placeholder in a page.md header must be refused by the
          source-path policy.
        State: none
        Concurrency: none
        """
        actual = date_claim(
            "a page.md", "# Page\n\n**Last modified:** {{git-dates:page}}\n"
        )
        self.assertIsInstance(actual, InvalidDateHeader)


if __name__ == "__main__":
    unittest.main()
