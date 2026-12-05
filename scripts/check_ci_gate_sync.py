#!/usr/bin/env python3
"""Check that the local development loop and candidate CI run the same checks.

# The problem this exists to end

This repository has had four independent lists of "what must pass": the CI
workflows, the local gate recipe, a run-every-test recipe, and a per-machine
`.git/hooks/pre-push` that printed "fast gate passed" after running two of
twenty checks. Every one could drift from every other, and on 2026-08-12 all
four had: a push went out with a broken doctest and a 997-line stale
`parser.c`, having been told it passed.

Writing a fifth, more carefully worded list does not fix that. The cure is the
one this project's own doctrine names for duplicated knowledge: ONE OWNER, and
a check that fails when anything else claims to be it. The justfile owns the
commands; the workflows own triggers, matrix, caching and provisioning.

# The loop this checks (book: CI and Release)

CI on a `candidate/**` branch is THE gate; `main` and tags only fast-forward to
a commit already green there. Locally, `just check` is the everyday loop,
`just check-local-only` runs the few checks hosted CI cannot, and `just gate`
is an optional full run of everything.

# How it reads its inputs

The justfile through `just --dump --dump-format json`: recipe names, private
flags, dependencies with their arguments, and bodies. The ONLY textual reading
is of a body or workflow command line, to see whether it starts with `just X`.
The workflows as YAML 1.2 (ruamel.yaml, so `on:` stays the string "on"). The
gated workflows are listed in scripts/gated-workflows.txt, which
scripts/release/require-green-workflows.sh also reads.

Every recipe name is admitted ONCE, by resolving it against the dumped graph
into a `RecipeName`; every name nothing defines (called by a recipe or a
workflow, or listed here) is reported in one finding.

# The invariants

1. LOCAL TO CI. Every recipe that `check`, `check-local-only` or `gate`
   reaches is run by a gated workflow, or is named in `LOCAL_ONLY` with the
   reason a hosted runner cannot run it, or in `PREVIEWS` with the CI jobs
   that check the same thing natively. A recipe whose body only calls other
   recipes (an aggregator such as `fast-checks`) is covered by its callees.
2. CI TO GATE. Every recipe a gated workflow calls is reached by `gate`, so
   the optional full local run really is every check. No exceptions.
2a. CI TO CHECK. Every recipe a gated workflow calls is reached by `check`,
   the everyday loop, or is named in `CI_ONLY` with the measured reason it is
   not (minutes of build, a tool CI provisions, an outside input). A check
   that only CI runs is first met on a candidate push, which costs a whole
   CI round: candidate/0.37.0 went red on 2026-12-04 on a one-second hook
   test that only `gate` and CI ran.
3. ONE OWNER OF EVERY COMMAND. Each command line of each `run:` step in a
   gated workflow is a `just` call or provisioning (installing a tool). Any
   other line FAILS: give it a recipe.
4. TRIGGERS. Every gated workflow runs on a push to `candidate/**` with no
   `paths` or `paths-ignore` filter (a filtered push could leave a candidate
   with no run at all), and every job in it skips a pull request from a
   `candidate/` branch (the push already ran it on that commit).
5. PROVISIONING. The Tauri Linux library list has one owner; a job that runs
   `just` sets up through the action that installs it; CI calls only public
   recipes.

Matching declared commands does not establish equivalent machines, successful
provisioning, runtime coverage or actual hosted results.

Exit codes: 0 in sync, 1 drifted.
"""

from __future__ import annotations

import json
import re
import subprocess
import sys
from collections.abc import Iterable, Mapping
from dataclasses import InitVar, dataclass
from pathlib import Path
from enum import Enum
from typing import assert_never

from ruamel.yaml import YAML

REPO_ROOT = Path(__file__).resolve().parent.parent
WORKFLOWS = REPO_ROOT / ".github" / "workflows"

#: The one list of gated workflows (file names under .github/workflows).
GATED_WORKFLOWS_FILE = REPO_ROOT / "scripts" / "gated-workflows.txt"

#: The branch pattern a candidate is pushed to.
CANDIDATE_BRANCHES = "candidate/**"

#: The fragment every gated job's `if:` must carry, so a pull request from a
#: candidate branch does not run what the push to that branch already ran.
CANDIDATE_PR_SKIP = "!startsWith(github.head_ref, 'candidate/')"

