# Developer Verification Checks

**Status:** Current
**Last modified:** {{git-dates:page}}

What to run locally, and what each thing costs. The commands are `just`
recipes; `just --list` shows them all.

## The inner loop

```bash
just check                    # seconds tier, Clippy, then the workspace tests
just check <crate> <crate>    # the same, linting and testing only the named crates
just test                     # workspace test binaries alone, complete failure inventory
```

Narrower is better while iterating. Prefer the smallest thing that can fail:

```bash
cargo test -p <crate> --tests <name filter>
cd grammar && tree-sitter test        # grammar-only edits
```

If the needed result is a test run, do not reflexively precede it with
`cargo check`: check-only metadata and test code generation are different build
units, so that can duplicate work. Select the required package, features and
target once. A check-only build is useful when compilation itself is the missing
fact; it does not establish runtime behavior. A zero-test result likewise proves
no behavioral contract. Confirm the expected test names actually ran.

## Deterministic tests and native-platform feedback

Express admission and lifecycle invariants through typestate, ownership and
validated constructors first. Use pure tests for structural and policy logic,
and deterministic doubles for clocks, services and scheduling. Keep spec and
reference-corpus contracts at their real public boundaries. A double cannot
establish a database driver's worker shutdown or an operating system's file
locking behavior; retain thin, isolated native-platform tests for those facts.

Use explicit barriers and acknowledgments rather than sleeps or scheduler luck.
A deadline bounds execution; it is not the synchronization condition. Consume
resource capabilities at lifecycle transitions, and await actual cleanup where
the external API requires it. A passing retry does not resolve an observed
failure.

