"""Pure regression contracts for transitive gate recipe ownership."""

import unittest

import check_ci_gate_sync


class GateRecipesTests(unittest.TestCase):
    def recipes(self, source: str) -> frozenset[str]:
        return check_ci_gate_sync.GateRecipes(source).names()

    def test_follows_body_calls_and_dependencies(self) -> None:
        """
        Guards: Gate closure follows both body calls and declared dependencies transitively.
        Kind: policy
        Not a type: GateRecipes admits one source text and retains an immutable completed closure.
          Pure graph cases call that constructor directly instead of globally replacing
          Path.read_text. The literal suite workspace docs links graph must preserve all four
          reachable recipe names.
        State: none
        Concurrency: none
        """
        recipes = self.recipes(
            "gate:\n    just suite\n\n"
            "suite: workspace\n    just docs\n\n"
            "workspace:\n    cargo test --workspace\n\n"
            "docs: links\n    cargo test --doc\n\n"
            "links:\n    check-links\n"
        )
        self.assertEqual(recipes, {"suite", "workspace", "docs", "links"})

    def test_cycles_terminate_without_admitting_unreachable_recipes(self) -> None:
        """
        Guards: Cyclic gate references terminate without adding unrelated recipes.
        Kind: policy
        Not a type: GateRecipes admits one source text and retains an immutable completed closure.
          Pure graph cases call that constructor directly instead of globally replacing
          Path.read_text. The gate suite cycle and unreachable ignored node exercise the exact
          source-graph traversal choice.
        State: none
        Concurrency: none
        """
        recipes = self.recipes(
            "gate:\n    just suite\n\n"
            "suite:\n    just gate\n\n"
            "unreachable:\n    just ignored\n"
        )
        self.assertEqual(recipes, {"suite", "gate"})

    def test_missing_gate_is_refused(self) -> None:
        """
        Guards: Source graph admission refuses a justfile with no gate root.
        Kind: boundary
        Not a type: GateRecipes admits one source text and retains an immutable completed closure.
          Pure graph cases call that constructor directly instead of globally replacing
          Path.read_text. The suite-only text cannot supply a completed GateRecipes owner and must
          raise the attributable boundary refusal.
        State: none
        Concurrency: none
        """
        with self.assertRaises(SystemExit):
            self.recipes("suite:\n    cargo test\n")


class SplitRecipeDriftTests(unittest.TestCase):
    def test_reports_a_recipe_missing_from_the_split_and_one_extra(self) -> None:
        """
        Guards: A workflow that splits a recipe into jobs must call exactly that recipe's calls.
        Kind: policy
        Not a type: the two lists live in a justfile and a workflow YAML file, external texts no
          Python type spans; the check reads both. The case drops `clippy-spec` from the
          workflow and adds `test-doc`, and both directions must be reported, while a matching
          split, including a recipe named as a dependency, reports nothing.
        State: none
        Concurrency: none
        """
        justfile = (
            "release-lint: app-sync-check\n"
            "    just clippy\n"
            "    just clippy-spec\n"
        )
        drift = check_ci_gate_sync.split_recipe_drift(
            justfile,
            "release-lint",
            "release-lint.yml",
            frozenset({"app-sync-check", "clippy", "test-doc"}),
        )
        self.assertEqual(
            drift,
            [
                "release-lint.yml: `just release-lint` runs `just clippy-spec` and no job here does",
                "release-lint.yml: runs `just test-doc`, which `just release-lint` does not",
            ],
        )
        self.assertEqual(
            check_ci_gate_sync.split_recipe_drift(
                justfile,
                "release-lint",
                "release-lint.yml",
                frozenset({"app-sync-check", "clippy", "clippy-spec"}),
            ),
            [],
        )


class ListedPackagesTests(unittest.TestCase):
    def test_reads_package_lines_and_skips_comments_and_blanks(self) -> None:
        """
        Guards: Package listing retains declared names and excludes blank or commented entries.
        Kind: boundary
        Not a type: GateRecipes carries completed graph admission, while package-file interpretation
          remains a separate pure external-text boundary. Raw package names comments and a comment
          containing the actual WebKit marker must preserve the installer-aligned byte
          interpretation.
        State: none
        Concurrency: none
        """
        listed = check_ci_gate_sync.listed_packages(
            "# owner of the list\nlibwebkit2gtk-4.1-dev\n\npkg-config\n"
        )
        self.assertEqual(listed, ["libwebkit2gtk-4.1-dev", "pkg-config"])
        commented = check_ci_gate_sync.listed_packages(
            "# libwebkit2gtk-4.1-dev\npkg-config\n"
        )
        self.assertEqual(commented, ["pkg-config"])


if __name__ == "__main__":
    unittest.main()