#: The local entry points whose every recipe must be run by candidate CI or be
#: local-only.
LOCAL_ROOTS = ("check", "check-local-only", "gate")

#: Recipes no hosted runner can run, each with its reason. Only an input a
#: hosted runner cannot have earns an entry; "it is slow" does not. Every entry
#: must be reached from `LOCAL_ROOTS` and run by no gated workflow.
LOCAL_ONLY: dict[str, str] = {
    "traversal-verify": "needs the pinned TSGU checkout (TSGU_DIR), which is not public",
    "check-grounding": "needs the CLAN CHECK wrapper (CHATTER_CLAN_RUN); hosted runners have no CLAN",
    "examples-check": "needs the CLAN CHECK wrapper (CHATTER_CLAN_RUN); hosted runners have no CLAN",
}

#: Recipes candidate CI runs and `check` does not, each with the reason it is
#: kept out of the everyday loop. A check of a few seconds that needs nothing
#: CI provisions belongs in `fast-checks` instead: "CI runs it anyway" is not a
#: reason, because a red candidate costs a whole CI round. Every entry must be
#: called by a gated workflow and not reached by `check`.
CI_ONLY: dict[str, str] = {
    "book": "builds the whole mdBook with its preprocessors and link-checks it; minutes, and needs full git history",
    "check-feature-off": "a second feature set built in its own target directory (1.4 GB; a cold build is 181 crates)",
    "crates-io-foundation-check": "packages each foundation crate as crates.io would, one cargo package build per crate",
    "deps-check": "cargo-deny against the advisory database, which changes outside the repository, so it can turn red with no commit",
    "grammar-generate-check": "needs the pinned upstream tree-sitter CLI (TREE_SITTER_STOCK_CLI), which CI provisions",
    "grammar-test": "needs the tree-sitter CLI, which CI provisions",
    "python-tools-check": "the uv tools project's acceptance tests, 12 s measured on 2026-12-04, above the seconds tier",
    "test-doc": "the workspace doctests, one compiled binary per doctest; minutes",
    "test-ui": "the trybuild UI suite, one cargo build per fixture; minutes",
    "test-workspace": "the tests `check` runs at the inner-loop tier, here at the strict tier with snapshot hygiene (cargo-insta)",
    "wasm-check": "a second build for the wasm32 target, which needs that target installed",
}

#: Local PREVIEWS of what candidate CI checks natively, each with the CI jobs
#: that do the real check. Not an exception to the gate: a different meaning
#: from LOCAL_ONLY, which names checks CI cannot run at all. A preview runs a
#: platform's check from the wrong host (Linux and Windows Clippy through zig
#: on macOS), so CI does not run it; CI runs the check itself. Every entry must
#: be reached from `LOCAL_ROOTS` and run by no gated workflow.
PREVIEWS: dict[str, str] = {
    "cross-build-if-needed": "decides whether to run cross-build; see below",
    "cross-build": (
        "Linux and Windows Clippy from any host; CI's rust-clippy and "
        "Cross-platform's clippy jobs lint those platforms natively"
    ),
}

#: The composite action that installs the Tauri Linux system libraries, the
#: file in it that owns their list, and the marker proving a file names them.
#: The owner must contain the marker, so moving the list out of it fails here
#: instead of leaving the check guarding an empty file.
#:
#: The list once sat inline in four workflows, three of them carrying a comment
#: saying "same list as ci.yml", and a fifth Linux workflow (`release-lint.yml`,
#: since removed) was written without it. It failed on the v0.16.0 release tag
#: on 2026-08-27, and no local check could have caught it, because CI is Linux
#: and development is macOS.
#:
#: What this checks, exactly: the libraries are named in ONE place. What it does
#: NOT check: whether a Linux job that NEEDS them remembered to call the action.
TAURI_DEPS_ACTION = ".github/actions/tauri-linux-deps"
TAURI_DEPS_MARKER = "libwebkit2gtk"
TAURI_DEPS_OWNER = f"{TAURI_DEPS_ACTION}/packages.txt"

#: The composite action every gated job sets up through. It must install
#: `just` with taiki-e/install-action, so moving the install out of it fails
#: here instead of leaving every job without `just`.
SETUP_ACTION = ".github/actions/setup"
SETUP_ACTION_FILE = f"{SETUP_ACTION}/action.yml"
INSTALL_ACTION = "taiki-e/install-action@"

