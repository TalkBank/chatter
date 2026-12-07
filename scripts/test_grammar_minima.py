"""Literal derivation claims through recursive and lexical branches."""

import unittest

from grammar_minima import Literal, alternatives, rule_minima, shortest


class MinimumDerivations(unittest.TestCase):
    def test_literal_minimum_descends_through_indirect_recursion(self) -> None:
        """Guards: Indirect recursion preserves a shorter finite alternative, including UTF-8 cost.
        Kind: measurement
        Not a type: Each admitted Literal has a finite derivation. The competing
          derivations and lexical rules in the actual grammar determine which is shortest.
        State: In-memory grammar expressions, with no generator or external files.
        Concurrency: The rule graph and cost table belong to this test.
        """
        rules = {
            "entry": {
                "type": "CHOICE",
                "members": [
                    {"type": "SYMBOL", "name": "peer"},
                    {"type": "STRING", "value": "⌊"},
                    {"type": "PATTERN", "value": "[ab]"},
                ],
            },
            "peer": {
                "type": "CHOICE",
                "members": [
                    {"type": "SYMBOL", "name": "entry"},
                    {"type": "STRING", "value": "xy"},
                ],
            },
        }
        minima = rule_minima(rules)

        self.assertEqual(minima["entry"], Literal("xy"))
        self.assertEqual(
            [shortest(branch, minima) for branch in alternatives(rules["entry"])],
            [Literal("xy"), Literal("⌊"), None],
        )
