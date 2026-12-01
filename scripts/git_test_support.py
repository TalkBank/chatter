"""Controlled child environments for real Git fixture contracts."""

from __future__ import annotations

import os
import subprocess
from pathlib import Path


def git_environment(date: str | None = None) -> dict[str, str]:
    """Own child Git settings independently of ambient repository/config state."""
    environment = {
        key: value for key, value in os.environ.items() if not key.startswith("GIT_")
    }
    environment.update(
        GIT_AUTHOR_NAME="Test",
        GIT_AUTHOR_EMAIL="test@example.invalid",
        GIT_COMMITTER_NAME="Test",
        GIT_COMMITTER_EMAIL="test@example.invalid",
        GIT_CONFIG_GLOBAL=os.devnull,
        GIT_CONFIG_NOSYSTEM="1",
    )
    if date is not None:
        environment["GIT_AUTHOR_DATE"] = f"{date}T12:00:00+00:00"
        environment["GIT_COMMITTER_DATE"] = f"{date}T12:00:00+00:00"
    return environment


def git(args: list[str], cwd: Path, date: str | None = None) -> str:
    """Run one native Git operation against its owned directory and environment."""
    return subprocess.run(
        ["git", *args],
        cwd=cwd,
        env=git_environment(date),
        capture_output=True,
        text=True,
        check=True,
    ).stdout.strip()