#: Command lines that are provisioning rather than checks. These legitimately
#: stay as raw commands: they install the tools the recipes then use, or hand
#: a value to a later step.
PROVISIONING = re.compile(
    r"^(sudo\s+apt|apt-get|npm\s+(ci|install)|cargo\s+install|"
    r"rustup\s|pip\s+install|brew\s+install|echo\s|mkdir\s)"
)

_NAME = r"[A-Za-z_][A-Za-z0-9_-]*"

#: A command line that invokes a recipe. Only a `just` at the START of a
#: command counts: `echo "  just regen"` in an error message, or a comment that
#: mentions a recipe, calls nothing. Matching anywhere in the line, as this
#: checker once did, made `node-types-check` appear to call `regen` because its
#: error message tells the reader to run it.
_JUST_CALL = re.compile(rf"^[@-]*just\s+({_NAME})(?=\s|$)")

#: A command line that does nothing but invoke a recipe (no `;`, `&` or `|`
#: chaining another command after it).
_ONLY_JUST_CALL = re.compile(rf"^[@-]*just\s+({_NAME})(\s+[^;&|]*)?$")

#: How an interpolation (`{{ ... }}`) in a dumped recipe body is rendered.
#: Its value is not known until the recipe runs, and no call is decided by it.
_INTERPOLATION = "{{...}}"


# --- The recipe graph -------------------------------------------------------


class _Mint:
    """The private token only `RecipeGraph` holds, so a `RecipeName` cannot be
    made from a bare string anywhere else."""


_MINT = _Mint()


@dataclass(frozen=True, order=True)
class RecipeName:
    """A recipe the justfile defines. Minted only by `RecipeGraph`, which
    resolves names against the dumped graph; holding one proves the recipe
    exists."""

    value: str
    mint: InitVar[_Mint]

    def __post_init__(self, mint: _Mint) -> None:
        if mint is not _MINT:
            raise TypeError("a RecipeName is minted only by RecipeGraph")

    def __str__(self) -> str:
        return self.value


@dataclass(frozen=True)
class Invocation:
    """One dependency: the recipe it runs and the arguments it passes."""

    recipe: RecipeName
    arguments: tuple[str, ...]


@dataclass(frozen=True)
class Recipe:
    """One justfile recipe, as `just --dump` reports it."""

    name: RecipeName
    private: bool
    dependencies: tuple[Invocation, ...]
    body_calls: tuple[RecipeName, ...]
    #: True when every command only calls another recipe, so the recipe checks
    #: nothing itself and is covered exactly when its callees are.
    aggregator: bool

    def calls(self) -> tuple[RecipeName, ...]:
        """Every recipe this one runs: its dependencies, then its body calls."""
        return tuple(d.recipe for d in self.dependencies) + self.body_calls


def _expression_text(expression: object) -> str:
    """A dumped argument or body fragment as text: a string is itself; any
    other expression is an interpolation whose value is not known here."""
    return expression if isinstance(expression, str) else _INTERPOLATION


def body_commands(body: Iterable[Iterable[object]]) -> tuple[str, ...]:
    """A dumped recipe body as its command lines: fragments joined, each line
    stripped, blank lines and `#` comments (the shebang included) removed."""
    lines = ("".join(_expression_text(f) for f in line).strip() for line in body)
    return tuple(line for line in lines if line and not line.startswith("#"))


