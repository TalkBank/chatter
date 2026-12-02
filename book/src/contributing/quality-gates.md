# Testing and Quality Gates

**Status:** Current
**Last modified:** {{git-dates:page}}

How local verification relates to CI. The local commands themselves live in
[Developer Verification Checks](dev-checks.md), which is their single owner;
this page says which of them CI repeats and which it does not.

## Local pre-merge contract

`just gate` is the local publication check; `just push` runs it and then pushes,
so it requires separate push authorization. It does not substitute for every
platform, scheduled or release workflow. See
[dev-checks](dev-checks.md#before-pushing) for what it contains and why each
step catches something the others cannot.

The list is deliberately not reproduced here: a set of commands assembled from
memory forgets the easiest one to forget, `cargo test --doc --workspace`, which
is exactly the one a green `just test` gives no signal about.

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

## What CI actually runs

`.github/workflows/ci.yml` is the authoritative shared signal, and it runs
these jobs:

| Job | Checks |
|---|---|
| `rust` | build, test, Clippy over all targets (`-D warnings`), and the `spec/` workspace |
| `wasm` | the re2c parser still compiles for `wasm32` |
| `book` | mdBook build plus a lychee link check |
| `rust-version-sync` | version pins in workflows, and doc date headers |
| `app-version-sync` | the desktop app version tracks the workspace version |
| `shellcheck` | every tracked shell script, default severity |
| `grammar` | the grammar's own checks |
| `dependency-audit` | dependency advisories |

Separate workflows cover release-time lint (`release-lint.yml`: clippy plus
the feature-off build on Linux, on a release candidate branch, before a tag is
released, or on demand),
cross-platform builds (`cross-platform.yml`), the weekly scheduled clippy
(`clippy-rolling.yml`), crates.io readiness, and the release and desktop
pipelines.

## What CI does NOT cover

Worth knowing, because these are the gaps where a local run is the only signal:

- **The vendored re2c lexer.** No workflow installs re2c, so nothing verifies
  that the committed lexer matches `lexer.re`. The local `just gate` does run
  `just verify-vendored-lexer`, using the version in `re2c-version.toml` and
  including generated lexer inputs. This is a local publication check, not
  evidence that CI executed it or that the parser's behavior is correct.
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
