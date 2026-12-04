# Setup

**Status:** Current
**Last modified:** {{git-dates:page}}

Getting a working checkout, and what you need installed for each surface you
might touch. What to RUN once you are set up is in
[Developer Verification Checks](dev-checks.md), which owns that list.

The project targets Windows, macOS and Linux. Commands below use a Unix-style
shell. The `justfile` explicitly uses Bash, including scripts and environment
assignments that cannot be pasted unchanged into PowerShell; Windows
contributors need a Bash environment for those recipes and the native build
tools for their selected target.

## Prerequisites

**Always:**

- **Rust** via [rustup](https://rustup.rs/). Do NOT install a version by hand:
  `rust-toolchain.toml` selects the current stable release and its
  components, and rustup honours that channel selection. Update an existing
  installation with `rustup update stable` before release-candidate verification;
  record `rustc --version --verbose` and `cargo --version` in its evidence.
  Chatter 1.0 supports current stable, with no older-compiler or fixed-MSRV
  promise. A new stable's clippy
  lints are caught by the weekly `clippy-rolling.yml` run and fixed in a
  focused commit.
- **[just](https://github.com/casey/just)** for shared verification and
  generation recipes. Focused Cargo commands are also useful; the `justfile`
  remains the owner of shared checks and their publication sequence.
- **Git and a native compiler/linker.** Rust compilation needs the platform
  toolchain; crates compiling the Tree-sitter C parser also need a C compiler.
  A Rust installation alone does not install every operating-system build tool.

**Per surface, only if you touch it:**

| You are changing | You also need |
|---|---|
| the grammar (`grammar/grammar.js`) | Node.js at `grammar/.nvmrc`, then `cd grammar && npm ci` for the locked upstream Tree-sitter CLI; make that `grammar/node_modules/.bin` directory available to recipes that invoke `tree-sitter`. To regenerate the generated grammar files, also uv for the locked scripts project and `TREE_SITTER_STOCK_CLI` naming an upstream Tree-sitter executable at the release in `tree-sitter-version` (the npm CLI above is one); see [Grammar Workflow](grammar-workflow.md#generator-and-native-runtime-identities) |
| the grammar, so the typed traversal must be regenerated | uv for the locked scripts project and a clean maintainer-provided `tree-sitter-grammar-utils` checkout at `tsgu-revision`; its source is not yet publicly available (see [Grammar Workflow](grammar-workflow.md)) |
| a spec, a registry or anything else `just regen` rebuilds | Both pinned producers above, named by `TREE_SITTER_STOCK_CLI` and `TSGU_DIR`: `just regen` always regenerates the grammar files and the typed traversal, and fails at those steps when either variable is unset |
| the re2c lexer (`crates/talkbank-lexer-re2c/src/lexer.re`) | `re2c` at the exact version in `re2c-version.toml`, which provides the `re2rust` binary; `just verify-vendored-lexer` rejects drift |
| the book | uv for the locked scripts project and `just book-install-tools` (installs pinned mdBook, mdbook-mermaid and lychee into `.tooling/`) |
| the desktop app, or the whole root workspace that includes it | The desktop's native system dependencies and frontend tools; see [Desktop App](../chatter/user-guide/desktop-app.md#build-from-source). The [Linux CI action's package list](https://github.com/TalkBank/chatter/blob/main/.github/actions/tauri-linux-deps/packages.txt) owns the Linux dependency list. |
| pushing a branch (`just check-local-only`, the checks hosted CI cannot run) | the producer checkout named by `TSGU_DIR` (for `just traversal-verify`) and the CLAN CHECK wrapper named by `CHATTER_CLAN_RUN` (for `just check-grounding` and `just examples-check`); a missing one fails the recipe before anything runs |
| the optional full local run (`just gate`) | everything `check-local-only` needs, plus uv for the locked scripts project, Node.js/npm with the grammar CLI available, the upstream Tree-sitter executable named by `TREE_SITTER_STOCK_CLI` (for `just grammar-generate-check`), the pinned re2c tool, book tools, actionlint, shellcheck, cargo-insta and cargo-deny, plus the native dependencies above; inspect `just gate` and [Developer Verification Checks](dev-checks.md) before running it |

The developer recipes select Python through `scripts/.python-version` and
`scripts/uv.lock`. Install that environment with
`uv sync --locked --project scripts --all-groups`; use `just python-tools-check`
for its own Ruff, ty type checking and Python tests. The grammar binding's independent
library compatibility floor does not select this developer-tools interpreter.

Ordinary core parsing and validation do not require a restricted TalkBank corpus
or an inference service. Fetching toolchains, Cargo/npm dependencies and book
tools does require network access unless those inputs are already cached.
Some checks need their own additional tools; a skipped prerequisite is not a
passing check. Grammar regeneration additionally has the generator-access
limitation described above.

## Clone and build

```bash
git clone https://github.com/TalkBank/chatter.git
cd chatter
cargo build -p talkbank-model --locked
```

This starts with the model package, not desktop or all other packages. Select
the package and focused behavior you intend to change. For example, to build
and run the library recipes shown in the book:

```bash
cargo test -p talkbank-transform --test integration book_library_usage_examples
```

Expect the six named examples to run, not a zero-test success. Their source is
included in [Library Usage](../chatter/integrating/library-usage.md). A successful
selection proves that selection only. After installing the whole workspace's
prerequisites, `just test` runs its compiled test targets, and `just check`
adds the seconds-tier checks and host Clippy before them. Durations depend on
the machine, selected features and available build cache.

## One Cargo workspace

The repository is one Cargo workspace, rooted at `Cargo.toml`, with one
lockfile (`Cargo.lock`) and one lint table. Its members are the crates for
parsing, model, validation, transform, CLI, LSP and desktop, the grammar
bindings, `xtask`, and the three spec crates: `spec/tools` (package
`generators`), `spec/runtime-tools` (`spec-runtime-tools`) and
`spec/vocabulary` (`talkbank-spec-vocabulary`).

Plain `cargo` commands from the repository root operate on it. An unqualified
`--workspace` includes the desktop member and its native dependencies, and the
spec crates; select `-p <package>` when you mean a smaller surface. For the
spec crates alone:

```bash
just test-spec   # cargo test -p generators -p spec-runtime-tools -p talkbank-spec-vocabulary --locked
```

That is a scoped loop for spec work; `just test`, `just check` and CI already
run the spec crates' tests with everything else. What the spec crates are for is in
[Spec Tooling](../architecture/spec-tooling.md).

## The recipes

```bash
just --list
```

That is the authoritative catalog and it is worth reading once end to end: it
covers testing, both generators, the spec gates, formatting, the book, doc
dates, the vendored lexer, coverage, and the release commands. This page
deliberately does not reproduce it: a copy would drift and tell contributors
that recipes such as `just test-spec`, `just spec-status`,
`just form-markers-gen`, `just symbols-gen`, `just verify-vendored-lexer` and
`just doc-dates` do not exist.

Which recipes to run, when, and what each costs: [Developer Verification
Checks](dev-checks.md).

## Pushing

CI on a `candidate/**` branch is the gate; `main` and tags are only
fast-forwarded to a commit whose CI and Cross-platform runs are green and which
carries the maintainer's `local-only` commit status. Any branch can be pushed
freely; the pre-push hook checks only a push to `main` or a tag. A push to
`main` sends the local `main` branch, fast-forwarded first: `git push origin
main`.

A maintainer prepares and reviews the candidate, obtains the required
authorization, runs `just check`, commits, and runs `just push-candidate
<name>`. That pushes HEAD to `candidate/<name>`, runs `just check-local-only`
unless it already passed on that exact tree, and posts the `local-only`
status. It is an external action, not a command to run merely to check a
checkout. See [CI and Release](ci-and-release.md#the-development-loop) for the
loop and the authorized publication sequence.

A green `just test` is not a green CI run: CI also runs doctests, Clippy (the
whole workspace on Linux, macOS and Windows, and the feature-off check) and
static checks. `just gate` is an optional full local run of that set on this
host; it is not required before a push.

There is no `make verify`; `just` owns shared verification recipes. Focused
Cargo commands remain appropriate for selected package/test feedback.

## Editor setup

rust-analyzer works out of the box on the root workspace, the spec crates
under `spec/` included; no second linked project is needed.