class RecipeGraph:
    """Every recipe from one `just --dump --dump-format json`, its names
    admitted once. Names a recipe calls that nothing defines are kept in
    `undefined`, and the edges to them are dropped."""

    def __init__(self, dump: Mapping[str, object]) -> None:
        recipes = dump.get("recipes")
        if not isinstance(recipes, dict):
            raise SystemExit(
                "`just --dump` gave no recipes table; this checker is stale"
            )
        self._names = {name: RecipeName(name, _MINT) for name in recipes}
        undefined: set[str] = set()
        self._recipes: dict[RecipeName, Recipe] = {}
        for name, entry in recipes.items():
            dependencies: list[Invocation] = []
            for dependency in entry["dependencies"]:
                target = self.resolve(dependency["recipe"])
                if target is None:
                    undefined.add(dependency["recipe"])
                    continue
                arguments = tuple(_expression_text(a) for a in dependency["arguments"])
                dependencies.append(Invocation(target, arguments))
            commands = body_commands(entry["body"])
            body_calls: list[RecipeName] = []
            for command in commands:
                match = _JUST_CALL.match(command)
                if match is None:
                    continue
                target = self.resolve(match.group(1))
                if target is None:
                    undefined.add(match.group(1))
                else:
                    body_calls.append(target)
            recipe_name = self._names[name]
            self._recipes[recipe_name] = Recipe(
                name=recipe_name,
                private=bool(entry["private"]),
                dependencies=tuple(dependencies),
                body_calls=tuple(body_calls),
                aggregator=all(_ONLY_JUST_CALL.match(c) for c in commands),
            )
        self.undefined = frozenset(undefined)

    @classmethod
    def from_justfile(cls, justfile: Path) -> RecipeGraph:
        """Dump `justfile` with the installed `just` and admit it."""
        dumped = subprocess.run(
            ["just", "--justfile", str(justfile), "--dump", "--dump-format", "json"],
            check=True,
            capture_output=True,
            text=True,
        )
        return cls(json.loads(dumped.stdout))

    def resolve(self, name: str) -> RecipeName | None:
        """The admitted name, or None when the justfile defines no such recipe."""
        return self._names.get(name)

    def recipe(self, name: RecipeName) -> Recipe:
        """The recipe a `RecipeName` proves exists."""
        return self._recipes[name]

    def closure(self, roots: Iterable[RecipeName]) -> frozenset[RecipeName]:
        """The roots and every recipe they reach, through dependencies and
        body calls. Cycles terminate."""
        found: set[RecipeName] = set()
        pending = list(roots)
        while pending:
            name = pending.pop()
            if name in found:
                continue
            found.add(name)
            pending.extend(self._recipes[name].calls())
        return frozenset(found)


# --- Workflow command lines -------------------------------------------------


@dataclass(frozen=True)
class JustCall:
    """A command line that only runs `just <recipe> [args]`."""

    recipe: str


@dataclass(frozen=True)
class Provisioning:
    """A command line that installs a tool or hands a value to a later step."""

    text: str


@dataclass(frozen=True)
class Raw:
    """Any other command line: a check the justfile does not own."""

    text: str


CommandLine = JustCall | Provisioning | Raw


def logical_lines(script: str) -> tuple[str, ...]:
    """A `run:` script as its logical command lines: backslash continuations
    joined, each stripped, blank lines and `#` comments removed."""
    lines: list[str] = []
    pending = ""
    for physical in script.splitlines():
        stripped = physical.strip()
        if stripped.endswith("\\"):
            pending += stripped[:-1].rstrip() + " "
            continue
        lines.append(pending + stripped)
        pending = ""
    if pending:
        lines.append(pending.rstrip())
    return tuple(line for line in lines if line and not line.startswith("#"))


def classify(line: str) -> CommandLine:
    """Which of the three kinds one logical command line is."""
    if (match := _ONLY_JUST_CALL.match(line)) is not None:
        return JustCall(match.group(1))
    if PROVISIONING.match(line):
        return Provisioning(line)
    return Raw(line)


# --- Workflows --------------------------------------------------------------


@dataclass(frozen=True)
class Step:
    """One workflow step: the action it uses and/or the script it runs."""

    uses: str | None
    run: str | None

    def commands(self) -> tuple[CommandLine, ...]:
        """The step's command lines, classified."""
        return tuple(classify(line) for line in logical_lines(self.run or ""))


@dataclass(frozen=True)
class Job:
    """One workflow job: its key, its `if:` condition and its steps."""

    key: str
    condition: str | None
    steps: tuple[Step, ...]


@dataclass(frozen=True)
class PushTrigger:
    """A workflow's `on: push:` trigger."""

    branches: frozenset[str]
    #: True when the push carries a `paths` or `paths-ignore` filter.
    path_filtered: bool


@dataclass(frozen=True)
class Workflow:
    """One workflow file, read as YAML."""

    file: str
    push: PushTrigger | None
    jobs: tuple[Job, ...]


def _load_yaml(text: str) -> object:
    """YAML 1.2, the safe loader: plain dicts, lists and scalars, and `on`
    stays a string key (YAML 1.1 would read it as True)."""
    return YAML(typ="safe", pure=True).load(text)


