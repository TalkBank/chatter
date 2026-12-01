"""Pure pin/selection policy and focused real Git checkout admission contracts."""

import subprocess
import tempfile
import unittest
import sys
from pathlib import Path

from pinned_checkout import Pin, PinError, PinnedCheckout, PinnedRevision
from git_test_support import git, git_environment

PIN = Pin(file="generator-revision", variable="GENERATOR_DIR")


class CheckoutAdmissionTests(unittest.TestCase):
    def setUp(self) -> None:
        self.temporary = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary.cleanup)
        root = Path(self.temporary.name)
        self.generator = root / "generator with spaces"
        self.generator.mkdir()
        self.consumer = root / "consumer"
        self.consumer.mkdir()
        self.git("init", "--quiet")
        (self.generator / "Cargo.lock").write_text("version = 4\n")
        self.git("add", "Cargo.lock")
        self.commit("fixture")
        self.pin_head()

    def git(self, *args: str) -> str:
        return git(list(args), self.generator)

    def commit(self, message: str) -> None:
        self.git(
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
            "commit",
            "--quiet",
            "-m",
            message,
        )

    def pin_head(self) -> None:
        (self.consumer / PIN.file).write_text(self.git("rev-parse", "HEAD") + "\n")

    def admit(self, directory: Path | None = None) -> PinnedCheckout:
        return PinnedCheckout(directory or self.generator, PIN.revision(self.consumer))

    # Test concurrency pinned-checkout-isolation: each test owns unique directories and runs Git
    #   sequentially. Fixed test identity is passed per commit. Pure sibling cases use immutable
    #   mappings and literal pin text without global environment mutation.
    # Test state pinned-checkout-state: each adapter contract owns a temporary consumer and real
    #   Git producer with committed source. Native root HEAD porcelain and lockfile observations are
    #   the exact claims requiring those resources.
    def test_clean_pinned_root_and_revalidation(self) -> None:
        """
        Guards: Native checkout admission accepts a clean pinned root and detects subsequent tracked
          and untracked changes.
        Kind: contract
        Not a type: A selected producer carries its own pin into immutable PinnedRevision and
          PinnedCheckout owners. Revalidation observes changing external Git/filesystem state at the
          actual use boundary. Actual Git porcelain output and changed files must withdraw checkout
          reuse after its earlier admission.
        State: [pinned-checkout-state]
        Concurrency: [pinned-checkout-isolation]
        """
        checkout = PIN.select({PIN.variable: str(self.generator)}).admit(self.consumer)
        # A Git hook may export its own repository and index context. The
        # selected producer must still be admitted against its actual source.
        result = subprocess.run(
            [
                sys.executable,
                "-c",
                "from pathlib import Path; import sys; from pinned_checkout import Pin; "
                "p=Pin('generator-revision','GENERATOR_DIR'); "
                "print(p.select({'GENERATOR_DIR':sys.argv[1]}).admit(Path(sys.argv[2])).directory)",
                str(self.generator),
                str(self.consumer),
            ],
            cwd=Path(__file__).parent,
            env={
                **git_environment(),
                "GIT_DIR": str(self.consumer / "foreign-git"),
                "GIT_INDEX_FILE": str(self.consumer / "foreign-index"),
            },
            check=True,
            capture_output=True,
            text=True,
        )
        self.assertEqual(Path(result.stdout.strip()), self.generator.resolve())
        checkout.revalidate()
        (self.generator / "Cargo.lock").write_text("changed\n")
        with self.assertRaisesRegex(PinError, "uncommitted"):
            checkout.revalidate()
        (self.generator / "Cargo.lock").write_text("version = 4\n")
        (self.generator / "untracked").write_text("dirt\n")
        with self.assertRaisesRegex(PinError, "uncommitted"):
            checkout.revalidate()

    def test_wrong_full_revision_is_refused(self) -> None:
        """
        Guards: A syntactically valid foreign pin refuses the native checkout HEAD.
        Kind: contract
        Not a type: A selected producer carries its own pin into immutable PinnedRevision and
          PinnedCheckout owners. Revalidation observes changing external Git/filesystem state at the
          actual use boundary. The real pin-file read and Git HEAD must disagree and produce an
          attributable refusal.
        State: [pinned-checkout-state]
        Concurrency: [pinned-checkout-isolation]
        """
        (self.consumer / PIN.file).write_text("0" * 40 + "\n")
        with self.assertRaisesRegex(PinError, "differs"):
            self.admit()

    def test_nested_directory_is_not_the_repository_root(self) -> None:
        """
        Guards: Selecting a nested native directory refuses root admission.
        Kind: contract
        Not a type: A selected producer carries its own pin into immutable PinnedRevision and
          PinnedCheckout owners. Revalidation observes changing external Git/filesystem state at the
          actual use boundary. Actual Git top-level discovery must identify the parent repository
          instead of accepting the selected child.
        State: [pinned-checkout-state]
        Concurrency: [pinned-checkout-isolation]
        """
        nested = self.generator / "nested"
        nested.mkdir()
        with self.assertRaisesRegex(PinError, "repository root"):
            self.admit(nested)

    def test_missing_checkout_reports_git_failure(self) -> None:
        """
        Guards: A missing selected directory propagates actual Git startup failure.
        Kind: contract
        Not a type: A selected producer carries its own pin into immutable PinnedRevision and
          PinnedCheckout owners. Revalidation observes changing external Git/filesystem state at the
          actual use boundary. The native child must fail to enter the nonexistent checkout instead
          of fabricating repository facts.
        State: [pinned-checkout-state]
        Concurrency: [pinned-checkout-isolation]
        """
        with self.assertRaises(subprocess.CalledProcessError):
            self.admit(self.generator / "missing")

    def test_clean_source_without_lockfile_is_refused(self) -> None:
        """
        Guards: A clean pinned revision without its required lockfile refuses source admission.
        Kind: contract
        Not a type: A selected producer carries its own pin into immutable PinnedRevision and
          PinnedCheckout owners. Revalidation observes changing external Git/filesystem state at the
          actual use boundary. A real committed lockfile deletion and updated pin must reach the
          filesystem lockfile check after Git cleanliness succeeds.
        State: [pinned-checkout-state]
        Concurrency: [pinned-checkout-isolation]
        """
        self.git("rm", "--quiet", "Cargo.lock")
        self.commit("remove lock fixture")
        self.pin_head()
        with self.assertRaisesRegex(PinError, "Cargo.lock"):
            self.admit()


