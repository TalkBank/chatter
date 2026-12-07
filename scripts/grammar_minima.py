#!/usr/bin/env python3
"""Find the shortest literal derivation for each alternative of a CHAT grammar rule."""

from __future__ import annotations

import argparse
from collections.abc import Iterable
from dataclasses import dataclass, field
import json
from pathlib import Path
from typing import Any


GRAMMAR = Path(__file__).resolve().parents[1] / "grammar/src/grammar.json"
type Expression = dict[str, Any]
WRAPPERS = {
    "ALIAS",
    "FIELD",
    "PREC",
    "PREC_DYNAMIC",
    "PREC_LEFT",
    "PREC_RIGHT",
    "TOKEN",
    "IMMEDIATE_TOKEN",
}


@dataclass(frozen=True, order=True)
class Literal:
    """A finite derivation consisting entirely of explicit grammar literals."""

    byte_length: int = field(init=False)
    text: str

    def __post_init__(self) -> None:
        object.__setattr__(self, "byte_length", len(self.text.encode()))


def smallest(options: Iterable[Literal | None]) -> Literal | None:
    return min((item for item in options if item is not None), default=None)


def shortest(expression: Expression, minima: dict[str, Literal]) -> Literal | None:
    kind = expression["type"]
    match kind:
        case "PATTERN":
            return None
        case "BLANK" | "REPEAT":
            return Literal("")
        case "STRING":
            return Literal(expression["value"])
        case "SYMBOL":
            return minima.get(expression["name"])
        case "CHOICE":
            return smallest(shortest(item, minima) for item in expression["members"])
        case "SEQ":
            parts: list[str] = []
            for item in expression["members"]:
                if (part := shortest(item, minima)) is None:
                    return None
                parts.append(part.text)
            return Literal("".join(parts))
        case "REPEAT1":
            return shortest(expression["content"], minima)
        case _ if kind in WRAPPERS:
            return shortest(expression["content"], minima)
        case _:
            raise ValueError(f"unsupported Tree-sitter production {kind!r}")


def rule_minima(rules: dict[str, Expression]) -> dict[str, Literal]:
    """Relax rule costs to a fixed point, using only completed derivations."""
    minima: dict[str, Literal] = {}
    while True:
        improved = False
        for name, expression in rules.items():
            if (value := shortest(expression, minima)) is None:
                continue
            if name not in minima or value < minima[name]:
                minima[name] = value
                improved = True
        if not improved:
            return minima


def alternatives(rule: Expression) -> list[Expression]:
    while rule["type"] in WRAPPERS:
        rule = rule["content"]
    return rule["members"] if rule["type"] == "CHOICE" else [rule]


@dataclass(frozen=True)
class Alternative:
    name: str | None
    literal: Literal | None


def literal_alternatives(rule: str) -> tuple[Alternative, ...]:
    grammar = json.loads(GRAMMAR.read_bytes())
    if grammar["externals"]:
        raise ValueError("external grammar tokens cannot be derived by this command")
    rules = grammar["rules"]
    if rule not in rules:
        raise ValueError(f"unknown CHAT grammar rule {rule!r}")
    minima = rule_minima(rules)
    return tuple(
        Alternative(
            branch["name"] if branch["type"] == "SYMBOL" else None,
            shortest(branch, minima),
        )
        for branch in alternatives(rules[rule])
    )


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("rule", help="name from grammar/src/grammar.json")
    args = parser.parse_args()
    try:
        choices = literal_alternatives(args.rule)
        print("alternative\treferenced_rule\tminimum_literal")
        for index, choice in enumerate(choices, 1):
            result = choice.literal
            print(
                f"{index}\t{choice.name or ''}\t{json.dumps(result.text if result else None, ensure_ascii=False)}"
            )
    except (KeyError, OSError, ValueError) as error:
        parser.exit(1, f"grammar minima: {error}\n")


if __name__ == "__main__":
    main()