def _table(value: object, where: str) -> dict[str, object]:
    """A YAML mapping, or a refusal naming where the shape was wrong. `None`
    (a key with no value, such as `push:`) is an empty mapping."""
    if value is None:
        return {}
    if not isinstance(value, dict):
        raise SystemExit(f"{where}: expected a mapping, found {type(value).__name__}")
    return {str(key): item for key, item in value.items()}


def _strings(value: object) -> frozenset[str]:
    """A YAML string or list of strings, as a set."""
    if isinstance(value, str):
        return frozenset({value})
    if isinstance(value, list):
        return frozenset(str(item) for item in value)
    return frozenset()


def read_workflow(file: str, text: str) -> Workflow:
    """Admit one workflow's triggers, jobs and steps."""
    document = _table(_load_yaml(text), file)
    triggers = document.get("on")
    if isinstance(triggers, str):
        triggers = {triggers: None}
    elif isinstance(triggers, list):
        triggers = {str(item): None for item in triggers}
    events = _table(triggers, f"{file}: on")
    push: PushTrigger | None = None
    if "push" in events:
        filters = _table(events["push"], f"{file}: on.push")
        push = PushTrigger(
            branches=_strings(filters.get("branches")),
            path_filtered="paths" in filters or "paths-ignore" in filters,
        )
    jobs: list[Job] = []
    for key, value in _table(document.get("jobs"), f"{file}: jobs").items():
        job = _table(value, f"{file}: jobs.{key}")
        steps: list[Step] = []
        raw_steps = job.get("steps") or []
        if not isinstance(raw_steps, list):
            raise SystemExit(f"{file}: jobs.{key}.steps: expected a list")
        for raw in raw_steps:
            step = _table(raw, f"{file}: jobs.{key}.steps")
            uses, run = step.get("uses"), step.get("run")
            steps.append(
                Step(
                    uses=uses if isinstance(uses, str) else None,
                    run=run if isinstance(run, str) else None,
                )
            )
        condition = job.get("if")
        jobs.append(
            Job(
                key=key,
                condition=condition if isinstance(condition, str) else None,
                steps=tuple(steps),
            )
        )
    return Workflow(file=file, push=push, jobs=tuple(jobs))


def read_gated_workflows(text: str) -> tuple[str, ...]:
    """The workflow file names scripts/gated-workflows.txt lists: every line
    that is neither blank nor a `#` comment."""
    return tuple(
        line.strip()
        for line in text.splitlines()
        if line.strip() and not line.startswith("#")
    )


def setup_installs_just(action_text: str) -> bool:
    """Whether the setup action has a taiki-e/install-action step with
    `tool: just`."""
    action = _table(_load_yaml(action_text), SETUP_ACTION_FILE)
    steps = _table(action.get("runs"), f"{SETUP_ACTION_FILE}: runs").get("steps") or []
    if not isinstance(steps, list):
        return False
    for raw in steps:
        step = _table(raw, f"{SETUP_ACTION_FILE}: steps")
        uses = step.get("uses")
        tool = _table(step.get("with"), f"{SETUP_ACTION_FILE}: with").get("tool")
        if isinstance(uses, str) and uses.startswith(INSTALL_ACTION) and tool == "just":
            return True
    return False


def listed_packages(text: str) -> list[str]:
    """The package names in packages.txt, read as install.sh reads them: every
    line that is neither empty nor a `#` comment. A commented-out package is
    not listed, so it cannot satisfy the owner check."""
    return [line for line in text.splitlines() if line and not line.startswith("#")]


# --- Findings ---------------------------------------------------------------


@dataclass(frozen=True)
class UndefinedRecipes:
    """Names a recipe, a gated workflow or this checker uses that the
    justfile does not define, each listed once."""

    names: tuple[str, ...]


@dataclass(frozen=True)
class MissingWorkflow:
    file: str


@dataclass(frozen=True)
class NoCandidateTrigger:
    file: str


@dataclass(frozen=True)
class CandidateTriggerFiltered:
    file: str


@dataclass(frozen=True)
class CandidatePullRequestNotSkipped:
    file: str
    job: str


@dataclass(frozen=True)
class RawCommand:
    file: str
    job: str
    text: str


@dataclass(frozen=True)
class JobWithoutSetup:
    file: str
    job: str


@dataclass(frozen=True)
class PrivateRecipeInCi:
    file: str
    recipe: RecipeName


