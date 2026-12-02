#!/usr/bin/env python3
"""Fail on platform-conditional code, `unsafe` or FFI outside the allowlist.

# Why this exists

Chatter runs on macOS, Linux and Windows, and the local gate builds on one of
them. Code under `cfg(target_os = "linux")` or `cfg(windows)` is therefore
code nobody compiles before CI does: on the 0.32.0 and 0.35.0 releases it was
first compiled by the hosted runners after the release commit was public, and
both went red. AGENTS.md ("Portability") makes such code a defect outside a
short allowlist. This script is the tool that fails on it, so the rule does
not depend on a reviewer noticing.

# What counts as an offence

Read from each tracked Rust file after comments, string literals and
character literals have been blanked out (a comment saying `cfg(windows)` or a
test fixture holding the text `unsafe` is not code):

- a `cfg(...)`, `cfg!(...)` or `cfg_attr(...)` whose predicate names an
  operating system: `target_os`, `target_family`, `target_env`,
  `target_vendor`, `windows` or `unix` (so `cfg(not(windows))` counts too);
- the `unsafe` keyword in any position (block, `fn`, `impl`, `extern`);
- an `extern "ABI"` item or block, that is, FFI.

`target_arch` is not an operating system and is deliberately not matched: the
wasm build is portable by construction.

# The allowlist is a ratchet

`scripts/platform-allowlist.txt` names the files (or, with a trailing `/`,
the directories) allowed to offend, each with its reason. The check fails on
an offence in an unlisted file, and equally on a listed entry under which
nothing offends any more, so removing the last platform line from a file
forces its entry out in the same commit. The list can only shrink.

Exit codes: 0 clean, 1 offences or stale entries, 2 unreadable allowlist.
"""

from __future__ import annotations

import argparse
import re
import subprocess
import sys
from collections.abc import Iterator, Sequence
from dataclasses import dataclass
from enum import Enum
from pathlib import Path, PurePosixPath

REPO_ROOT = Path(__file__).resolve().parent.parent
ALLOWLIST = REPO_ROOT / "scripts" / "platform-allowlist.txt"


class OffenceKind(Enum):
    """The three things the Portability rule forbids outside the allowlist."""

    PLATFORM_CFG = "platform-conditional cfg"
    UNSAFE = "unsafe"
    FFI = 'extern "ABI" (FFI)'


@dataclass(frozen=True)
class Offence:
    """One offending construct, located by repository path and 1-based line."""

    path: PurePosixPath
    line: int
    kind: OffenceKind

    def render(self) -> str:
        return f"{self.path}:{self.line}: {self.kind.value}"


# ---------------------------------------------------------------------------
# Lexing: blank everything that is not code.
# ---------------------------------------------------------------------------

#: A raw string opener with its optional byte or C prefix: `r"`, `br#"`, `cr##"`.
_RAW_STRING_OPEN = re.compile(r'[bc]?r(#*)"')
#: A plain prefixed string or byte-char opener: `b"`, `c"`, `b'`.
_PREFIXED_OPEN = re.compile(r"[bc](?=[\"'])")


def _is_ident_char(ch: str) -> bool:
    return ch.isalnum() or ch == "_"


def code_only(source: str) -> str:
    """`source` with comments and literal contents replaced by spaces.

    Newlines are kept everywhere, so a line number in the result is the line
    number in the file. Block comments nest, as they do in Rust. A `'` starts
    a character literal only when it is followed by an escape or by exactly
    one character and a closing quote; otherwise it is a lifetime or label and
    is left alone.
    """
    out: list[str] = []
    i = 0
    n = len(source)

    def blank(text: str) -> None:
        out.extend("\n" if ch == "\n" else " " for ch in text)

    while i < n:
        ch = source[i]
        at_token_start = i == 0 or not _is_ident_char(source[i - 1])

        # Line comment, including doc comments.
        if source.startswith("//", i):
            end = source.find("\n", i)
            end = n if end == -1 else end
            blank(source[i:end])
            i = end
            continue

        # Block comment, nesting.
        if source.startswith("/*", i):
            depth = 0
            j = i
            while j < n:
                if source.startswith("/*", j):
                    depth += 1
                    j += 2
                elif source.startswith("*/", j):
                    depth -= 1
                    j += 2
                    if depth == 0:
                        break
                else:
                    j += 1
            blank(source[i:j])
            i = j
            continue

        # Raw strings: no escapes, closed by `"` and the same number of `#`.
        if at_token_start and ch in "bcr":
            raw = _RAW_STRING_OPEN.match(source, i)
            if raw:
                closer = '"' + raw.group(1)
                end = source.find(closer, raw.end())
                end = n if end == -1 else end + len(closer)
                blank(source[i:end])
                i = end
                continue
            prefixed = _PREFIXED_OPEN.match(source, i)
            if prefixed:
                # Blank the prefix letter; the quote is handled below.
                blank(ch)
                i += 1
                continue

        # Ordinary (or prefixed) string with backslash escapes. The quotes
        # themselves are kept, so `extern "C"` still reads as an ABI string.
        if ch == '"':
            j = i + 1
            while j < n and source[j] != '"':
                j += 2 if source[j] == "\\" else 1
            out.append('"')
            blank(source[i + 1 : j])
            if j < n:
                out.append('"')
            i = j + 1
            continue

        # Character literal, or a lifetime / label left as code.
        if ch == "'":
            if i + 1 < n and source[i + 1] == "\\":
                j = i + 2
                while j < n and source[j] != "'":
                    j += 1
                end = min(j + 1, n)
                blank(source[i:end])
                i = end
                continue
            if i + 2 < n and source[i + 2] == "'":
                blank(source[i : i + 3])
                i += 3
                continue

        out.append(ch)
        i += 1
    return "".join(out)


