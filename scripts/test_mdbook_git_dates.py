#!/usr/bin/env python3
"""Tests for `mdbook_git_dates.py`, at the seam mdBook actually uses.

Native contracts exercise current mdBook JSON, Git history, rendered HTML and
book.toml command resolution. Pure rendering and renderer policy use admitted
values, without Git setup or process-global patching.

Run: `uv run --locked --project scripts python -m unittest scripts/test_mdbook_git_dates.py`
"""

from __future__ import annotations

import json
import shlex
import subprocess
import sys
import tempfile
import tomllib
import unittest
from dataclasses import dataclass
from pathlib import Path
from typing import assert_never

from git_test_support import git, git_environment
import mdbook_git_dates as dates

SCRIPT = Path(__file__).resolve().with_name("mdbook_git_dates.py")
REPO_ROOT = SCRIPT.resolve().parents[1]
BOOK_ROOT = REPO_ROOT / "book"
BOOK_TOML = BOOK_ROOT / "book.toml"
REPO_URL = "https://example.invalid/repo"

FIRST_DATE = "2026-01-10"
SECOND_DATE = "2026-02-20"


def make_repo(root: Path) -> Path:
    """A repo whose book/src has introduction.md committed first and ch.md later.

    So the page date of introduction.md is FIRST_DATE while the book date is
    SECOND_DATE: the very divergence the preprocessor exists to show.
    """
    src = root / "book" / "src"
    src.mkdir(parents=True)
    git(["init", "-q", "-b", "main"], root)
    (src / "introduction.md").write_text(
        "# Intro\n\n**Book:** {{git-dates:book}}\n**Page:** {{git-dates:page}}\n",
        encoding="utf-8",
    )
    git(["add", "."], root)
    git(["commit", "-q", "-m", "intro"], root, date=FIRST_DATE)
    (src / "ch.md").write_text("# Ch\n\nbody\n", encoding="utf-8")
    git(["add", "."], root)
    git(["commit", "-q", "-m", "chapter"], root, date=SECOND_DATE)
    return root / "book"


def chapter(name: str, source_path: str | None, content: str) -> dict[str, object]:
    return {
        "Chapter": {
            "name": name,
            "content": content,
            "number": None,
            "sub_items": [],
            "path": source_path,
            "source_path": source_path,
            "parent_names": [],
        }
    }


def wire(
    book_root: Path,
    items: list[dict[str, object]],
    repo_url: str | None = REPO_URL,
) -> str:
    """The current mdBook 0.5 `[context, book]` payload."""
    html: dict[str, object] = (
        {} if repo_url is None else {"git-repository-url": repo_url}
    )
    ctx: dict[str, object] = {
        "root": str(book_root),
        "config": {"book": {"title": "T", "src": "src"}, "output": {"html": html}},
        "renderer": "html",
        "mdbook_version": "0.5.4",
    }
    book: dict[str, object] = {"items": items}
    return json.dumps([ctx, book])


def run(book_root: Path, payload: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [sys.executable, str(SCRIPT)],
        cwd=book_root,
        input=payload,
        env=git_environment(),
        capture_output=True,
        text=True,
        check=False,
    )


def chapters_of(output: str) -> list[dict[str, object]]:
    """Chapter objects from the script's output, in document order, any layout."""
    book = json.loads(output)
    items = book["items"]
    return [item["Chapter"] for item in items if isinstance(item, dict)]