@dataclass(frozen=True)
class LocalNotRunByCi:
    recipe: RecipeName


class Exemption(Enum):
    """The two tables of recipes the local loop runs and CI does not."""

    LOCAL_ONLY = "LOCAL_ONLY"
    PREVIEWS = "PREVIEWS"


@dataclass(frozen=True)
class ExemptionUnreached:
    table: Exemption
    recipe: RecipeName


@dataclass(frozen=True)
class ExemptionRunByCi:
    table: Exemption
    recipe: RecipeName


@dataclass(frozen=True)
class CiNotInGate:
    recipe: RecipeName


@dataclass(frozen=True)
class CiNotInCheck:
    recipe: RecipeName


class CiOnlyStale(Enum):
    """Why a `CI_ONLY` entry no longer earns its place."""

    REACHED_BY_CHECK = "`check` now runs it"
    NOT_RUN_BY_CI = "no gated workflow runs it"


@dataclass(frozen=True)
class CiOnlyEntryStale:
    recipe: RecipeName
    why: CiOnlyStale


@dataclass(frozen=True)
class TauriOwnerMissing:
    pass


@dataclass(frozen=True)
class TauriOwnerLacksMarker:
    pass


@dataclass(frozen=True)
class TauriListInline:
    file: str


@dataclass(frozen=True)
class SetupLacksJust:
    pass


Finding = (
    UndefinedRecipes
    | MissingWorkflow
    | NoCandidateTrigger
    | CandidateTriggerFiltered
    | CandidatePullRequestNotSkipped
    | RawCommand
    | JobWithoutSetup
    | PrivateRecipeInCi
    | LocalNotRunByCi
    | ExemptionUnreached
    | ExemptionRunByCi
    | CiNotInGate
    | CiNotInCheck
    | CiOnlyEntryStale
    | TauriOwnerMissing
    | TauriOwnerLacksMarker
    | TauriListInline
    | SetupLacksJust
)


def render(finding: Finding) -> str:
    """The one place a finding becomes text."""
    match finding:
        case UndefinedRecipes(names):
            return (
                "the justfile defines no recipe named "
                + ", ".join(f"`{name}`" for name in names)
                + ", but a recipe, a gated workflow or this checker uses it."
            )
        case MissingWorkflow(file):
            return f"{file}: listed in {GATED_WORKFLOWS_FILE.name} but does not exist."
        case NoCandidateTrigger(file):
            return (
                f"{file}: a gated workflow, but it does not run on a push to "
                f"`{CANDIDATE_BRANCHES}`. Add it under `on: push: branches:`."
            )
        case CandidateTriggerFiltered(file):
            return (
                f"{file}: its push trigger has a `paths` or `paths-ignore` filter, so a "
                f"candidate that touches none of those paths gets no run. Remove it."
            )
        case CandidatePullRequestNotSkipped(file, job):
            return (
                f"{file}: job `{job}` does not skip a pull request from a candidate "
                f"branch. Add to its `if:`:\n      {CANDIDATE_PR_SKIP}"
            )
        case RawCommand(file, job, text):
            return (
                f"{file}: job `{job}` runs a command the justfile does not own:\n"
                f"      {text[:72]}\n      Give it a recipe and call that."
            )
        case JobWithoutSetup(file, job):
            return (
                f"{file}: job `{job}` runs `just` but does not set up through the "
                f"action that installs it. Add:\n      uses: ./{SETUP_ACTION}"
            )
        case PrivateRecipeInCi(file, recipe):
            return f"{file}: calls the private recipe `{recipe}`; call a public recipe that runs it."
        case LocalNotRunByCi(recipe):
            return (
                f"`just {recipe}` runs locally and no gated workflow runs it.\n"
                f"      Run it in CI, or add it to LOCAL_ONLY with the reason a hosted "
                f"runner cannot (or to PREVIEWS, naming the CI job that checks it)."
            )
        case ExemptionUnreached(table, recipe):
            return (
                f"{table.value} lists `{recipe}`, which no local entry point "
                f"reaches. Delete the entry."
            )
        case ExemptionRunByCi(table, recipe):
            return f"{table.value} lists `{recipe}`, but candidate CI runs it. Delete the entry."
        case CiNotInGate(recipe):
            return (
                f"CI runs `just {recipe}` and `just gate` does not. Add it to `gate`."
            )
        case CiNotInCheck(recipe):
            return (
                f"CI runs `just {recipe}` and `just check` does not, so it is first met on a "
                f"candidate push.\n      Add it to `fast-checks` if it takes seconds and needs "
                f"nothing CI provisions; otherwise add it to CI_ONLY with the reason."
            )
        case CiOnlyEntryStale(recipe, why):
            return f"CI_ONLY lists `{recipe}`, but {why.value}. Delete the entry."
        case TauriOwnerMissing():
            return (
                f"{TAURI_DEPS_OWNER} is missing; it is the one owner of the Tauri "
                f"Linux system-library list."
            )
        case TauriOwnerLacksMarker():
            return (
                f"{TAURI_DEPS_OWNER} does not list {TAURI_DEPS_MARKER}; it is the one "
                f"owner of the Tauri Linux system-library list."
            )
        case TauriListInline(file):
            return (
                f"{file}: names the Tauri system libraries inline. There is one "
                f"owner:\n      uses: ./{TAURI_DEPS_ACTION}"
            )
        case SetupLacksJust():
            return (
                f"{SETUP_ACTION_FILE} must install `just` with taiki-e/install-action "
                f"(`tool: just`); every gated job sets up through it."
            )
        case _:
            assert_never(finding)


