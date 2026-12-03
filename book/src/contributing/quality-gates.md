# Testing and Quality Gates

**Status:** Current
**Last modified:** {{git-dates:page}}

How local verification relates to CI. The local commands themselves live in
[Developer Verification Checks](dev-checks.md), which is their single owner;
the loop that connects them to CI is in [CI and Release](ci-and-release.md#the-development-loop).

## The gate is candidate CI

CI and Cross-platform on a `candidate/**` branch are the gate. `main` and
release tags move only to a commit already green there that also carries the
`local-only` commit status, and the pre-push hook, `just release-tag` and the
tag dispatcher each refuse otherwise. Locally:

- `just check` is the everyday loop: the seconds tier, then Clippy and the
  tests (on the whole workspace, or on the crates you name), then the Linux
  and Windows Clippy preview when the change touches platform-specific code.
- `just push-candidate <name>` pushes a candidate, runs the three checks
  hosted CI cannot (`just check-local-only`) unless they already passed on
  that tree, and posts their result as the `local-only` commit status.
- `just gate` is an optional full local run of every check, not a
  requirement.

`just ci-gate-sync` fails when these drift from CI: a check that runs locally
but in no gated workflow, unless it is named local-only (or a preview of a
check CI runs natively) with its reason; a check CI runs that `gate` does
not; a workflow command no recipe owns; or a gated workflow that does not run,
unfiltered, on `candidate/**`. The gated workflows are listed once, in
`scripts/gated-workflows.txt`.

## Never-regress gates

The CHAT core has five gates that must stay green for any change touching the
grammar, parser, model, validation, serialization or alignment: parser
equivalence, roundtrip idempotency (which carries reference-corpus coverage in
the same test), the generated spec tests, the validation error corpus, and the
gate registry. Each has a fast targeted command, listed with what it protects
under [Testing, Never-Regress Gates](testing.md#never-regress-gates).

Those commands use test-name filters. `--tests <filter>` selects matching tests
across test targets; `--test integration <filter>` selects the consolidated
integration target explicitly. A module filename is not a separate Cargo test
target. Check the selected and passed counts; exit zero with no selected tests
does not verify a contract.

**A red gate is a bug until proven otherwise, never a test expectation to
quietly update.** That rule has teeth in both directions: a diagnostic that
LOOKS better after a change earns the same scrutiny as one that looks worse:
a specific, plausible-looking error message can be a symptom of corruption
rather than an improvement.

## What candidate CI runs

`.github/workflows/ci.yml` (Linux):

| Job | Checks |
|---|---|
| `rust-test` | the gate's evidence protocol (`gate-receipts-test`), formatting, the compiled workspace tests at the strict tier with unreferenced snapshots rejected (`test-workspace`), doctests |
| `rust-clippy` | Clippy over every target of the whole workspace (`-D warnings`), the proc-macro UI suite |
| `feature-off` | Clippy for `talkbank-transform` with default features off |
| `static` | workflow lint (actionlint), the CI sync check, the platform allowlist, the two commit-message checks' own tests, generated node-type constants, the vendored re2c lexer against the pinned re2c |
| `crates-io-foundation` | first-wave crates.io publication readiness |
| `rust` | the required "Rust build + test" check: green only when the five jobs above are |
| `wasm` | the model and re2c parser still compile for `wasm32` |
| `book` | mdBook build, page-date verification and a lychee link check |
| `rust-version-sync` | doc date headers and the test rubric |
| `app-version-sync` | the desktop app version tracks the workspace version |
| `shellcheck` | every tracked shell script, default severity |
| `grammar` | the release verifier tests, generated grammar files current, `tree-sitter test` and the editor queries |
| `dependency-audit` | dependency advisories, licences, sources and bans |
| `python-tools` | the lockfile is current and fetched, the Python tools' ruff, ty and pytest, the strict-lint manifests |

`.github/workflows/cross-platform.yml` runs Clippy, and separately the
compiled tests at the strict tier and the doctests, on macOS and Windows: four
parallel jobs. A pull request from a `candidate/` branch runs no job in either
workflow, because the push to that branch already ran them on the same commit.

The weekly `clippy-rolling.yml` runs Clippy against the newest stable
compiler; `book.yml` publishes the book from `main`; the release workflows
run on tags and by hand.

## What CI does NOT cover

Worth knowing, because these are the gaps where a local run is the only signal:

- **The local-only checks.** `traversal-verify` needs the pinned TSGU
  checkout, which is not public; `check-grounding` and `examples-check` need
  the CLAN CHECK wrapper, which hosted runners lack. They run in
  `just check-local-only`, whose result reaches GitHub as the `local-only`
  commit status that `main` and tags require.
- **Linux on ARM, and Windows with the GNU toolchain.** CI runs Linux x86-64,
  macOS and Windows MSVC. `just cross-build` previews `windows-gnu` Clippy from
  any host; `just check` runs it when the change touches platform-specific
  code.
- **The example claims** in `spec/rules/`, `spec/notation/` and
  `spec/gallery/` are checked in CI by the example harness, but the gap is
  human: a claim revised to match new output passes the harness, so every
  changed claim must be adjudicated in the commit as intended or unintended,
  with its reason on the page, rather than rewritten because the output
  moved.
- **A consumer's behaviour after regenerating a generated module.** A
  differential over generated TEXT is blind to a change in behaviour precisely
  when the text is expected to change; only running the consumer's own suite
  sees it.

## Legacy labels

References to numbered gates such as `G0-G14` come from the predecessor
workspace and name nothing here. There is no Makefile in this repository.
