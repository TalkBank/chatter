#!/usr/bin/env python3
"""Print the re2c pin from re2c-version.toml: its version and source checksum.

The one reader of that file. Two callers: `just verify-vendored-lexer`, which
refuses any re2rust but the pinned version, and `.github/actions/re2c`, which
downloads that version's source release and refuses it unless its SHA-256
matches. Keeping the version and the checksum side by side in one file, read
by one helper, means a version bump without its checksum fails here, before
anything is downloaded, instead of in a hand-kept table elsewhere.

Usage:
    re2c_pin.py            print `version=...` and `sha256=...` lines
                           (the GitHub Actions step-output format)
    re2c_pin.py version    print the version alone
    re2c_pin.py sha256     print the checksum alone

Standard library only, so the action can run it with the runner's python3.
Exit codes: 0 printed; 1 the pin is missing or malformed; 2 bad usage.
"""

from __future__ import annotations

import re
import sys
import tomllib
from dataclasses import dataclass
from pathlib import Path

PIN_FILE = Path(__file__).resolve().parent.parent / "re2c-version.toml"

#: A re2c release number as its tags spell it (`4.6`, `4.6.1`).
_VERSION = re.compile(r"[0-9]+(\.[0-9]+)+")
#: A SHA-256 digest, lowercase hex, as `sha256sum --check` compares it.
_SHA256 = re.compile(r"[0-9a-f]{64}")


@dataclass(frozen=True)
class Re2cPin:
    """An admitted pin: both fields present and well formed."""

    version: str
    sha256: str


def admit(text: str) -> Re2cPin:
    """Read the `[re2c]` table, refusing a missing or malformed field."""
    table = tomllib.loads(text).get("re2c")
    if not isinstance(table, dict):
        raise SystemExit(f"{PIN_FILE.name}: no [re2c] table")
    version = table.get("version")
    sha256 = table.get("sha256")
    if not isinstance(version, str) or _VERSION.fullmatch(version) is None:
        raise SystemExit(
            f"{PIN_FILE.name}: [re2c] version must be a release number, not {version!r}"
        )
    if not isinstance(sha256, str) or _SHA256.fullmatch(sha256) is None:
        raise SystemExit(
            f"{PIN_FILE.name}: [re2c] sha256 must be the 64-hex-digit SHA-256 of "
            f"re2c-{version}.tar.xz, not {sha256!r}"
        )
    return Re2cPin(version=version, sha256=sha256)


def main(argv: list[str]) -> int:
    pin = admit(PIN_FILE.read_text(encoding="utf-8"))
    match argv:
        case []:
            print(f"version={pin.version}")
            print(f"sha256={pin.sha256}")
        case ["version"]:
            print(pin.version)
        case ["sha256"]:
            print(pin.sha256)
        case _:
            print(__doc__, file=sys.stderr)
            return 2
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