class PinPolicyTests(unittest.TestCase):
    def test_malformed_pin_is_refused_before_git(self) -> None:
        """
        Guards: Pin text refuses abbreviated uppercase empty and symbolic revisions while retaining
          a full lowercase identity.
        Kind: boundary
        Not a type: Pin selection retains its own producer identity through native admission, and
          PinnedRevision is frozen after the shared text-admission factory. The exact raw strings
          exercise the full-commit grammar before any Git checkout exists.
        State: none
        Concurrency: none
        """
        head = "abcdef0123456789abcdef0123456789abcdef01"
        for value in [head[:12], "stable", "", head.upper()]:
            with self.subTest(pin=value):
                with self.assertRaisesRegex(PinError, "full lowercase"):
                    PIN._admit_revision(value + "\n")
        admitted = PIN._admit_revision(head + "\n")
        self.assertEqual(admitted.pin, PIN)
        self.assertEqual(admitted.commit, head)

    def test_the_selection_variable_has_no_default(self) -> None:
        """
        Guards: Selection refuses absent or empty variables and retains the selected producer and
          path.
        Kind: boundary
        Not a type: Pin selection retains its own producer identity through native admission, and
          PinnedRevision is frozen after the shared text-admission factory. Literal mapping
          observations exercise spaces and missing values without reading or mutating process
          environment.
        State: none
        Concurrency: none
        """
        for environment in [{}, {PIN.variable: ""}]:
            with self.assertRaisesRegex(PinError, "GENERATOR_DIR must name"):
                PIN.select(environment)
        selected = PIN.select({PIN.variable: "generator with spaces"})
        self.assertEqual(selected.pin, PIN)
        self.assertEqual(selected.directory, Path("generator with spaces"))

    def test_a_revision_is_made_only_by_its_pin(self) -> None:
        """
        Guards: Direct dynamic construction cannot forge pin-issued revision authority.
        Kind: boundary
        Not a type: Pin selection retains its own producer identity through native admission, and
          PinnedRevision is frozen after the shared text-admission factory. Python callers can
          supply a raw object to the runtime constructor despite its private factory convention, so
          that actual authority refusal remains a boundary.
        State: none
        Concurrency: none
        """
        with self.assertRaises(TypeError):
            PinnedRevision(PIN, "0" * 40, object())


if __name__ == "__main__":
    unittest.main()