The shared workspace recipe and native CI use `--no-fail-fast`: all test
binaries run, failures still fail the command, and the result is one repair
inventory rather than successive first-failure discoveries. This flag does not
retry tests or weaken assertions (cargo-insta, which runs the strict tier,
never stops at the first failing target either). CI's test runs use the
strict tier, which requires prerequisites rather than permitting inner-loop
skips: `just test-workspace` runs on Linux in CI and on macOS and Windows in
Cross-platform. The private `_test tier [packages...]` recipe is the one place
the test command and the tier are spelled. A local run
verifies its own platform, not every supported operating system; candidate CI
is where every supported platform is tested, before `main` moves (see
[CI and Release](ci-and-release.md#the-development-loop)), so release
publication is never the first cross-platform test.

## The git hooks

Run `just install-hooks` once per clone. It points `core.hooksPath` at the
tracked `.githooks/` directory, because `.git/hooks` does not survive a clone
and an untracked hook is a gate that exists on exactly one machine.

| Hook | Behavior |
|---|---|
| `pre-commit` | only chains to an optional contributor-owned local hook |
| `commit-msg` | only chains to an optional contributor-owned local hook, forwarding the message path |
| `pre-push` | refuses a push to `main` of any commit other than the local `main`'s, and a push to `main` or a tag whose commit has not passed the gate (the gated workflows green on a candidate branch, and the `local-only` commit status); any other branch push passes untouched |

There are no built-in date, evidence or changelog commit gates. Privacy,
publication metadata, production-change evidence and breaking notes receive
explicit review. Contributor-owned local hooks remain opt-in. `pre-push` runs
no checks of its own: for `main` or a tag it asks GitHub whether the commit
passed the gate (see
[CI and Release](ci-and-release.md#what-the-pre-push-hook-checks)). It does no
work because git has already opened its connection to the remote by the time
a pre-push hook runs, so a multi-minute hook is closed by the SSH idle timeout
and fails a push that had passed.

`just doc-dates` admits each document's publication metadata. Git-derived
headers follow the document's own history automatically; see
[documentation architecture](documentation-architecture.md). Remaining
handwritten dates are checked against actual history and, for pending changes
since the configured upstream, today's date. An explicit staged review can
select `--prospective --snapshot index`, so an unstaged correction cannot
conceal a stale staged header. This is not run automatically on commit.
Detached CI checks actual committed history. Neither Git publication metadata
nor a handwritten date certifies a content review.

**Evidence belongs in the review and history.** If a change
genuinely admits neither a test nor a type, say so in a `Red:` trailer on its
own line in the message body, naming what was red:

```
Red: the compiler, at 14 call sites of Word::new
Red: nothing. A pure deletion; it removes the only caller of X.
```

That trailer is recorded in the history and names a claim a reader can check,
without a bypass variable or automatic commit gate. In this repo a **spec file
counts as the failing test**: a construct or parser bug is fixed by writing the spec first,
and `just regen` turns it into fixtures.

`just evidence-gate-test` and `just breaking-changelog-test` exercise the
retained standalone review-check scripts in both directions; both run in CI's
static checks (and in the optional `just gate`). Their presence does not
reinstall automatic commit hooks.

## Before pushing

Review CLI-affecting changes against the required
[CLIARE compliance process](cliare-compliance.md#required-development-review).
Update its ledger and retain candidate-bound measurement, finding dispositions
and independent subprocess evidence at the coherent acceptance boundary.
Record a no-impact conclusion when existing evidence remains applicable.
This manual review does not add an automatic hook or a per-edit measurement.

```bash
just check                   # the everyday loop: seconds tier, Clippy, tests
just push-candidate <name>   # maintainers: push, local-only checks, status
```

**Candidate CI is the gate.** A candidate is pushed to `candidate/<name>`;
`main` is fast-forwarded to that commit only once CI and Cross-platform are
green on it and it carries the `local-only` commit status. The loop, and what
the pre-push hook requires, are in
[CI and Release](ci-and-release.md#the-development-loop). After maintainer
authorization for the reviewed candidate, `just push-candidate <name>` refuses
a dirty tree, pushes HEAD to `candidate/<name>`, runs `just check-local-only`
unless it already passed on exactly this tree, and posts the `local-only`
status (`just local-only-status`). Do not use it as a local-only verification
command. Anyone else pushes a branch with plain `git push`.

`just check` runs the seconds tier first (`just fast-checks`: the lockfile and
its fetch, formatting, workflow and shell lints, the CI sync check, the
strict-lint manifests, the platform allowlist, app versions, doc dates, the
test rubric and the generated node types), so a trivial failure surfaces in
seconds. Then Clippy over all targets (`just clippy`, with `-D warnings`) and
the tests at the inner-loop tier, both on the whole workspace (the spec crates
included) or both only on the crates you name.

Last, `just check` runs `just cross-build-if-needed`: the Linux and Windows
Clippy preview (`just cross-build`, below) runs only when the change touches
platform-specific code, and otherwise prints one line saying why it was
skipped. "The change" is every file that differs from the merge base with
`origin/main`, uncommitted and untracked files included; it touches
platform-specific code when one of those files is covered by
`scripts/platform-allowlist.txt` (read through the platform-allowlist
checker's own parser, so there is one list) or is a `Cargo.toml` or
`Cargo.lock`. With no `origin/main` to compare with, it runs.
`scripts/cross_build_needed.py` decides, and has its own tests. The preview is
an early warning, not a gate: candidate CI lints all three platforms
natively, so it is neither local-only nor part of the `local-only` status.

`just check-local-only` runs `traversal-verify`, `check-grounding` and
`examples-check`, one after another (concurrent CLAN CHECK runs race), the
three checks that need an input a hosted runner does not have (the pinned TSGU
checkout named by `TSGU_DIR`, and the CLAN CHECK wrapper named by
`CHATTER_CLAN_RUN`). A missing input fails it before anything runs. On
success it keeps a receipt of the tree's content stamp, which `just
local-only-status` turns into the `local-only` commit status once that exact
tree is committed and pushed.

### The optional full local run

`just gate` runs every recipe CI runs, on this host, with
`check-local-only` at its end (which leaves its receipt). It is not required
before a push; use it to see the whole set on one machine, for example before
a release candidate. It runs the seconds tier before its first Rust
compilation, then the other checks that compile no Rust, then the compiling
steps, with the tests and the CHECK comparisons last; the recipe owns the
ordering. It neither lints nor tests the platforms this host is not: CI runs
Clippy and the tests on Linux, and Cross-platform runs them on macOS and
Windows.

`just cross-build` is a preview of Linux and Windows Clippy from any host (it
needs `cargo-zigbuild`, `zig` and the two Rust targets, and fails without
them). `just check` runs it when the change touches platform-specific code
(above); run it by hand any time. It is part of no gate.

**Do not assemble CI by hand from the list below.** A green `just test` is not
a green CI run: `just test` is `--tests` at the inner-loop tier, and doctests
are a separate compilation it cannot see.

Examples of distinct checks that candidate CI or `check-local-only` runs, all
reached by `gate` (not an exhaustive or executable checklist; the current
`justfile` and workflows own membership):

| Step | Catches what nothing else does |
|---|---|
| `just fmt-check` | `cargo test` does not run rustfmt; CI does |
| `just grammar-generate-check` | a stale `parser.c`, `grammar.json` or `node-types.json`, regenerated in staging by the upstream Tree-sitter executable `TREE_SITTER_STOCK_CLI` names, at the release in `tree-sitter-version` |
| `just traversal-verify` | a views module or vendored runtime crate that is not of the producer commit in `tsgu-revision`, or a vendored file that was edited; needs the producer checkout `TSGU_DIR` names, so it is local-only |
| `just test-workspace` | the compiled test suite at the strict tier, with unreferenced snapshots rejected, on Linux, macOS and Windows |
| `just test-doc` | doctests, invisible to `--tests` |
| `just book` | the book renders, publication metadata is present, and offline/internal links resolve; external links are excluded |
| `just doc-dates` | publication metadata follows the repository's Git-derived/header policy |
| `just actionlint`, the two sync checks | workflow syntax and version pins |
| `just platform-allowlist` | new platform-conditional `cfg`, `unsafe` or FFI outside `scripts/platform-allowlist.txt`, and entries that no longer offend |
| `just check-feature-off` | code that compiles only with `talkbank-transform`'s default features on |

`scripts/check_ci_gate_sync.py` checks declared recipe coverage, that every
command a gated workflow runs is a recipe or provisioning, the candidate
triggers, and selected workflow provisioning conventions. It cannot prove a different operating
system's behavior, service availability or arbitrary CI configuration correct.

`just test-all` is the whole test set (`test-workspace`, the compiled tests at
the strict tier with snapshot hygiene; `test-doc`; and `test-ui`, the
proc-macro UI suite) without the lints, the grammar checks and the book.
`gate` runs it.

**`just fmt-check` is not optional.** `cargo test` does not run rustfmt, CI
does, and formatting drift accumulated across 19 files once while every test run
stayed green.

## By surface

**Parser, model, alignment, serialization, roundtrip** (select the affected
contracts; candidate CI still runs the whole set):

```bash
cargo test -p talkbank-parser-tests --test integration roundtrip_reference_corpus::
cargo test -p talkbank-parser-tests --tests gates
```

**Grammar.** Follow the full [Grammar Workflow](grammar-workflow.md);
`tree-sitter test` does NOT detect a stale `parser.c`, so regeneration is
mandatory before any parser behaviour can be trusted.

**Specs, or either registry:**

```bash
just spec-status   # derived state: statuses, verified/deferred, parity counts
just test-spec     # spec crates alone: example codes, manifest, registry drift
```

**The re2c lexer.** After changing `lexer.re` or the generated form-marker code
set it includes, install the exact `re2rust` version named in
`re2c-version.toml`, then run:

```bash
just verify-vendored-lexer
```

The recipe fails before regeneration if the installed generator version differs
from that source of truth, and then compares the generated bytes. It takes
under a second. CI's static checks build the same pinned re2c and run this
recipe on every candidate.

**Docs:**

```bash
just book          # render, metadata checks and offline/internal links
```

Use `just doc-dates` for the broader publication-metadata policy when needed.
Review examples against their source owners; a passing link check does not
establish that a command works or a behavioral claim is true.

## Dependency updates

Review Rust and JavaScript desktop dependency changes together with both
lockfiles. For schema-validation or compiler-helper updates, exercise the
reference corpus and JSON contracts:

```bash
cargo test --locked -p talkbank-parser-tests --test integration -- transform_corpus::json_contracts roundtrip_reference_corpus::
```

For desktop dependency updates, run `npm ci`, `npm run test:unit`, and
`npm run build` from `apps/chatter-desktop`, plus the native bridge tests
from the workspace root:

```bash
cargo test --locked -p chatter-desktop --test validation_bridge
```

These are focused compatibility checks, not release acceptance: they do not
certify signed installers, updater delivery, or native behavior on every target
platform. A manifest-only update does not require grammar regeneration.

## Regeneration

Run a generator only when its inputs changed, and never edit its output:

```bash
just symbols-gen         # spec/symbols/symbol_registry.json
just form-markers-gen    # spec/form_markers/form_marker_registry.json
```

The spec-driven generators (tree-sitter corpus, Rust tests, validation corpus)
are in [Spec Workflow](spec-workflow.md), with every command written out.

Regeneration is not a substitute for choosing the right regression test.

## Failure policy

For CLI subprocess failures, retain the full exit status, stdout and stderr.
Check successful completion before interpreting cache counts or other output:
an empty stream alone cannot distinguish a product failure from a terminated
process. Reproduce the exact failing test before broadening the run.

On Unix, tests that vary the program name should use `CommandExt::arg0` on
the original executable. This avoids giving the shared test executable a
second filesystem name during concurrent launches. Windows uses a temporary
same-filesystem hard link because its command API has no `arg0` override.


A relevant failing check blocks acceptance of the claim it tests. Distinguish
implementation defects, missing prerequisites and unrelated existing failures
using retained receipts and scoped source/history inspection. Preserve unrelated
work; do not reset, stash or create another checkout merely to obtain a green
run. Fix defects within the authorized scope, or state the unresolved cause and
required decision. Never turn a failed or skipped check into a passing receipt.