# --- The checks -------------------------------------------------------------


def workflow_findings(workflow: Workflow) -> tuple[list[Finding], list[str]]:
    """Trigger, job and command-line findings for one gated workflow, and the
    recipe names its `just` calls use (admitted later, with every other name)."""
    findings: list[Finding] = []
    called: list[str] = []
    push = workflow.push
    if push is None or CANDIDATE_BRANCHES not in push.branches:
        findings.append(NoCandidateTrigger(workflow.file))
    elif push.path_filtered:
        findings.append(CandidateTriggerFiltered(workflow.file))
    for job in workflow.jobs:
        if job.condition is None or CANDIDATE_PR_SKIP not in job.condition:
            findings.append(CandidatePullRequestNotSkipped(workflow.file, job.key))
        runs_just = False
        for step in job.steps:
            for command in step.commands():
                match command:
                    case JustCall(recipe):
                        called.append(recipe)
                        runs_just = True
                    case Provisioning():
                        pass
                    case Raw(text):
                        findings.append(RawCommand(workflow.file, job.key, text))
                    case _:
                        assert_never(command)
        if runs_just and not any(
            step.uses == f"./{SETUP_ACTION}" for step in job.steps
        ):
            findings.append(JobWithoutSetup(workflow.file, job.key))
    return findings, called


def coverage_findings(
    graph: RecipeGraph,
    roots: frozenset[RecipeName],
    ci_reached: frozenset[RecipeName],
    exempt: Mapping[Exemption, frozenset[RecipeName]],
) -> list[Finding]:
    """Invariant 1: every recipe the local roots reach, other than the roots
    themselves, is run by candidate CI, is in an exemption table, or is an
    aggregator; and every exemption is still reached locally and not run by
    CI."""
    findings: list[Finding] = []
    reached = graph.closure(roots)
    exempted = frozenset().union(*exempt.values())
    for name in sorted(reached - roots):
        if name in ci_reached or name in exempted or graph.recipe(name).aggregator:
            continue
        findings.append(LocalNotRunByCi(name))
    for table, entries in exempt.items():
        for name in sorted(entries):
            if name not in reached:
                findings.append(ExemptionUnreached(table, name))
            elif name in ci_reached:
                findings.append(ExemptionRunByCi(table, name))
    return findings