# ---------------------------------------------------------------------------
# Finding offences in code-only text.
# ---------------------------------------------------------------------------

_CFG_OPEN = re.compile(r"\bcfg(?:_attr)?\s*!?\s*\(")
_PLATFORM_PREDICATE = re.compile(
    r"\b(?:target_os|target_family|target_env|target_vendor|windows|unix)\b"
)
_UNSAFE = re.compile(r"\bunsafe\b")
_EXTERN_ABI = re.compile(r'\bextern\s+"')


def _balanced(code: str, open_paren: int) -> str:
    """The text inside the parenthesis opening at `open_paren`."""
    depth = 0
    for j in range(open_paren, len(code)):
        if code[j] == "(":
            depth += 1
        elif code[j] == ")":
            depth -= 1
            if depth == 0:
                return code[open_paren + 1 : j]
    return code[open_paren + 1 :]


def _offences_in(path: PurePosixPath, code: str) -> Iterator[Offence]:
    def line_of(offset: int) -> int:
        return code.count("\n", 0, offset) + 1

    for match in _CFG_OPEN.finditer(code):
        predicate = _balanced(code, match.end() - 1)
        if _PLATFORM_PREDICATE.search(predicate):
            yield Offence(path, line_of(match.start()), OffenceKind.PLATFORM_CFG)
    for match in _UNSAFE.finditer(code):
        yield Offence(path, line_of(match.start()), OffenceKind.UNSAFE)
    for match in _EXTERN_ABI.finditer(code):
        yield Offence(path, line_of(match.start()), OffenceKind.FFI)


#: Words every offence contains. `code_only` only blanks characters, so an
#: offence in the code-only text is also in the raw text: a file in which none
#: of these appears has no offence, and skipping the character-level lexer for
#: it changes no verdict. `extern` rather than `extern "`, because the ABI
#: pattern allows any whitespace between the two.
_OFFENCE_WORDS = ("cfg", "unsafe", "extern")


def file_offences(path: PurePosixPath, source: str) -> list[Offence]:
    """Every offence in one file's source, in line order."""
    if not any(word in source for word in _OFFENCE_WORDS):
        return []
    found = _offences_in(path, code_only(source))
    return sorted(found, key=lambda o: (o.line, o.kind.value))


# ---------------------------------------------------------------------------
# The allowlist: admitted once, then only read.
# ---------------------------------------------------------------------------


class AllowlistError(Exception):
    """The allowlist file itself is malformed."""


@dataclass(frozen=True)
class FileEntry:
    """One file allowed to offend."""

    path: PurePosixPath
    reason: str

    def covers(self, path: PurePosixPath) -> bool:
        return path == self.path

    def render(self) -> str:
        return str(self.path)


@dataclass(frozen=True)
class DirectoryEntry:
    """Every file under one directory allowed to offend (written with `/`)."""

    path: PurePosixPath
    reason: str

    def covers(self, path: PurePosixPath) -> bool:
        return self.path in path.parents

    def render(self) -> str:
        return f"{self.path}/"


Entry = FileEntry | DirectoryEntry


