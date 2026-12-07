"""Regenerate the typed CST views and their vendored runtime from the pinned producer.

The producer is `tree-sitter-grammar-utils`, at the commit `tsgu-revision`
pins, in the clean checkout `TSGU_DIR` names (no default). One run does four
things, in order, with that producer's own command line tool:

1. builds the tool from the admitted checkout, which is how the tool learns
   the commit it stamps into what it writes;
2. vendors the runtime crates (`vendor/tsgu-kernel`, `vendor/tsgu-runtime`)
   from that commit;
3. writes the views module from the committed upstream Tree-sitter files
   `grammar/src/grammar.json` and `grammar/src/node-types.json`;
4. verifies that the vendored crates and the module are of one producer
   commit.

The views are written with `views --stock-files` against the two committed
grammar documents from `just grammar-gen`. This ties the views to the same
grammar inputs Chatter builds from. The producer's `views --stock <grammar>`
form runs upstream Tree-sitter separately with its output in scratch.
Verification replays the producer in scratch and checks the committed
outputs against the replay.
"""

import subprocess
import sys
import tempfile
from contextlib import ExitStack
from dataclasses import dataclass
from enum import Enum
from pathlib import Path

from generate_if_changed import PublicationPlan, StagedOutput, exit_status
from pinned_checkout import BuildError, Pin, PinError, PinnedCheckout

#: The traversal generator, pinned by `tsgu-revision` and selected by `TSGU_DIR`.
TSGU = Pin(file="tsgu-revision", variable="TSGU_DIR")

#: The generated module, relative to the repository root.
VIEWS = Path("crates/talkbank-parser/src/generated_views.rs")

#: The directory holding the two vendored runtime crates.
VENDOR = Path("vendor")

#: Each vendored crate's producer revision and committed file hashes.
VENDOR_STAMP = "TSGU-VENDORED.toml"

#: The upstream Tree-sitter files the views are generated from.
GRAMMAR_FILES = (Path("grammar/src/grammar.json"), Path("grammar/src/node-types.json"))


class RegenerationError(Exception):
    """Generated artifacts cannot be tied to the selected production inputs."""


class Mode(Enum):
    """What one run does with the producer."""

    #: Vendor the runtime, write the module, then verify both.
    REGENERATE = "regenerate"
    #: Replay and check the committed artifacts without changing them.
    VERIFY = "verify"


@dataclass(frozen=True, init=False)
class BuiltGenerator:
    """The producer's command line tool, built from an admitted checkout."""

    checkout: PinnedCheckout
    executable: Path

    def __init__(self, checkout: PinnedCheckout) -> None:
        object.__setattr__(self, "checkout", checkout)
        object.__setattr__(
            self,
            "executable",
            checkout.build_executable(
                ["-p", "tree-sitter-grammar-utils"],
                "tree-sitter-grammar-utils",
                "bin",
            ),
        )

    def _run(self, root: Path, *arguments: str) -> None:
        subprocess.run(
            [str(self.executable), *arguments],
            cwd=root,
            env=self.checkout.execution_environment(),
            check=True,
        )

    def _verify_vendored_identity(self, root: Path) -> None:
        self._run(
            root,
            "vendor-runtime",
            str(root / VENDOR),
            "--verify",
            "--module",
            str(root / VIEWS),
        )

    def _vendor_into(self, root: Path, destination: Path) -> None:
        self._run(
            root,
            "vendor-runtime",
            str(destination),
            "--producer",
            str(self.checkout.directory),
        )

    def _stage_views(self, root: Path, scratch: Path) -> StagedOutput:
        """Emit views and retain the intended destination after input checks."""
        self.checkout.revalidate()
        sources = [root / relative for relative in GRAMMAR_FILES]
        before = [source.read_bytes() for source in sources]
        self._run(
            root,
            "views",
            "--stock-files",
            *(str(source) for source in sources),
            "-o",
            str(scratch),
        )
        self.checkout.revalidate()
        if [source.read_bytes() for source in sources] != before:
            raise RegenerationError("a grammar file changed during view generation")
        return StagedOutput(scratch, root / VIEWS)

    def verify(self, root: Path) -> None:
        """Verify replayed views and the producer's actual vendored file list."""
        with tempfile.TemporaryDirectory(prefix="chatter-traversal-verify-") as scratch:
            stage = Path(scratch)
            expected_vendor = stage / VENDOR
            self._vendor_into(root, expected_vendor)
            views = self._stage_views(root, stage / VIEWS.name)
            if views.source.read_bytes() != views.target.read_bytes():
                raise RegenerationError(
                    f"{VIEWS} differs from replayed output: run just traversal-gen"
                )
            for crate in sorted(expected_vendor.iterdir()):
                stamp = crate / VENDOR_STAMP
                current_stamp = stamp.relative_to(stage)
                if stamp.read_bytes() != (root / current_stamp).read_bytes():
                    raise RegenerationError(
                        f"{current_stamp} differs from the pinned producer: "
                        "run just traversal-gen"
                    )
        self._verify_vendored_identity(root)

    def regenerate(self, root: Path) -> None:
        """Vendor, generate into staging, publish, then verify the stamps."""
        self.checkout.revalidate()
        self._vendor_into(root, root / VENDOR)
        view_path = root / VIEWS
        with ExitStack() as cleanup:
            stage = cleanup.enter_context(
                tempfile.NamedTemporaryFile(
                    dir=view_path.parent, prefix=f".{view_path.name}.", delete=False
                )
            )
            temporary = Path(stage.name)
            stage.close()
            cleanup.callback(temporary.unlink, missing_ok=True)
            views = self._stage_views(root, temporary)
            PublicationPlan(root, [views]).publish()
        self._verify_vendored_identity(root)


def main() -> int:
    mode = Mode.VERIFY if sys.argv[1:] == ["--verify"] else Mode.REGENERATE
    if mode is Mode.REGENERATE and sys.argv[1:]:
        print("usage: regenerate_traversal.py [--verify]", file=sys.stderr)
        return 2
    try:
        root = Path(__file__).resolve().parent.parent
        generator = BuiltGenerator(TSGU.checkout(root))
        print(
            f"generator source {generator.checkout.revision.commit}: {generator.executable}"
        )
        match mode:
            case Mode.REGENERATE:
                generator.regenerate(root)
            case Mode.VERIFY:
                generator.verify(root)
    except subprocess.CalledProcessError as error:
        if error.stderr:
            print(error.stderr, file=sys.stderr, end="")
        print(f"traversal regeneration failed: {error}", file=sys.stderr)
        return exit_status(error.returncode)
    except (
        OSError,
        ValueError,
        KeyError,
        TypeError,
        PinError,
        BuildError,
        RegenerationError,
    ) as error:
        print(f"traversal regeneration failed: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