def check(
    graph: RecipeGraph,
    gated: Iterable[str],
    workflows: Mapping[str, Workflow],
    local_only: Iterable[str],
    previews: Iterable[str] = (),
    ci_only: Iterable[str] = (),
) -> list[Finding]:
    """Every finding about the recipe graph and the gated workflows."""
    findings: list[Finding] = []
    calls: list[tuple[str, str]] = []
    for file in gated:
        workflow = workflows.get(file)
        if workflow is None:
            findings.append(MissingWorkflow(file))
            continue
        found, called = workflow_findings(workflow)
        findings.extend(found)
        calls.extend((file, name) for name in called)

    # Admission: every name used anywhere, resolved once.
    undefined = set(graph.undefined)

    def admit(names: Iterable[str]) -> list[RecipeName]:
        admitted: list[RecipeName] = []
        for name in names:
            resolved = graph.resolve(name)
            if resolved is None:
                undefined.add(name)
            else:
                admitted.append(resolved)
        return admitted

    roots = frozenset(admit(LOCAL_ROOTS))
    ci_only_admitted = frozenset(admit(ci_only))
    exempt = {
        Exemption.LOCAL_ONLY: frozenset(admit(local_only)),
        Exemption.PREVIEWS: frozenset(admit(previews)),
    }
    ci_called: set[RecipeName] = set()
    for file, name in calls:
        for recipe in admit([name]):
            ci_called.add(recipe)
            if graph.recipe(recipe).private:
                findings.append(PrivateRecipeInCi(file, recipe))
    if undefined:
        findings.insert(0, UndefinedRecipes(tuple(sorted(undefined))))

    # Invariant 1: local to CI.
    ci_reached = graph.closure(ci_called)
    findings.extend(coverage_findings(graph, roots, ci_reached, exempt))

    # Invariant 2: CI to gate.
    gate = graph.resolve("gate")
    gate_reached = graph.closure([gate] if gate is not None else [])
    findings.extend(CiNotInGate(name) for name in sorted(ci_called - gate_reached))

    # Invariant 2a: CI to check.
    check_root = graph.resolve("check")
    check_reached = graph.closure([check_root] if check_root is not None else [])
    for name in sorted(ci_called - check_reached - ci_only_admitted):
        findings.append(CiNotInCheck(name))
    for name in sorted(ci_only_admitted):
        if name in check_reached:
            findings.append(CiOnlyEntryStale(name, CiOnlyStale.REACHED_BY_CHECK))
        elif name not in ci_called:
            findings.append(CiOnlyEntryStale(name, CiOnlyStale.NOT_RUN_BY_CI))
    return findings


def provisioning_findings(
    workflows: Mapping[str, Workflow],
    tauri_owner: str | None,
    setup_action: str | None,
) -> list[Finding]:
    """The Tauri library list has one owner, named by no workflow inline (any
    workflow: the one that broke was not gated), and the setup action installs
    `just`. GitHub's runners do not ship `just`, so a job converted to `just
    <recipe>` without the install fails with "command not found", a CI-only
    failure no local check catches; it happened converting nine steps."""
    findings: list[Finding] = []
    if tauri_owner is None:
        findings.append(TauriOwnerMissing())
    elif not any(p.startswith(TAURI_DEPS_MARKER) for p in listed_packages(tauri_owner)):
        findings.append(TauriOwnerLacksMarker())
    for file in sorted(workflows):
        scripts = (step.run or "" for job in workflows[file].jobs for step in job.steps)
        if any(TAURI_DEPS_MARKER in script for script in scripts):
            findings.append(TauriListInline(file))
    if setup_action is None or not setup_installs_just(setup_action):
        findings.append(SetupLacksJust())
    return findings


def _read_optional(path: Path) -> str | None:
    return path.read_text(encoding="utf-8") if path.exists() else None


def main() -> int:
    graph = RecipeGraph.from_justfile(REPO_ROOT / "justfile")
    gated = read_gated_workflows(GATED_WORKFLOWS_FILE.read_text(encoding="utf-8"))
    workflows = {
        path.name: read_workflow(path.name, path.read_text(encoding="utf-8"))
        for path in sorted(WORKFLOWS.glob("*.yml"))
    }
    findings = check(graph, gated, workflows, LOCAL_ONLY, PREVIEWS, CI_ONLY)
    findings.extend(
        provisioning_findings(
            workflows,
            _read_optional(REPO_ROOT / TAURI_DEPS_OWNER),
            _read_optional(REPO_ROOT / SETUP_ACTION_FILE),
        )
    )
    if findings:
        print("candidate CI and the local loop have drifted:\n", file=sys.stderr)
        for finding in findings:
            print(f"  - {render(finding)}", file=sys.stderr)
        print(
            f"\n{len(findings)} problem(s). The justfile owns the commands; "
            f"workflows own triggers, matrix and provisioning.",
            file=sys.stderr,
        )
        return 1
    print(
        f"ci/gate sync: ok ({len(gated)} gated workflow(s), "
        f"{len(LOCAL_ONLY)} local-only recipe(s), {len(PREVIEWS)} preview(s), "
        f"{len(CI_ONLY)} CI-only recipe(s))"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
