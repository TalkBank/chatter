"""Verify active documentation links against the reviewed CHAT manual snapshot."""

from argparse import ArgumentParser
from dataclasses import dataclass
from hashlib import sha256
from html.parser import HTMLParser
import json
from pathlib import Path
import re
import subprocess


CHAT_LINK = re.compile(
    r"https://talkbank\.org/0info/manuals/CHAT\.html#([A-Za-z0-9_.:-]+)"
)
ROOT = Path(__file__).resolve().parent.parent
REFERENCES = ROOT / "crates" / "talkbank-derive" / "references"
PIN = REFERENCES / "chat-manual-anchors.txt"
GRAMMAR_NAMES = REFERENCES / "chat-grammar-nodes.txt"
GRAMMAR = ROOT / "grammar" / "src" / "node-types.json"


class ManualAnchors(HTMLParser):
    def __init__(self) -> None:
        super().__init__()
        self.anchors: set[str] = set()

    def handle_starttag(
        self, tag: str, attrs: list[tuple[str, str | None]]
    ) -> None:
        for name, value in attrs:
            if value and (name == "id" or (name == "name" and tag == "a")):
                self.anchors.add(value)


@dataclass(frozen=True)
class ManualIndex:
    revision: str
    digest: str
    anchors: tuple[str, ...]

    @classmethod
    def extract(cls, repository: Path, revision: str) -> "ManualIndex":
        if not re.fullmatch(r"[a-f0-9]{40}", revision):
            raise ValueError("use the full revision of the manual snapshot")
        raw = subprocess.check_output(
            ["git", "-C", str(repository), "show", f"{revision}:site/0info/manuals/CHAT.html"]
        )
        parser = ManualAnchors()
        parser.feed(raw.decode("utf-8-sig"))
        return cls(revision, sha256(raw).hexdigest(), tuple(sorted(parser.anchors)))

    @classmethod
    def from_pin(cls, pin: Path) -> "ManualIndex":
        encoded_revision, encoded_digest, *anchors = pin.read_text(
            encoding="utf-8"
        ).splitlines()
        revision = encoded_revision.removeprefix("revision ")
        digest = encoded_digest.removeprefix("sha256 ")
        if (
            not re.fullmatch(r"[a-f0-9]{40}", revision)
            or not re.fullmatch(r"[a-f0-9]{64}", digest)
            or anchors != sorted(set(anchors))
        ):
            raise ValueError("malformed manual reference index")
        return cls(revision, digest, tuple(anchors))

    def serialized(self) -> str:
        metadata = (f"revision {self.revision}", f"sha256 {self.digest}")
        return "\n".join((*metadata, *self.anchors)) + "\n"

    def bad_links(self, paths: list[Path]) -> list[tuple[Path, int, str]]:
        anchors = frozenset(self.anchors)
        broken: list[tuple[Path, int, str]] = []
        for path in paths:
            for number, line in enumerate(
                path.read_text(encoding="utf-8").splitlines(), 1
            ):
                broken.extend(
                    (path, number, anchor)
                    for anchor in CHAT_LINK.findall(line)
                    if anchor not in anchors
                )
        return broken



def grammar_names() -> str:
    nodes = json.loads(GRAMMAR.read_text(encoding="utf-8"))
    names = sorted({node["type"] for node in nodes if node["named"]})
    return "\n".join(names) + "\n"


def main() -> int:
    parser = ArgumentParser(description=__doc__)
    modes = parser.add_subparsers(dest="mode", required=True)
    modes.add_parser("check")
    modes.add_parser("grammar")
    extract = modes.add_parser("extract")
    extract.add_argument("repository", type=Path)
    extract.add_argument("revision")
    args = parser.parse_args()
    if args.mode == "extract":
        print(ManualIndex.extract(args.repository, args.revision).serialized(), end="")
        return 0

    if args.mode == "grammar":
        print(grammar_names(), end="")
        return 0
    if GRAMMAR_NAMES.read_text(encoding="utf-8") != grammar_names():
        print("named CHAT grammar nodes drifted; regenerate the reference index")
        return 1

    index = ManualIndex.from_pin(PIN)
    crates = ROOT / "crates"
    paths = sorted(
        [
            *crates.rglob("*.rs"),
            *crates.rglob("*.schema.json"),
            *(ROOT / "schema").glob("*.schema.json"),
            *(ROOT / "book" / "src").rglob("*.md"),
            *(ROOT / "spec").rglob("*.md"),
            ROOT / "grammar" / "grammar.js",
        ]
    )
    broken = index.bad_links(paths)
    for path, line, anchor in broken:
        print(f"{path.relative_to(ROOT)}:{line}: unknown CHAT manual anchor {anchor}")
    if broken:
        return 1
    print(f"CHAT manual links resolve against pinned revision {index.revision[:12]}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