@dataclass(frozen=True)
class Allowlist:
    """Admitted entries: each has a reason, none is listed twice, and no file
    entry sits under a directory entry that already covers it."""

    entries: tuple[Entry, ...]

    @classmethod
    def parse(cls, text: str) -> Allowlist:
        entries: list[Entry] = []
        for number, raw in enumerate(text.splitlines(), start=1):
            line = raw.strip()
            if not line or line.startswith("#"):
                continue
            name, sep, reason = line.partition("#")
            name, reason = name.strip(), reason.strip()
            if not sep or not reason:
                raise AllowlistError(
                    f"line {number}: `{name}` has no reason; write `path  # reason`"
                )
            if name.startswith("/") or "\\" in name:
                raise AllowlistError(
                    f"line {number}: `{name}` must be repository-relative with `/`"
                )
            entry: Entry = (
                DirectoryEntry(PurePosixPath(name.rstrip("/")), reason)
                if name.endswith("/")
                else FileEntry(PurePosixPath(name), reason)
            )
            if any(e.path == entry.path for e in entries):
                raise AllowlistError(f"line {number}: `{name}` is listed twice")
            entries.append(entry)
        for entry in entries:
            for other in entries:
                if isinstance(other, DirectoryEntry) and other.covers(entry.path):
                    raise AllowlistError(
                        f"`{entry.render()}` is already covered by `{other.render()}`"
                    )
        return cls(tuple(entries))

    def entry_for(self, path: PurePosixPath) -> Entry | None:
        return next((e for e in self.entries if e.covers(path)), None)


@dataclass(frozen=True)
class Verdict:
    """The comparison of measured offences against the allowlist."""

    unlisted: tuple[Offence, ...]
    stale: tuple[Entry, ...]

    @property
    def clean(self) -> bool:
        return not self.unlisted and not self.stale


def judge(allowlist: Allowlist, offences: Sequence[Offence]) -> Verdict:
    """Unlisted offences, and entries under which nothing offends."""
    unlisted = tuple(o for o in offences if allowlist.entry_for(o.path) is None)
    offending = {o.path for o in offences}
    stale = tuple(
        e for e in allowlist.entries if not any(e.covers(p) for p in offending)
    )
    return Verdict(unlisted, stale)


# ---------------------------------------------------------------------------
# The repository boundary.
# ---------------------------------------------------------------------------


def tracked_rust_files(root: Path) -> list[PurePosixPath]:
    """Every tracked `*.rs` file, as git names it (always `/`-separated)."""
    listing = subprocess.run(
        ["git", "ls-files", "-z", "--", "*.rs"],
        cwd=root,
        check=True,
        capture_output=True,
        text=True,
    ).stdout
    return [PurePosixPath(name) for name in listing.split("\0") if name]


def measure(root: Path) -> list[Offence]:
    offences: list[Offence] = []
    for path in tracked_rust_files(root):
        source = (root / Path(*path.parts)).read_text(encoding="utf-8")
        offences.extend(file_offences(path, source))
    return offences


def main(argv: Sequence[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "--offenders",
        action="store_true",
        help="print every offending file with its first offence, then exit 0",
    )
    args = parser.parse_args(argv)

    offences = measure(REPO_ROOT)
    if args.offenders:
        seen: set[PurePosixPath] = set()
        for offence in offences:
            if offence.path not in seen:
                seen.add(offence.path)
                print(offence.render())
        return 0

    try:
        allowlist = Allowlist.parse(ALLOWLIST.read_text(encoding="utf-8"))
    except (OSError, AllowlistError) as error:
        print(f"error: {ALLOWLIST.relative_to(REPO_ROOT)}: {error}", file=sys.stderr)
        return 2

    verdict = judge(allowlist, offences)
    for offence in verdict.unlisted:
        print(f"error: {offence.render()}", file=sys.stderr)
    if verdict.unlisted:
        print(
            "error: platform-conditional code, unsafe and FFI are allowed only in"
            " files listed in scripts/platform-allowlist.txt (AGENTS.md,"
            " Portability). Use std and portable crates instead.",
            file=sys.stderr,
        )
    for entry in verdict.stale:
        print(
            f"error: scripts/platform-allowlist.txt lists `{entry.render()}`, but"
            " nothing there offends any more; remove the entry (the list only"
            " shrinks)",
            file=sys.stderr,
        )
    if verdict.clean:
        print(
            f"platform-allowlist: {len(offences)} offences, all in"
            f" {len(allowlist.entries)} allowlisted entries"
        )
        return 0
    return 1


if __name__ == "__main__":
    sys.exit(main())