class Preprocess(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        self.book_root = make_repo(self.root)
        self.src = self.book_root / "src"
        self.intro_hash = git(
            ["log", "-1", "--format=%h", "--", "introduction.md"], self.src
        )
        self.book_hash = git(["log", "-1", "--format=%h", "--", "."], self.src)

    def payload(self, repo_url: str | None = REPO_URL) -> str:
        items = [
            chapter(
                "Intro", "introduction.md", (self.src / "introduction.md").read_text()
            ),
            chapter("Ch", "ch.md", (self.src / "ch.md").read_text()),
            chapter("Draft", None, ""),
        ]
        return wire(self.book_root, items, repo_url)

    # Test concurrency mdbook-git-dates-isolation: each native fixture owns its directory and
    #   child environment; no process-global environment mutation.
    # Test state mdbook-git-dates-state: per-test temporary Git trees have fixed identities/dates
    #   and controlled Git environment; wiring positive reads the actual book configuration, and
    #   negative owns an isolated temporary cwd.
    def test_substitutes_current_protocol_dates_and_refuses_obsolete_layout(
        self,
    ) -> None:
        """
        Guards: current mdBook items retain independent page/book Git dates and drafts, while
          sections is refused
        Kind: journey
        Not a type: AdmittedBook establishes current tagged chapter shape once; SourceChapter
          carries content and its exact source into stamping. Native JSON bytes, Git path history
          and rendered footer text remain external.
        State: [mdbook-git-dates-state]
        Concurrency: [mdbook-git-dates-isolation]
        """
        result = run(self.book_root, self.payload())
        self.assertEqual(result.returncode, 0, result.stderr)
        intro, ch, draft = chapters_of(result.stdout)
        page = f"{FIRST_DATE} (commit [{self.intro_hash}]({REPO_URL}/commit/{self.intro_hash}))"
        book = f"{SECOND_DATE} (commit [{self.book_hash}]({REPO_URL}/commit/{self.book_hash}))"
        self.assertIn(f"**Book:** {book}\n**Page:** {page}\n", str(intro["content"]))
        self.assertNotIn("{{git-dates:", str(intro["content"]))
        footer = f"<small>This page last changed: {page}. The whole book last changed: {book}.</small>"
        self.assertTrue(str(intro["content"]).endswith(f"\n\n---\n\n{footer}\n"))
        # The chapter committed in the later commit dates the same as the book.
        self.assertTrue(
            str(ch["content"]).endswith(
                f"\n\n---\n\n<small>This page last changed: {book}. The whole book last changed: {book}.</small>\n"
            )
        )
        # A draft chapter has no source file and is left exactly as it came.
        self.assertEqual(draft["content"], "")

        ctx, book = json.loads(self.payload())
        obsolete = json.dumps([ctx, {"sections": book["items"]}])
        refusal = run(self.book_root, obsolete)
        self.assertNotEqual(refusal.returncode, 0)
        self.assertIn("current mdBook", refusal.stderr)

    def test_a_never_committed_page_says_so_instead_of_inventing_a_date(self) -> None:
        """
        Guards: uncommitted source emits explicit absence while committed book history survives
        Kind: contract
        Not a type: AdmittedBook establishes current tagged chapter shape once; SourceChapter
          carries content and its exact source into stamping. Git must distinguish a real untracked
          path from its committed tree.
        State: [mdbook-git-dates-state]
        Concurrency: [mdbook-git-dates-isolation]
        """
        (self.src / "new.md").write_text("# New\n", encoding="utf-8")
        items = [chapter("New", "new.md", "# New\n")]
        result = run(self.book_root, wire(self.book_root, items))
        self.assertEqual(result.returncode, 0, result.stderr)
        content = str(chapters_of(result.stdout)[0]["content"])
        self.assertIn("This page last changed: not yet committed.", content)
        self.assertIn(f"The whole book last changed: {SECOND_DATE} (commit", content)

    def test_a_shallow_clone_is_refused_and_the_fix_is_named(self) -> None:
        """
        Guards: shallow Git history refuses publication and names fetch-depth zero
        Kind: contract
        Not a type: AdmittedBook establishes current tagged chapter shape once; SourceChapter
          carries content and its exact source into stamping. A real depth-one clone determines Git
          history availability.
        State: [mdbook-git-dates-state]
        Concurrency: [mdbook-git-dates-isolation]
        """
        shallow = self.root / "shallow"
        git(
            ["clone", "-q", "--depth", "1", f"file://{self.root}", str(shallow)],
            self.root,
        )
        shallow_book = shallow / "book"
        items = [chapter("Intro", "introduction.md", "# Intro\n")]
        result = run(shallow_book, wire(shallow_book, items))
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("fetch-depth: 0", result.stderr)


class RenderingPolicy(unittest.TestCase):
    def test_without_a_repository_url_the_hash_is_plain_text(self) -> None:
        """
        Guards: absent repository URL renders the real short hash without a link
        Kind: policy
        Not a type: Commit/NeverCommitted and admitted source chapters carry history and source
          identity; renderer policy has no Git dependency. Plain versus linked Markdown is an output
          policy on admitted metadata.
        State: none
        Concurrency: none
        """
        rendered = dates.render(dates.Commit(FIRST_DATE, "abc1234"), None)
        self.assertEqual(rendered, f"{FIRST_DATE} (commit abc1234)")

    def test_an_unknown_placeholder_fails_the_build_and_names_it(self) -> None:
        """
        Guards: unknown placeholder refusal identifies its key and source
        Kind: boundary
        Not a type: Commit/NeverCommitted and admitted source chapters carry history and source
          identity; renderer policy has no Git dependency. Raw Markdown can request an unknown
          textual key even with admitted source metadata.
        State: none
        Concurrency: none
        """
        with self.assertRaisesRegex(SystemExit, r"ch.md: unknown placeholder.*bogus"):
            dates.stamp("# Ch\n{{git-dates:bogus}}", "page", "book", "ch.md")

    def test_supports_answers_yes_for_any_renderer(self) -> None:
        """
        Guards: the preprocessor accepts renderer probes without metadata effects
        Kind: policy
        Not a type: Commit/NeverCommitted and admitted source chapters carry history and source
          identity; renderer policy has no Git dependency. Renderer-name policy remains an open
          textual protocol choice.
        State: none
        Concurrency: none
        """
        for renderer in ("html", "markdown", "anything"):
            self.assertEqual(dates.main(["supports", renderer]), 0)


class Verify(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.book_root = make_repo(Path(self.tmp.name))
        src = self.book_root / "src"
        self.intro_hash = git(
            ["log", "-1", "--format=%h", "--", "introduction.md"], src
        )
        self.book_hash = git(["log", "-1", "--format=%h", "--", "."], src)

    def verify(self, html: str) -> subprocess.CompletedProcess[str]:
        rendered = self.book_root / "index.html"
        rendered.write_text(html, encoding="utf-8")
        return subprocess.run(
            [
                sys.executable,
                str(SCRIPT),
                "verify",
                "--book-root",
                str(self.book_root),
                "--page",
                "introduction.md",
                str(rendered),
            ],
            env=git_environment(),
            capture_output=True,
            text=True,
            check=False,
        )

    def rendered(self, page_date: str, book_date: str) -> str:
        """What mdBook renders the footer to: the markdown link becomes an anchor."""
        return (
            f"<p><small>This page last changed: {page_date} (commit "
            f'<a href="{REPO_URL}/commit/{self.intro_hash}">{self.intro_hash}</a>). '
            f"The whole book last changed: {book_date} (commit "
            f'<a href="{REPO_URL}/commit/{self.book_hash}">{self.book_hash}</a>).</small></p>\n'
        )

    def test_accepts_html_carrying_both_git_derived_dates(self) -> None:
        """
        Guards: rendered HTML proves independently derived page/book metadata
        Kind: journey
        Not a type: AdmittedBook establishes current tagged chapter shape once; SourceChapter
          carries content and its exact source into stamping. Actual HTML anchor text and Git
          commits must agree across process/file boundaries.
        State: [mdbook-git-dates-state]
        Concurrency: [mdbook-git-dates-isolation]
        """
        result = self.verify(self.rendered(FIRST_DATE, SECOND_DATE))
        self.assertEqual(result.returncode, 0, result.stderr)

    def test_rejects_html_whose_book_date_is_the_page_date(self) -> None:
        # The original defect: the front page showing its own date as the book's.
        """
        Guards: wrong book date and swapped hashes both fail metadata verification
        Kind: contract
        Not a type: AdmittedBook establishes current tagged chapter shape once; SourceChapter
          carries content and its exact source into stamping. Exact label/date/hash association in
          HTML is runtime content, including both hashes elsewhere.
        State: [mdbook-git-dates-state]
        Concurrency: [mdbook-git-dates-isolation]
        """
        result = self.verify(self.rendered(FIRST_DATE, FIRST_DATE))
        self.assertEqual(result.returncode, 1)
        self.assertIn("book: expected", result.stderr)
        correct = self.rendered(FIRST_DATE, SECOND_DATE)
        swapped = (
            correct.replace(self.intro_hash, "SWAP")
            .replace(self.book_hash, self.intro_hash)
            .replace("SWAP", self.book_hash)
        )
        result = self.verify(swapped)
        self.assertEqual(result.returncode, 1)
        self.assertIn("page: expected", result.stderr)
        self.assertIn("book: expected", result.stderr)

    def test_rejects_html_where_the_preprocessor_did_not_run(self) -> None:
        """
        Guards: an unstamped rendered page cannot certify the book build
        Kind: contract
        Not a type: AdmittedBook establishes current tagged chapter shape once; SourceChapter
          carries content and its exact source into stamping. Actual HTML may omit both required
          footer claims.
        State: [mdbook-git-dates-state]
        Concurrency: [mdbook-git-dates-isolation]
        """
        result = self.verify("<p>**Last modified:** 2026-01-10</p>\n")
        self.assertEqual(result.returncode, 1)
        self.assertIn("page: expected", result.stderr)
        self.assertIn("book: expected", result.stderr)


@dataclass(frozen=True)
class BookCommandOutput:
    """Only successful execution supplies preprocessor output to inspect."""

    stdout: str


@dataclass(frozen=True)
class BookCommandRefusal:
    """Retain an observed process refusal without classifying its English text."""

    status: int
    stderr: str


@dataclass(frozen=True)
class BookInvocation:
    """Bind the configured command and working directory in one test operation.

    This is an invocation proposal, not proof that its relative paths resolve.
    The subprocess edge alone classifies its result into output or refusal.
    """

    words: tuple[str, ...]
    directory: Path

    def execute(self, payload: str) -> BookCommandOutput | BookCommandRefusal:
        result = subprocess.run(
            self.words,
            cwd=self.directory,
            input=payload,
            env=git_environment(),
            capture_output=True,
            text=True,
            check=False,
        )
        if result.returncode == 0:
            return BookCommandOutput(result.stdout)
        return BookCommandRefusal(result.returncode, result.stderr)


class BookTomlWiring(unittest.TestCase):
    """Exercise book.toml's relative command at the actual subprocess boundary.

    Current mdBook 0.5 runs it from the book directory, as does `just book`.
    Pair successful book-context execution with an isolated wrong-context
    refusal. A real repository parent can contain an unrelated scripts project;
    it is not a controlled negative fixture. uv may refuse at either project or
    script discovery, with different wording across layouts and platforms.
    """

    def invocation(self, directory: Path) -> BookInvocation:
        config = tomllib.loads(BOOK_TOML.read_text(encoding="utf-8"))
        command = config["preprocessor"]["git-dates"]["command"]
        return BookInvocation(tuple(shlex.split(command)), directory)

    def payload(self) -> str:
        intro = (BOOK_ROOT / "src" / "introduction.md").read_text(encoding="utf-8")
        items = [chapter("Intro", "introduction.md", intro)]
        return wire(BOOK_ROOT, items)

    def test_configured_command_produces_output_from_the_book_directory(
        self,
    ) -> None:
        """
        Guards: checked-in book.toml command produces stamped JSON in actual book cwd
        Kind: journey
        Not a type: AdmittedBook establishes current tagged chapter shape once; SourceChapter
          carries content and its exact source into stamping. Command spelling and relative
          project/script resolution are external configuration.
        State: [mdbook-git-dates-state]
        Concurrency: [mdbook-git-dates-isolation]
        """
        result = self.invocation(BOOK_ROOT).execute(self.payload())
        match result:
            case BookCommandOutput(stdout):
                content = str(chapters_of(stdout)[0]["content"])
                self.assertIn("This page last changed: ", content)
                self.assertNotIn("{{git-dates:", content)
            case BookCommandRefusal(status, stderr):
                self.fail(f"Book-context command refused ({status}): {stderr}")
            case _:
                assert_never(result)

    def test_configured_command_refuses_an_isolated_wrong_directory(
        self,
    ) -> None:
        """
        Guards: configured relative command refuses an isolated foreign cwd with explanation
        Kind: contract
        Not a type: AdmittedBook establishes current tagged chapter shape once; SourceChapter
          carries content and its exact source into stamping. Actual command discovery depends on
          the filesystem and subprocess cwd.
        State: [mdbook-git-dates-state]
        Concurrency: [mdbook-git-dates-isolation]
        """
        with tempfile.TemporaryDirectory() as temporary:
            isolated_root = Path(temporary) / "checkout"
            isolated_root.mkdir()
            result = self.invocation(isolated_root).execute(self.payload())
        match result:
            case BookCommandRefusal(_, stderr):
                self.assertTrue(
                    stderr.strip(), "The refused command must explain its failure"
                )
            case BookCommandOutput(stdout):
                self.fail(
                    f"A wrong-context command unexpectedly produced output: {stdout}"
                )
            case _:
                assert_never(result)


if __name__ == "__main__":
    unittest.main()
