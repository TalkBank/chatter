"""Verify the Rust offset kernel with contracts added at its signatures."""

import json
import re
import subprocess
import tomllib
from pathlib import Path
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
KERNEL = HERE.parents[1] / "crates/talkbank-transform/src/splice/mapping/offsets.rs"
VERUS_VERSION = "0.2026.11.02.8bf68ee"
SIGNATURE = re.compile(
    r"(?m)^(?P<indent> *)(?P<head>(?:pub\(super\) )?fn (?P<name>\w+)"
    r"\([^{}]*?\) -> )(?P<result>[^{}]+?) \{"
)


def render(source: str) -> str:
    """Insert contracts without copying or rewriting executable bodies."""
    spec = tomllib.loads((HERE / "offsets-contracts.toml").read_text())
    pending = spec["functions"].copy()

    def attach(match: re.Match[str]) -> str:
        contract = pending.pop(match["name"])
        return (
            f"{match['indent']}{match['head']}(result: {match['result']})\n"
            f"{contract}{match['indent']}{{"
        )

    # Keep the module doc before the macro, where Rust permits inner docs.
    module_doc, _, kernel = source.partition("\n\n")
    if not module_doc.startswith("//!"):
        raise ValueError("the offset kernel must start with its module documentation")
    annotated = SIGNATURE.sub(attach, kernel)
    if pending:
        raise ValueError(f"missing Rust signatures for {', '.join(pending)}")
    return (
        "use vstd::prelude::*;\nmod mapping {\nmod offsets {\n"
        f"{module_doc}\nuse super::super::*;\nverus! {{\n{annotated}"
        f"\n{spec['specification']}\n}}\n}}\n}}\n"
    )


def main() -> int:
    version = json.loads(
        subprocess.check_output(["verus", "--version", "--output-json"])
    )
    installed = version["verus"]["version"]
    if installed != VERUS_VERSION:
        raise SystemExit(f"Expected Verus {VERUS_VERSION}, found {installed}")
    with TemporaryDirectory(prefix="chatter-offset-proof-") as directory:
        module = Path(directory) / "offsets.rs"
        module.write_text(render(KERNEL.read_text()))
        return subprocess.run(
            ["verus", "--crate-type=lib", "--no-cheating", "--compile", str(module)],
            cwd=directory,
            check=False,
        ).returncode


if __name__ == "__main__":
    raise SystemExit(main())
