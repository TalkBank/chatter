#!/usr/bin/env python3
"""Measure how `chatter validate`'s peak memory grows with the number of findings.

Usage:
    python3 scripts/diagnostic_memory_probe.py PATH/TO/chatter [LINES ...]

For each kind of line below, the probe writes a CHAT file of the standard
headers followed by that line repeated LINES times (default 2500, 5000 and
10000), runs `chatter validate` on it, and prints the child's peak resident
memory. The files are written to a temporary directory and deleted.

Why: until 2026-12, many diagnostics carried a copy of the whole document,
so a file with N findings held N copies of itself and memory grew with the
square of its length (2.3 GB for 10,000 repeated E342 lines). A diagnostic
now holds only a location and labels. The evidence that the defect is gone
is that every kind grows linearly: the 10,000-line file costs about four
times the 2,500-line one, as the valid file does, not sixteen times.

Peak memory comes from the operating system's accounting of the finished
child (`os.wait4`), which only Unix-like systems provide; `ru_maxrss` is in
bytes on macOS and in KiB on Linux. This is a measurement tool for
developers, not part of Chatter.
"""

from __future__ import annotations

import os
import subprocess
import sys
import tempfile
from pathlib import Path

HEADERS = (
    "@UTF8\n"
    "@Begin\n"
    "@Languages:\teng\n"
    "@Participants:\tCHI Target_Child\n"
    "@ID:\teng|c|CHI|||||Target_Child|||\n"
)

# The kind of line repeated, and what each says about the diagnostics.
KINDS = {
    (None, "valid"): "*CHI:\thello there .\n",
    ("E342", "group without annotation"): "*CHI:\t<hello there> .\n",
    ("E759", "annotation without a host"): "*CHI:\t[/] hello there .\n",
}

DEFAULT_LINES = (2500, 5000, 10000)


def peak_resident_bytes(command: list[str], expected: str | None) -> int:
    """Run `command` to completion and return its peak resident memory in bytes."""
    # Drain diagnostics without a pipe buffer blocking the measured child.
    with tempfile.TemporaryFile() as diagnostics:
        child = subprocess.Popen(command, stdout=subprocess.DEVNULL, stderr=diagnostics)
        _, status, usage = os.wait4(child.pid, 0)
        child.returncode = os.waitstatus_to_exitcode(status)
        if child.returncode != (1 if expected else 0):
            raise RuntimeError(
                f"unexpected validator exit {child.returncode} for {expected or 'valid'}"
            )
        if expected:
            diagnostics.seek(0)
            if not any(expected.encode() in line for line in diagnostics):
                raise RuntimeError(f"validator did not report {expected}")
    # macOS reports bytes, Linux KiB.
    return usage.ru_maxrss if sys.platform == "darwin" else usage.ru_maxrss * 1024


def probe(chatter: Path, lines: tuple[int, ...]) -> None:
    """Print one row per kind: peak memory at each length and the growth."""
    print("kind".ljust(34) + "".join(f"{n:>10,}" for n in lines) + "   growth")
    with tempfile.TemporaryDirectory() as directory:
        for index, ((expected, label), line) in enumerate(KINDS.items()):
            kind = f"{expected} {label}" if expected else label
            peaks: list[int] = []
            for count in lines:
                path = Path(directory) / f"probe-{index}-{count}.cha"
                path.write_text(HEADERS + line * count + "@End\n")
                peaks.append(
                    peak_resident_bytes(
                        [str(chatter), "validate", "--refresh-cache", str(path)],
                        expected,
                    )
                )
            cells = "".join(f"{peak / 1e6:>8.0f}MB" for peak in peaks)
            growth = peaks[-1] / peaks[0]
            print(
                f"{kind:<34}{cells}   x{growth:.1f} for x{lines[-1] / lines[0]:.0f} lines"
            )


def main() -> int:
    if len(sys.argv) < 2:
        print(__doc__, file=sys.stderr)
        return 2
    chatter = Path(sys.argv[1])
    lines = tuple(int(n) for n in sys.argv[2:]) or DEFAULT_LINES
    if min(lines) <= 0:
        sys.exit("line counts must be positive")
    probe(chatter, lines)
    return 0


if __name__ == "__main__":
    sys.exit(main())
