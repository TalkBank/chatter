# chatter: top-level recipes.
#
# THE DEVELOPMENT LOOP (book: CI and Release):
#
#   just check [crates...]      everyday: seconds-tier checks, then Clippy and
#                               tests (on the named crates, or everything)
#   just push-candidate <name>  push HEAD to candidate/<name>, where CI and
#                               Cross-platform are THE gate; run the checks
#                               hosted CI cannot (`check-local-only`) unless
#                               they already passed on this tree; post the
#                               result as the `local-only` commit status
#   fast-forward main           only to a commit green on a candidate, with
#                               the `local-only` status (the pre-push hook
#                               and the release scripts refuse otherwise)
#
# `just gate` is an optional full local run of everything, not a requirement.
# `just ci-gate-sync` fails when a recipe the local loop runs is neither run
# by candidate CI nor named as local-only, when CI runs a recipe `gate` does
# not, and when a gated workflow runs a command no recipe owns.

set shell := ["bash", "-c"]

# Book toolchain. mdBook + mdbook-mermaid are pinned to current and kept in
# lockstep across the justfile, ci.yml, and book.yml. mdbook-mermaid is a
# preprocessor (it rewrites fenced mermaid blocks) plus the mermaid.min.js and
# mermaid-init.js assets that book.toml loads via additional-js. Link-checking
# is decoupled onto lychee (runs on the built HTML, independent of mdBook).
mdbook_version := "0.5.4"
mdbook_mermaid_version := "0.17.1"
lychee_version := "0.24.2"
book_tools_root := justfile_directory() + "/.tooling/book-tools"

# Run one of the spec binaries, members of the one workspace. Recipes run in
# the justfile's directory, the workspace root, so no manifest path is needed.
# Two recipes stay expanded on purpose and cannot use this: `spec-ca-census`
# adds `--release` (it runs over a corpus) and `form-markers-gen` deliberately
# omits `--quiet`. Do not "tidy" either into `spec_run`; doing so silently
# drops what makes them different.
#
# Recipe descriptions use the `[doc("...")]` attribute where the comment block
# is more than one line, because `just --list` shows only the LAST comment line
# and would otherwise render a sentence fragment.
spec_run := "cargo run --quiet --bin"
book_tools_bin := book_tools_root + "/bin"

# The Clippy lint flags, one owner for `clippy`, `check-feature-off` and
# `cross-build`, so the host and cross-target lints cannot disagree. Staged
# for 0.35.0; see the comment on `clippy` for when the four staging flags go.
clippy_lints := "-D warnings -A clippy::pedantic -A clippy::nursery -D clippy::redundant_clone -D clippy::implicit_clone"

# Default: list available recipes.
default:
    @just --list --justfile {{ justfile() }}

# Build the entire workspace (debug).
build:
    cargo build --workspace

# Build the entire workspace (release).
build-release:
    cargo build --workspace --release

# THE ONE PLACE the compiled-test command and its tier are spelled. Every test
# recipe (`test`, `test-workspace`, `test-spec`, `check`) calls this with its
# tier and, optionally, the packages to test (default: the whole workspace).
#
# THE TIER. `CHATTER_GATE_TIER` is what a gate's `Precondition` is compared
# against: an input this checkout does not have is a SKIP at `inner-loop` and
# a hard FAILURE at `pre-push`, the strict tier CI runs (the name is the Rust
# `Tier` value's; it predates candidate CI). Parameterised, and private,
# because the tier belongs to the caller rather than to the command. It was
# exported from `test` on 2026-09-08 and `test-all` depended on `test`, so
# `just gate` inherited `inner-loop` and could have skipped a gate and stayed
# green, which is precisely the state the mechanism exists to forbid.
#
# THE COMMAND follows the tier. `inner-loop` is plain `cargo test`. `pre-push`
# is the same compiled test targets run through `cargo insta test --check
# --unreferenced=reject` with `cargo test` as the runner, so ONE run both tests
# and refuses a snapshot no test loaded (and a changed snapshot fails rather
# than being written for review). cargo-insta never stops at the first failing
# target, which is what `--no-fail-fast` asks of plain `cargo test`.
#
# Why snapshot hygiene at all: on 2026-09-07 there were 399 snapshots no test
# loaded, 2.15 MB, and nothing had ever asked, because the question needs a
# real run. 332 were dead by two independent witnesses (unreferenced by the
# run, and no test function of that name anywhere in the tree) and were
# deleted without changing what the suite proves; the last 56 were resolved on
# 2026-09-08. A witness that can be satisfied by a different function (a grep
# for `fn pho_tier` also matches the accessor `pho_tier(`) is not a witness.
# Until 2026-12-02 hygiene was a second whole workspace test run beside the
# strict one; it is now that run.
#
# `--tests` restricts the run to compiled test targets, because a bare `cargo
# test` ALSO runs doctests, which `test-doc` owns: doctests are merged into one
# binary per crate (edition 2024), so they are cheap to RUN, and the cost the
# inner loop skips is their rustdoc compile.
_test tier *packages:
    #!/usr/bin/env bash
    set -euo pipefail
    export CHATTER_GATE_TIER={{ quote(tier) }}
    selection=({{ if packages == "" { "--workspace" } else { "-p " + replace(packages, " ", " -p ") } }})
    case "$CHATTER_GATE_TIER" in
        inner-loop)
            cargo test "${selection[@]}" --tests --locked --no-fail-fast
            ;;
        pre-push)
            # No `--locked` here: cargo-insta forwards what follows `--` to the
            # test binaries, which reject it. The lockfile is held by
            # `lockfile-check` (`cargo fetch --locked`) in CI's static job.
            cargo insta test --check --unreferenced=reject --test-runner cargo-test "${selection[@]}" --tests
            ;;
        *)
            echo "_test: the tier is inner-loop or pre-push, not '$CHATTER_GATE_TIER'" >&2
            exit 2
            ;;
    esac

# Run the full workspace test suite via cargo. The inner loop.
test: (_test "inner-loop")

[doc("Run the focused source-bound merge, gem and transform contracts.")]
test-merge:
    python3 scripts/run_focused_tests.py talkbank-parser-tests transform_corpus::merge_contracts:: --test integration
    python3 scripts/run_focused_tests.py talkbank-parser-tests gem_ --test integration
    python3 scripts/run_focused_tests.py talkbank-transform transcript_merge_tests:: --test integration

# Qualify shared track ownership at both whole-utterance and word-level entry points.
test-rediarize:
    python3 scripts/run_focused_tests.py talkbank-transform rediarize:: --lib
    python3 scripts/run_focused_tests.py talkbank-parser-tests transform_corpus::rediarize_contracts:: --test integration
    python3 scripts/run_focused_tests.py talkbank-chatter rediarize_tests:: --test integration
    just test-utterance-split

# Verify indexed spans, bullet observation, and error-free admission.
test-source-index:
    python3 scripts/run_focused_tests.py talkbank-transform indexed_source:: --test integration
    python3 scripts/run_focused_tests.py talkbank-parser-tests content_structure_public_view:: --test integration
    python3 scripts/run_focused_tests.py talkbank-parser-tests transform_corpus::serialization_sink_contracts::bullet_body_contracts:: --test integration
    python3 scripts/run_focused_tests.py talkbank-transform json_tests::recovered_bullet_and_codeless_freecode_from_json_are_refused_structurally --test integration

# Verify split boundaries and source-affiliated timing and speaker output.
test-utterance-split:
    python3 scripts/run_focused_tests.py talkbank-transform utterance_split:: --lib
    python3 scripts/run_focused_tests.py talkbank-parser-tests transform_corpus::utterance_split_contracts:: --test integration

# The whole workspace's compiled tests at the STRICT tier, with snapshot
# hygiene, in one run (see `_test`). Needs cargo-insta. CI runs this on Linux,
# and Cross-platform on macOS and Windows.
test-workspace: (_test "pre-push")

# The full TEST set: compiled tests, doctests and the UI suite, every workspace
# member (the spec crates included), at the strict tier, so an absent input
# fails rather than printing a skip. `gate` runs it.
#
# NOT the gate. Candidate CI is the gate. This recipe used to say "what CI
# runs; use before pushing", which was true of the tests and false of
# everything else CI does.
test-all: test-workspace test-doc test-ui

# The workspace's doctests. Their own recipe so CI's jobs and `test-all`
# name one command.
test-doc:
    cargo test --doc --workspace --locked

# The trybuild proc-macro UI suite, `#[ignore]`d without its feature because it
# spawns a cargo build per fixture.
test-ui:
    cargo test -p talkbank-derive --features ui-tests --tests ui_tests --locked

# The example-file specification: every page under spec/rules, spec/notation
# and spec/gallery, judged with both parsers through the runner `chatter
# validate` uses. It also runs inside `just test`; this is the fast loop for
# someone editing examples (pages are read at run time, so editing one
# recompiles nothing).
[doc("Check every example page's claims with both parsers.")]
examples:
    cargo test --quiet -p talkbank-parser-tests --test integration example_specification -- --nocapture

# The CHECK parity inventory against the newest real CLAN CHECK: every
# fixture still draws the CHECK result its adjudication rests on. Run on every
# new CLAN and before further Chatter refinement. Needs CHATTER_CLAN_RUN.
[doc("Re-ground the CHECK parity inventory against the newest CLAN CHECK.")]
check-grounding:
    cargo test --quiet -p talkbank-parser-tests --test integration clan_check_grounding -- --ignored

# The same examples against the newest real CLAN CHECK, both directions in
# one CHECK pass: every example Chatter accepts must be accepted by CHECK too,
# or carry a reason under [[divergence]] in spec/check-divergences.toml; every
# example Chatter rejects and CHECK accepts must carry the maintainer's ruling
# under [[stricter]] there, or be listed in spec/check-stricter-baseline.txt,
# a ratchet that only shrinks. CHECK is not authoritative, but it is the
# first approximation every change is held to. Needs CHATTER_CLAN_RUN, the
# file-mode CLAN wrapper; it fails, never skips, without it. With
# CHATTER_STRICTER_BASELINE=shrink it rewrites the baseline without its
# stale lines, never adding one.
[doc("Hold every example to the newest CLAN CHECK, in both directions.")]
examples-check:
    cargo test --quiet -p talkbank-parser-tests --test integration every_example_agrees_with_check_or_records_why -- --ignored --nocapture

# The spec crates are members of the one workspace, so `test` and `gate`
# already run their tests; this is the scoped loop for spec work alone, at the
# inner-loop tier like `just check <crates>`.
[doc("Run only the spec crates' tests (generators, runtime tools, vocabulary).")]
test-spec: (_test "inner-loop" "generators" "spec-runtime-tools" "talkbank-spec-vocabulary")

# The `validation-runner`-off configuration of talkbank-transform (the
# SQL-free surface downstream consumers opt into with
# `default-features = false`). No in-workspace consumer builds it, so
# without this gate feature unification would let it rot silently.
#
# CLIPPY, NOT TESTS. What only this configuration can show is that the
# feature-off surface, tests included, compiles and lints (an import or item
# used only by the runner turns into an unused warning here, and `-D warnings`
# makes it an error). Running its tests proved nothing more: the feature only
# REMOVES items (every gate is `#[cfg(feature = "validation-runner")]`, none is
# `not(...)`, and nothing reads `cfg!` at run time), so each feature-off test is
# also a feature-on test that `test-all` already runs. It ran them until
# 2026-12-01.
#
# ITS OWN TARGET DIRECTORY, DELIBERATELY. `--no-default-features` changes
# feature unification across the whole shared dependency graph, so sharing
# `target/` with every other recipe makes the two evict each other. That is the
# same "two cargo unit configurations, one target dir, no reuse" trap as
# running `cargo check` before `cargo test`.
#
# Measured on the development workstation, 2026-08-04, when this recipe still
# built and ran the tests, crates recompiled per alternation:
#
#                          shared target/     own target dir
#   check-feature-off        68  (17.7 s)      1  ( 1.7 s)
#   the next `just test`    133  (43.3 s)      5  (20.2 s)
#
# So an alternation went from 201 crate rebuilds to 6, and from about 61 s to
# 22 s. The cost is disk: target/feature-off is 1.4 GB beside target/'s 13 GB,
# plus one cold build of it (181 crates, 21 s).

[doc("Clippy with default features off, which CI does and `just test` cannot.")]
check-feature-off:
    CARGO_TARGET_DIR=target/feature-off cargo clippy -p talkbank-transform --no-default-features --all-targets --locked -- {{ clippy_lints }}

# Line/region/function coverage over the whole workspace via cargo-llvm-cov,
# using cargo test (matches the project's test convention). Prints a
# per-crate summary plus a TOTAL row; the archived baseline number lives in
# the wind-down QC tracker. CI wiring is intentionally deferred to the public
# repo: instrumented builds are slow, and gating every push on coverage would
# burn Actions minutes for little signal.
#
# Coverage rebuilds and instruments every test binary, which is memory-heavy.
# On a memory-constrained machine cap the build parallelism with
# CARGO_BUILD_JOBS, e.g. `CARGO_BUILD_JOBS=4 just coverage`.
coverage:
    cargo llvm-cov --workspace --summary-only

# Authored CHAT examples, public fragments and reference journeys measured
# against the source classes in scripts/coverage-scope.toml.
[doc("Measure authored CHAT coverage into a new report directory.")]
coverage-authored OUT:
    uv run --locked --project "{{ justfile_directory() }}/scripts" python scripts/measure_authored_coverage.py {{ quote(OUT) }}

[doc("Rank missed authored coverage by file.")]
coverage-worklist REPORT SCOPE="" LIMIT="20":
    uv run --locked --project "{{ justfile_directory() }}/scripts" python scripts/coverage_worklist.py {{ quote(REPORT) }} --scope {{ quote(SCOPE) }} --limit {{ quote(LIMIT) }}

[doc("Emit the verified coverage targets in a file or directory as TSV.")]
coverage-targets REPORT SCOPE="":
    uv run --locked --project "{{ justfile_directory() }}/scripts" python scripts/coverage_worklist.py {{ quote(REPORT) }} --scope {{ quote(SCOPE) }} --targets

[doc("Compare two authored coverage receipts on unchanged source files.")]
coverage-compare BEFORE AFTER SCOPE="" LIMIT="20":
    uv run --locked --project "{{ justfile_directory() }}/scripts" python scripts/coverage_worklist.py {{ quote(AFTER) }} --before {{ quote(BEFORE) }} --scope {{ quote(SCOPE) }} --limit {{ quote(LIMIT) }}

[doc("Measure which authored coverage gaps one exact test reaches using the recorded executable.")]
coverage-journey REPORT SCRATCH SCOPE SUITE TEST:
    uv run --locked --project "{{ justfile_directory() }}/scripts" python scripts/coverage_journey.py {{ quote(REPORT) }} {{ quote(SCRATCH) }} {{ quote(SCOPE) }} {{ quote(SUITE) }} {{ quote(TEST) }}

[doc("Search a scoped coverage receipt for a qualified variant of an authored CHAT seed.")]
coverage-search REPORT SEED OUT SCOPE PAUSE LIMIT="32" DEPTH="2":
    uv run --locked --project "{{ justfile_directory() }}/scripts" python scripts/coverage_search.py {{ quote(REPORT) }} {{ quote(SEED) }} {{ quote(OUT) }} {{ quote(SCOPE) }} --pause {{ quote(PAUSE) }} --limit {{ quote(LIMIT) }} --depth {{ quote(DEPTH) }}

[doc("Search for authored coverage witnesses using grammar-derived terminator replacements.")]
coverage-search-terminators REPORT SEED OUT SCOPE LIMIT="64" DEPTH="1":
    uv run --locked --project "{{ justfile_directory() }}/scripts" python scripts/coverage_search.py {{ quote(REPORT) }} {{ quote(SEED) }} {{ quote(OUT) }} {{ quote(SCOPE) }} --terminators --limit {{ quote(LIMIT) }} --depth {{ quote(DEPTH) }}

[doc("Qualify grammar-derived terminator variants using both parsers and CLAN CHECK.")]
check-terminator-variants SEED SCRATCH LIMIT="64":
    uv run --locked --project "{{ justfile_directory() }}/scripts" python scripts/check_terminator_variants.py {{ quote(SEED) }} {{ quote(SCRATCH) }} --limit {{ quote(LIMIT) }}

[doc("Qualify the witness search with an authored timed-pause control.")]
check-coverage-search REPORT:
    uv run --locked --project "{{ justfile_directory() }}/scripts" python scripts/check_coverage_search.py {{ quote(REPORT) }}

# Turn an llvm-cov export into an attribution worklist: which functions nothing
# runs, which branches never declined, and how much of the coverage rests on
# tests that FABRICATE their input rather than parsing CHAT.
#
# The measurement command matters and the export cannot record it, so the tool
# makes you state it. Three shapes are floors rather than figures, and the
# tool's docstring says why: `--lib` cannot see the spec system, `-p <crate>`
# reports only that crate's own files, and coverage bought by a fabricated model
# is not coverage in the sense the completeness criterion means.
#
#     cargo +nightly llvm-cov --branch --workspace --tests \
#         --json --output-path /tmp/cov.json
#     just coverage-attribution /tmp/cov.json crates/talkbank-model/src/validation
coverage-attribution EXPORT SCOPE:
    uv run --locked --project "{{ justfile_directory() }}/scripts" python scripts/coverage_attribution.py {{ EXPORT }} --scope {{ SCOPE }} \
        --produced-by "cargo +nightly llvm-cov --branch --workspace --tests"

# The attribution tool's own cases. Every one is a mistake it actually made
# against real llvm-cov output, each of which produced a confident wrong number.
check-coverage-attribution:
    uv run --locked --project "{{ justfile_directory() }}/scripts" python -m unittest discover -s scripts -p test_coverage_attribution.py

# Same coverage run, rendered as a browsable HTML report (local exploration
# of which lines are uncovered). Opens the report when it finishes.
coverage-html:
    cargo llvm-cov --workspace --html --open

[doc("Summarize completed GitHub Actions runs by elapsed workflow, job and step time.")]
[positional-arguments]
ci-timings +RUNS:
    uv run --locked --project "{{ justfile_directory() }}/scripts" python scripts/ci_timings.py "$@"

[doc("Find minimum literal derivations per alternative in a named CHAT grammar rule.")]
grammar-minima RULE:
    uv run --locked --project "{{ justfile_directory() }}/scripts" python scripts/grammar_minima.py {{ quote(RULE) }}

# Documentation gate: build the workspace docs with every rustdoc warning
# (missing docs, broken intra-doc links, private-item links, redundant link
# targets) promoted to an error, then run all doctests. The first-wave crates
# additionally carry `#![deny(missing_docs)]`, so a new undocumented public
# item fails the plain build too. Run this before relying on the docs being
# clean: CI does not yet check docs, so this local gate is what keeps the
# workspace rustdoc-clean (the state established 2026-06-13).
doc-check:
    RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --workspace
    just test-doc

# Lint the whole workspace, spec crates included, in one pass, or only the
# named packages (`just check <crates>` lints the crates it tests). Production
# strictness and test-only allowances live in source. Use the maintained
# verification workflow, not a per-edit lint ritual.
clippy *packages:
    # Single pass: production strictness lives in the workspace [lints]
    # table, which reaches a crate only because that crate declares
    # `[lints] workspace = true`; test relaxation lives in-source (crate-root
    # cfg_attr for unit tests, a crate-root allow block for each integration
    # test target). One flag set = one build profile.
    #
    # `-D warnings` because an EXIT CODE OF ZERO BESIDE A WARNING IS NOT A
    # GATE. This recipe exited 0 with 28 warnings on 2026-08-26, four of them
    # introduced by the commit immediately before, and nobody read them; the
    # same blindness one layer down had let a Rust BINDING pattern that matched
    # every child ship, reported by rustc at warn level, into a maintainer's
    # transcript. A warning we intend to keep gets a scoped `#[allow]` naming
    # the reason, which is a decision in the source rather than noise in a log.
    #
    # STAGED (0.35.0): the workspace tables carry the full strict baseline,
    # but the `pedantic` and `nursery` groups are not yet errors here. Their
    # remaining findings are style and documentation (doc_markdown,
    # must_use_candidate, missing_const_for_fn, too_many_lines and the like)
    # and are being cleared after the release; the two clone lints those
    # groups own stay denied. Everything else is an error: rustc warnings,
    # Clippy's default groups, and every lint the tables deny. Remove the
    # four staging flags from `clippy_lints` when the cleanup lands.
    cargo clippy {{ if packages == "" { "--workspace" } else { "-p " + replace(packages, " ", " -p ") } }} --all-targets --locked -- {{ clippy_lints }}

# Format every workspace member, the spec crates included (one workspace since
# 2026-12-02; when `spec/` was separate, formatting only the root left it
# ungated and nine files drifted unnoticed).
fmt:
    cargo fmt --all

# Check formatting (CI-style; non-mutating).
fmt-check:
    cargo fmt --all -- --check

# Sync the app version (npm manifest and lockfile) to the canonical [workspace.package]
# version in Cargo.toml. Run after bumping the version. (tauri.conf.json has no
# version field by design; the desktop bundle inherits the crate version.)
app-sync:
    uv run --locked --project "{{ justfile_directory() }}/scripts" python scripts/sync-app-version.py --fix

# Verify the app version is in sync everywhere (CI-style; non-mutating).
app-sync-check:
    uv run --locked --project "{{ justfile_directory() }}/scripts" python -m unittest scripts/test_sync_app_version.py
    uv run --locked --project "{{ justfile_directory() }}/scripts" python scripts/sync-app-version.py --check

# Bump the release version EVERYWHERE in one command: the canonical
# [workspace.package] version, all internal path-dep pins, npm manifests, the
# npm lockfile and Cargo.lock. The one remaining manual step (deliberately) is
# writing the `## [X.Y.Z]` CHANGELOG section; the app-version check enforces
# it. `just release X.Y.Z` runs this and every later step; call it alone only
# to do the bump by hand.
release-bump VERSION:
    uv run --locked --project "{{ justfile_directory() }}/scripts" python scripts/sync-app-version.py --bump {{VERSION}}
    cargo update --workspace

# Tag and push vX.Y.Z, fail-closed: refuses on a dirty tree, an unpushed
# HEAD, any version-copy drift, a missing CHANGELOG section, or CI not yet
# green on this exact commit. Mechanizes away the tag-races-CI failure mode
# (v0.5.0, 2026-07-30).
release-tag VERSION:
    bash scripts/release-tag.sh {{VERSION}}

# THE RELEASE, in one command: write the `## [X.Y.Z]` CHANGELOG section, then
# run this on the local `main`. It bumps and commits, runs `just check` unless
# a receipt covers the tree, runs `dist plan`, pushes the candidate, waits for
# the gated workflows itself (stopping at the first red one), pushes `main`
# and tags. Interrupted, run it again: it resumes at the phase git and GitHub
# show. Each step's rule stays with the check that owns it; see
# scripts/release.py. The steps above it remain for doing one step by hand.
[doc("Cut release X.Y.Z end to end: bump, check, candidate, wait for CI, push main, tag. Resumable.")]
release VERSION:
    uv run --locked --project "{{ justfile_directory() }}/scripts" python scripts/release.py {{ quote(VERSION) }}

# Lint GitHub Actions workflows locally (catches expression/action-input/shell
# errors WITHOUT pushing). Config in .github/actionlint.yaml. The default run
# is clean; if it reports something, fix it (do not suppress).
actionlint:
    uv run --locked --project "{{ justfile_directory() }}/scripts" python -m unittest discover -s scripts -p actionlint_compat_integration.py
    uv run --locked --project "{{ justfile_directory() }}/scripts" python scripts/actionlint_compat.py

# Generate in staging and report stale grammar artifacts without rewriting them.
#
# The ONLY check that catches a stale `parser.c`: the Rust build compiles
# whatever `parser.c` is on disk, and `tree-sitter test` does not notice
# either. Needs `TREE_SITTER_STOCK_CLI`, the upstream Tree-sitter executable
# at the release `tree-sitter-version` pins (see scripts/generate_grammar.py).
grammar-generate-check:
    uv run --locked --project "{{ justfile_directory() }}/scripts" python scripts/generate_grammar.py --check

# Regenerate the node-type constants and fail if the committed output moved.
#
# `node_types.rs` says "DO NOT EDIT THIS FILE MANUALLY" and names this script.
# The script was left behind in talkbank-tools when the CHAT core was extracted
# to chatter on 2026-05-29 and deleted there on 2026-06-21 as a "dead CHAT-core
# script", so for three months the banner named a generator this repo did not
# have. Nothing could regenerate and nothing checked, and the file drifted to 8
# missing kinds and 6 constants for kinds the grammar no longer had. Recovering
# the script is only half the fix; this is the half that keeps it true.
#
# Depends on `lockfile-check`, which fetches the locked dependency graph: the
# regeneration bootstrap test reads it with `cargo tree --offline`.
node-types-check: lockfile-check
    #!/usr/bin/env bash
    set -euo pipefail
    uv run --locked --project "{{ justfile_directory() }}/scripts" python -m unittest discover -s scripts -p test_generate_if_changed.py
    # The other generation scripts' tests (checkout admission, traversal
    # regeneration, regeneration order) need no producer, so they run here,
    # where CI runs them too.
    uv run --locked --project "{{ justfile_directory() }}/scripts" python -m unittest discover -s scripts -p test_pinned_checkout.py
    uv run --locked --project "{{ justfile_directory() }}/scripts" python -m unittest discover -s scripts -p 'test_regenerat*.py'
    # Generate to a TEMPORARY file and compare, never `>` straight over the
    # tracked one. The redirection truncates BEFORE node runs, so a generator
    # that crashes leaves an EMPTY `node_types.rs` in the working tree, and the
    # failure then surfaces from `git diff` as "the file changed" instead of
    # from node as "the generator broke". `grammar-generate-check` above
    # uses the same staged-output principle for all tree-sitter outputs.
    generated="$(mktemp)"
    trap 'rm -f "$generated"' EXIT
    node scripts/generate-node-types.js > "$generated"
    if ! diff -u crates/talkbank-parser/src/node_types.rs "$generated"; then
        echo "error: node_types.rs is stale. Regenerate with:" >&2
        echo "  just regen" >&2
        exit 1
    fi
    # The docs file is the HAND-WRITTEN half, and it drifted too: it carried
    # six entries for kinds the grammar no longer had, the same six the Rust
    # file did. Gating only the generated output would keep checking the half
    # nobody edits.
    node scripts/check-node-type-docs.js

# The grammar's own corpus tests and editor queries. `--rebuild` because
# tree-sitter reuses a cached compiled parser that can predate the current
# `src/parser.c`: on 2026-12-10 a stale one passed 39 cases while 33 failed.
# It runs the CLI `TREE_SITTER_STOCK_CLI` names (the release
# `tree-sitter-version` pins, as `grammar-generate-check` and CI use), never
# whatever `tree-sitter` is first on PATH.
grammar-test:
    cd grammar && "${TREE_SITTER_STOCK_CLI:?set TREE_SITTER_STOCK_CLI to the pinned tree-sitter CLI}" test --rebuild
    cd grammar && for q in queries/*.scm; do "$TREE_SITTER_STOCK_CLI" query "$q" ../corpus/reference/edge-cases/postcodes-and-gems.cha >/dev/null || exit 1; done

# The model, re2c lexer and re2c parser must keep compiling for wasm32 (no C
# toolchain).
wasm-check:
    cargo check -p talkbank-model -p talkbank-lexer-re2c -p talkbank-parser-re2c --target wasm32-unknown-unknown --locked

# The CLAN bridge's Windows executable-path admission, compiled from the real
# C source against deterministic Win32 doubles on any host. This is a contract
# test of the bridge's logic, not native Windows or CLAN GUI qualification.
send2clan-win32-doubles:
    bash crates/send2clan/tests/win32-doubles/run.sh

# Every tracked shell script, at shellcheck's default severity.
shellcheck:
    bash scripts/lint/shellcheck-all.sh

# The breaking-change changelog check (scripts/lint/breaking-needs-changelog.sh)
# fires, and stays quiet when it should. Seven cases against a throwaway repo,
# well under a second. No tracked hook runs the check itself; a contributor can
# call it from their own `commit-msg.local`.
breaking-changelog-test:
    bash scripts/lint/test-breaking-needs-changelog.sh

# The red-evidence check (scripts/lint/production-rust-needs-evidence.sh)
# fires, and stays quiet when it should.
#
# The check refuses a commit message for a change to production Rust that
# stages no test, spec, corpus or fixture beside it, unless the message names
# what was red in a `Red:` trailer. Twelve cases, both directions, including
# the near miss that the sibling check's test taught: a filename merely
# CONTAINING "test" (`attests.rs`) is production code, not a test. Like the
# changelog check, no tracked hook runs it.
evidence-gate-test:
    bash scripts/lint/test-production-rust-needs-evidence.sh

# RELEASE-TIME REPORT, deliberately not a check: name every breaking commit
# after REF that did not touch CHANGELOG.md. Its verdict depends on history
# rather than on one commit, so a developer cannot make it pass before pushing.
# Read it while preparing a release. Default REF is the newest reachable tag.
breaking-changelog ref=`git describe --tags --abbrev=0`:
    bash scripts/lint/breaking-needs-changelog.sh --since {{ref}}

# Dependency policy.
deps-check:
    cargo deny --locked check advisories licenses sources
    cargo deny --locked check -D warnings bans
    cargo run --locked -q -p xtask -- check-dependencies

# Point git at the tracked hooks. Run once per clone.
#
# `.git/hooks` does not survive a clone, so an untracked hook is a gate that
# exists on exactly one machine. The one this replaces was untracked, ran two
# checks, and printed "fast gate passed" while letting a broken push through.
#
# REPORTS WHAT IT DISPLACES; see `scripts/report-displaced-hooks.sh`, which is
# what a person actually reads at the moment it matters.
install-hooks:
    git config core.hooksPath .githooks
    @scripts/report-displaced-hooks.sh
    @echo "hooks installed: main and tags move only to a commit green on a candidate branch with the local-only status"

# AN EARLY WARNING, NOT A GATE: type-check and lint the workspace, every
# target kind, for Linux (x86_64-unknown-linux-gnu, without the desktop app)
# and Windows (x86_64-pc-windows-gnu) from any host, one Clippy pass per
# target through cargo-zigbuild and zig. Candidate CI lints natively on Linux
# (CI), macOS and Windows (Cross-platform), so this is only for seeing a
# platform-only lint before pushing; `windows-gnu` is not the `msvc` target CI
# uses. It neither links nor runs anything. Fails, never skips, when
# cargo-zigbuild, zig or a Rust target is missing. See scripts/cross-build.sh.
# `just check` runs it through `cross-build-if-needed` when the change touches
# platform-specific code; run it by hand any time.
cross-build:
    bash scripts/cross-build.sh {{ clippy_lints }}

# Run `cross-build` only when the change (everything since the merge base with
# `origin/main`, uncommitted and untracked files included) touches a file on
# scripts/platform-allowlist.txt or a Cargo manifest; otherwise print one line
# saying why it was skipped. scripts/cross_build_needed.py decides, reading
# the allowlist through the platform-allowlist checker's own parser.
[doc("Run cross-build if the change touches platform-specific code or a Cargo manifest.")]
cross-build-if-needed:
    #!/usr/bin/env bash
    set -euo pipefail
    decision="$(uv run --locked --project "{{ justfile_directory() }}/scripts" python scripts/cross_build_needed.py)"
    case "$decision" in
        run:*)
            echo "cross-build: ${decision#run: }; running it."
            just cross-build
            ;;
        skip:*)
            echo "cross-build skipped: ${decision#skip: }."
            ;;
        *)
            echo "cross-build-if-needed: unexpected decision '$decision'" >&2
            exit 1
            ;;
    esac

# Platform-conditional code, `unsafe` and FFI only in the files that
# scripts/platform-allowlist.txt names (AGENTS.md, Portability). The list is a
# ratchet: a listed file that no longer offends fails too. Seconds. The
# checker's own tests run once, under pytest in `python-tools-check`.
platform-allowlist:
    uv run --locked --project "{{ justfile_directory() }}/scripts" python scripts/check_platform_allowlist.py

# Assert the local loop and candidate CI cannot describe different checks, in
# both directions: every recipe `check`, `check-local-only` or `gate` runs is
# run by a gated workflow (scripts/gated-workflows.txt) or is named local-only
# with its reason; every recipe CI runs, `gate` runs too; and every command a
# gated workflow runs is a recipe or provisioning. Reads the justfile through
# `just --dump --dump-format json` and the workflows as YAML.
ci-gate-sync:
    uv run --locked --project "{{ justfile_directory() }}/scripts" python scripts/test_check_ci_gate_sync.py
    uv run --locked --project "{{ justfile_directory() }}/scripts" python scripts/check_ci_gate_sync.py

# The lockfile is current, and the locked dependency graph is fetched: Cargo
# resolves the manifests without changing the lockfile and downloads what it
# names. No compilation; seconds on a warm machine. Every other `--locked`
# command would fail on a stale lockfile too, but only after its own setup;
# this one fails first. The ONE owner of the fetch: `node-types-check` and
# `python-tools-check`, whose tests read the graph offline, depend on this
# recipe rather than fetching again.
lockfile-check:
    cargo fetch --locked

# THE SECONDS TIER: every check that compiles no Rust and runs in seconds, so
# a formatting slip, a stale lockfile or generated file, a workflow or shell
# lint, a doc date, or a hook, release or changelog script that breaks its own
# test fails before the first compile. Those script tests ran only in `gate`
# and CI until candidate/0.37.0 went red on one, 2026-12-04; `ci-gate-sync`
# now refuses a CI check that `check` does not reach unless CI_ONLY says why. `check` and `gate` both
# start here; CI runs each step in its own job.
fast-checks:
    just lockfile-check
    just fmt-check
    just actionlint
    just ci-gate-sync
    just strict-lints-check
    just platform-allowlist
    just app-sync-check
    just doc-dates
    just test-rubric
    just shellcheck
    just node-types-check
    just gate-receipts-test
    just evidence-gate-test
    just release-verifier-test
    just breaking-changelog-test
    just verify-vendored-lexer

# THE EVERYDAY LOOP.
#
# Candidate CI is the gate (book: CI and Release); this is the fast local
# signal, minutes rather than the whole CI set. It runs the seconds tier, then
# Clippy on this host, then tests at the inner-loop tier `just test` uses.
# With no arguments both cover the whole workspace; name crates to lint and
# test only those, for example `just check talkbank-model talkbank-parser`.
# Last, when the change touches platform-specific code or a Cargo manifest,
# the Linux and Windows lint preview (`cross-build-if-needed`).
#
# Run with no crates, it records the `check` receipt for the tree it checked
# (scripts/gate-receipt.sh), and `just push-candidate` refuses a tree that
# receipt does not cover. A scoped run records nothing: testing only the
# crates edited misses their reverse dependencies, generated artifacts and
# repository-wide checks, which is how candidate/0.36 went red on 2026-12-03.
[doc("Everyday loop: seconds-tier checks, then Clippy and tests (on the named crates, or the whole workspace).")]
check *crates:
    #!/usr/bin/env bash
    set -euo pipefail
    source scripts/gate-receipt.sh
    crates=({{ crates }})
    if [[ ${#crates[@]} -eq 0 ]]; then
        gate_begin check
    fi
    just fast-checks
    just clippy "${crates[@]}"
    just _test inner-loop "${crates[@]}"
    just cross-build-if-needed
    if [[ ${#crates[@]} -eq 0 ]]; then
        gate_finish check
    fi

# THE CHECKS HOSTED CI CANNOT RUN, with a receipt of the tree they passed on.
#
# Each needs an input a hosted runner does not have: `traversal-verify` the
# pinned TSGU checkout (`TSGU_DIR`), `check-grounding` and `examples-check` the
# CLAN CHECK wrapper (`CHATTER_CLAN_RUN`). A missing input FAILS here, before
# anything runs; it never prints a skip. They run one after another, never in
# parallel: concurrent CLAN CHECK runs race.
#
# On success scripts/gate-receipt.sh records the content stamp of the working
# tree as the receipt, and refuses to if the tree changed while the checks
# ran. `just local-only-status` turns a receipt that covers HEAD into the
# `local-only` commit status the release check requires; `just
# push-candidate` reuses a receipt rather than running these again.
#
# CHECK is the first approximation every change is held to: the parity
# inventory re-grounded against the newest real CLAN CHECK, and every example
# Chatter accepts accepted by CHECK too, or a recorded reason.
[doc("Run the checks hosted CI cannot (TSGU, CLAN CHECK) and keep a receipt of the tree.")]
check-local-only:
    #!/usr/bin/env bash
    set -euo pipefail
    : "${TSGU_DIR:?check-local-only needs TSGU_DIR, the pinned TSGU checkout (traversal-verify)}"
    : "${CHATTER_CLAN_RUN:?check-local-only needs CHATTER_CLAN_RUN, the CLAN CHECK wrapper (check-grounding, examples-check)}"
    source scripts/gate-receipt.sh
    gate_begin local-only
    just traversal-verify
    just check-grounding
    just examples-check
    gate_finish local-only

# Post the `local-only` success status on HEAD, from the receipt
# `check-local-only` wrote. Refuses unless the working tree is clean, the
# receipt covers HEAD's tree, and GitHub already has HEAD (push it first).
# scripts/release/require-green-workflows.sh requires this status before
# `main` or a tag moves to the commit. Needs `gh`, logged in.
[doc("Post the local-only commit status on a clean, checked, pushed HEAD.")]
local-only-status:
    #!/usr/bin/env bash
    set -euo pipefail
    source scripts/gate-receipt.sh
    gate_post_status

# Push HEAD to `candidate/NAME` on `origin`, run `check-local-only` unless a
# receipt already covers HEAD's tree, then post the `local-only` status.
# Before the push it refuses a lockfile the dependency policy rejects
# (`deps-check`), which candidate CI would fail only after the push (the
# yanked serde 1.0.229, 2026-12-08).
#
# Pushing first is deliberate: candidate CI starts at once and runs while the
# local-only checks do, and the status needs a commit GitHub has. The pre-push
# hook does not slow a branch push down (it checks only `main` and tags), so
# nothing runs between Git opening its connection and the transfer.
[doc("Push HEAD to candidate/NAME, run the local-only checks unless already passed on this tree, post the local-only status.")]
push-candidate name:
    #!/usr/bin/env bash
    set -euo pipefail
    source scripts/gate-receipt.sh
    if [[ -n "$(git status --porcelain)" ]]; then
        echo 'push-candidate: REFUSED: the working tree is not clean; commit first.' >&2
        exit 1
    fi
    if ! gate_receipt_covers check "$(git rev-parse 'HEAD^{tree}')"; then
        echo "push-candidate: REFUSED: an unscoped 'just check' has not passed on HEAD's tree; run it first." >&2
        exit 1
    fi
    just deps-check
    git push origin {{ quote("HEAD:refs/heads/candidate/" + name) }}
    if gate_receipt_covers local-only "$(git rev-parse 'HEAD^{tree}')"; then
        echo "push-candidate: 'just check-local-only' already passed on this tree; not running it again."
    else
        just check-local-only
    fi
    just local-only-status

# OPTIONAL: every check this repository has, in one local run. Not required
# before a push and posts no status (the `check-local-only` step at its end
# leaves its receipt, which `just push-candidate` then reuses). Candidate CI is
# the gate; this is for seeing the whole set on one machine, for example before
# a release candidate.
#
# It is not quite CI: it runs on one host, so it neither lints nor tests the
# platforms this host is not (Cross-platform does, and `just cross-build`
# previews Linux and Windows lints from any host), and a local pass does not
# prove hosted provisioning.
#
# ORDER: the seconds tier first, then the other checks that compile no Rust,
# then the compiling steps, with the test run and the CHECK comparisons last.
gate:
    just fast-checks
    just python-tools-check
    just grammar-generate-check
    just book
    just clippy
    just check-feature-off
    just grammar-test
    just wasm-check
    just deps-check
    just crates-io-foundation-check
    just test-all
    just check-local-only

# Candidate admission, installer compatibility and executable publication-order
# contracts share this gate/CI selection; new release test files cannot be orphaned.
release-verifier-test:
    node --test scripts/release/*.test.mjs

# Regenerate symbol registry outputs for grammar and Rust consumers.
# The generator list is DISCOVERED, not written here. The drift gate
# (`generated_symbol_sets_are_current`) globs the same `generate_*.js`, so a
# generator cannot be gated-but-never-run, which is what a hand-written list one
# recipe away from a glob eventually produces.
[doc("Regenerate every artifact derived from the symbol registry.")]
symbols-gen:
    node {{ justfile_directory() }}/spec/symbols/validate_symbol_registry.js
    for g in {{ justfile_directory() }}/spec/symbols/generate_*.js; do node "$g" || exit 1; done

# Fail when a doc's `Last modified` header is older than the doc itself.
#
# A ratchet, not a sweep: `scripts/doc-dates-baseline.txt` records the pages
# already stale when this was introduced (116 of them, 56 in the book), and the
# check fails on any NEW one and on any baseline entry that has been fixed but
# left listed, so the list can only shrink. Do not bulk-stamp dates to empty it;
# read the page first.
doc-dates:
    uv run --locked --project "{{ justfile_directory() }}/scripts" python -m unittest discover -s scripts -p test_check_doc_dates.py
    uv run --locked --project "{{ justfile_directory() }}/scripts" python {{ justfile_directory() }}/scripts/check_doc_dates.py --prospective
# Every new or changed test carries the TalkBank test rubric (Guards, Kind,
# Not a type, State, Concurrency): tests are a last resort, after a type or
# typestate has been shown unable to hold the property. Tests from before the
# policy are listed in test-rubric-baseline.tsv, a ratchet that only shrinks.
# scripts/test_rubric.py is an exact copy of the TalkBank workspace checker;
# never edit it here.
test-rubric:
    python3 {{ justfile_directory() }}/scripts/test_rubric.py check {{ justfile_directory() }} --baseline {{ justfile_directory() }}/test-rubric-baseline.tsv
# Regenerate every artifact derived from spec/ (tests, fixtures, registries).
#
# One command for what used to be four hand-typed `cargo run --manifest-path`
# invocations, each carrying its own `--output-dir`. The destinations are
# constants in the registry now, so a generator cannot be aimed at the wrong
# tree. Review the diff before committing.
# REGENERATE EVERY DERIVED ARTIFACT, in dependency order, in ONE command.
#
# Artifacts are derived from the model, grammar, spec and registries,
# each with its own currency test that fails the gate when it is stale. Run one
# at a time they are discovered SERIALLY: on 2026-08-27 a single grammar edit
# took six full gate runs, each failing on the next stale artifact
# (traversal, node types, inventory, observation snapshot, ...). After any
# change under grammar/, spec/ or the registries: `just regen`, then
# `just test`, once.
regen: symbols-gen grammar-gen form-markers-gen model-sources-gen node-types-gen model-doc-grammar-gen traversal-gen schema-gen spec-gen check-mapping-gen

model-doc-grammar-gen:
    python3 scripts/generate_if_changed.py crates/talkbank-derive/references/chat-grammar-nodes.txt python3 scripts/check_chat_manual_anchors.py grammar

grammar-gen:
    uv run --locked --project "{{ justfile_directory() }}/scripts" python scripts/generate_grammar.py

node-types-gen:
    uv run --locked --project "{{ justfile_directory() }}/scripts" python scripts/generate_if_changed.py crates/talkbank-parser/src/node_types.rs node scripts/generate-node-types.js

# Select the source-only package: selecting the runtime package would unify its
# model-runtime feature and compile the consumer before repairing its sources.
model-sources-gen:
    cargo run --quiet -p generators --bin model_sources_gen

# Refresh the schema before later builds embed it. Select only the generator:
# the currency test in the same binary sees the old compile-time schema.
schema-gen:
    cargo test --quiet -p talkbank-transform --test integration generate_schema::generate::generate_chat_file_schema -- --exact --ignored

# The typed views module and its vendored runtime, from the producer at
# tsgu-revision (`TSGU_DIR`, no default). The script builds the producer's
# tool, vendors `vendor/tsgu-kernel` and `vendor/tsgu-runtime`, writes the
# module from the committed upstream Tree-sitter files with
# `views --stock-files`, and verifies all three against one producer commit.
# `views --stock-files` keeps the committed grammar documents as the input.
# `views --stock` instead runs upstream Tree-sitter with its output in scratch.
traversal-gen:
    uv run --locked --project "{{ justfile_directory() }}/scripts" python scripts/regenerate_traversal.py

# Replay the module and vendor stamps against the pinned producer and check the
# vendored file hashes. Needs `TSGU_DIR`; leaves repository artifacts untouched.
[doc("Verify the views module and vendored runtime against the pinned producer.")]
traversal-verify:
    uv run --locked --project "{{ justfile_directory() }}/scripts" python scripts/regenerate_traversal.py --verify

[doc("Check that the Chatter pin matches the current TSGU main commit.")]
check-tsgu-current:
    #!/usr/bin/env bash
    set -euo pipefail
    : "${TSGU_DIR:?TSGU_DIR must name the TSGU checkout}"
    pinned=$(cat "{{ justfile_directory() }}/tsgu-revision")
    latest=$(git -C "$TSGU_DIR" ls-remote --exit-code origin refs/heads/main | cut -f1)
    if [[ "$pinned" != "$latest" ]]; then
        printf 'Chatter pins TSGU %s. TSGU main is %s. Update the pin and regenerate.\n' "$pinned" "$latest" >&2
        exit 1
    fi
    printf 'Chatter pins the current TSGU main commit %s.\n' "$latest"

# The CHECK mapping inventory, `docs/audits/check-parity-audit.md`.
#
# Last in `regen` because it reads `ErrorCode::iter()`, whose enum `spec-gen`
# generates from the code registry: a status change in
# `spec/codes/error-codes.toml` moves a row in this table.
#
# It was in no recipe at all until 2026-09-07, while `check_mapping_audit`
# gated it in `just test` and this file's own header promised that `regen`
# rebuilt every derived artifact. Changing E508's status that day left it
# stale, and the only instruction for repairing it was a sentence inside the
# artifact. That is the serial-discovery failure the `regen` comment above
# already describes, one artifact further on.
[doc("Regenerate the authoritative CHECK assessment book view and mapping index.")]
check-mapping-gen:
    cargo run --quiet -p talkbank-parser-tests --bin audit_check_parity

[doc("Regenerate every artifact derived from spec/.")]
spec-gen: model-sources-gen
    {{ spec_run }} spec_gen

# Report whether every generated artifact is current. Writes nothing.
#
# This is what `every_generated_artifact_is_current` runs; use it for the same
# answer without waiting for the test binary.
[doc("Are the committed generated artifacts current with the specs?")]
spec-check:
    {{ spec_run }} spec_gen -- --check


# What state is the spec system in? Derived from the same code the gates use.
#
# Answers the questions that used to need a grep: how many rule pages there
# are and the status of each one's code, how many example files they hold,
# the CLAN CHECK parity counts, and which gate checks what.
[doc("What state is the spec system in?")]
spec-status:
    {{ spec_run }} spec_status

# Which grammar node types does `corpus/reference/` actually exercise?
#
# A renderer; the computation is `generators::node_coverage` and has its own
# test. Use it when adding grammar rules, to see what the corpus never reaches.
[doc("Which grammar node types does the reference corpus exercise?")]
spec-node-coverage:
    {{ spec_run }} corpus_node_coverage

# A per-mark attestation census for Conversation Analysis notation.
#
# CA is the one region of CHAT chatter has never specified, and the rules it has
# were each added because something broke. This measures what transcribers
# actually do, per mark, so the specification can be written from evidence.
# Reads CHAT meaning only from the typed AST.
[doc("Per-mark attestation census for CA notation. Takes a corpus root.")]
spec-ca-census *ARGS:
    cargo run --quiet --release --bin ca_census -- {{ ARGS }}

# Generate unreviewed CHAT mutation candidates.
#
# Input validity and expected diagnostics require independent review against
# the canonical specs; this legacy byte mutator is not a golden-test oracle.
[doc("Generate unreviewed CHAT mutation candidates; no validity or diagnostic guarantee.")]
spec-perturb *ARGS:
    {{ spec_run }} perturb_corpus -- {{ ARGS }}

# One validated seed, typed terminator spans, and stdout-only candidate output.
[doc("Emit unreviewed terminator deletions from a diagnostic-free CHAT seed.")]
spec-mutation-candidates *ARGS:
    {{ spec_run }} mutation_candidates -- {{ ARGS }}

# Find representative CHAT files in the data repos, for corpus curation.
spec-corpus-candidates *ARGS:
    {{ spec_run }} extract_corpus_candidates -- {{ ARGS }}

# Regenerate every site that carries the CHAT form-marker inventory.
#
# Loading the registry validates it, so there is no separate validate step: a
# generator cannot run over an unchecked registry. The gate that fails when a
# committed artifact disagrees is `generated_form_marker_sites_are_current` in
# spec/tools, which calls these same renderers.
[doc("Regenerate every site carrying the CHAT form-marker inventory.")]
form-markers-gen:
    cargo run -p generators --bin gen_form_markers

# Verify the committed re2c lexer matches lexer.re (and everything it includes).
#
# Uses the exact generator version in re2c-version.toml, read through
# scripts/re2c_pin.py, the reader `.github/actions/re2c` uses for the same pin.
# Run after changing lexer.re or its generated includes; CI's static job and
# `gate` run it too. A currency check is not a parser-behavior test.
verify-vendored-lexer:
    #!/usr/bin/env bash
    set -euo pipefail
    expected="$(python3 -I scripts/re2c_pin.py version)"
    actual="$(re2rust --version | awk '{print $2}')"
    if [[ "$actual" != "$expected" ]]; then
        echo "error: re2rust $actual is installed; expected exactly $expected from re2c-version.toml" >&2
        exit 1
    fi
    cd {{ justfile_directory() }}/crates/talkbank-lexer-re2c
    regenerated="$(mktemp)"
    trap 'rm -f "$regenerated"' EXIT
    re2rust --no-unsafe -W -Wno-nondeterministic-tags --input-encoding utf8 --utf8 \
        --no-generation-date --conditions -o "$regenerated" src/lexer.re
    if cmp -s "$regenerated" src/generated/lexer.rs; then
        echo "vendored lexer is current under re2rust $actual"
    else
        echo "STALE: src/generated/lexer.rs does not match src/lexer.re." >&2
        echo "Regenerate it with the invocation in build.rs, in the same commit." >&2
        exit 1
    fi

# Check first-wave crates.io publication readiness for the foundation crates.
crates-io-foundation-check:
    bash {{ justfile_directory() }}/scripts/release/check-foundation-publication-readiness.sh --allow-dirty

# Install the pinned book toolchain into a repo-local root.
book-install-tools:
    cargo install \
      --root {{ book_tools_root }} \
      mdbook@{{ mdbook_version }} \
      mdbook-mermaid@{{ mdbook_mermaid_version }} \
      lychee@{{ lychee_version }} \
      --locked

# Prove that the mdbook and mdbook-mermaid actually on PATH (the repo-local
# root first, then whatever CI installed) are the pinned versions. Without
# this a stale repo-local install is invisible: on 2026-09-01 the pin said
# 0.5.x while `.tooling/book-tools` still held mdbook 0.4.52, and the only
# symptom was the git-dates preprocessor not running (0.4.x gives it no cwd).
book-tools-check:
    #!/usr/bin/env bash
    set -euo pipefail
    export PATH="{{ book_tools_bin }}:$PATH"
    fail=0
    for pair in "mdbook={{ mdbook_version }}" "mdbook-mermaid={{ mdbook_mermaid_version }}" "lychee={{ lychee_version }}"; do
        tool="${pair%%=*}"; want="${pair#*=}"
        if ! command -v "$tool" >/dev/null 2>&1; then
            echo "book-tools-check: $tool is not installed; run: just book-install-tools" >&2; fail=1; continue
        fi
        got="$("$tool" --version 2>/dev/null | head -n 1 | sed -E 's/^[^0-9]*([0-9]+\.[0-9]+\.[0-9]+).*$/\1/')"
        if [ "$got" != "$want" ]; then
            echo "book-tools-check: $tool is $got, the pin is $want; run: just book-install-tools" >&2; fail=1
        fi
    done
    exit "$fail"

# Build the book and link-check it with the repo's toolchain.
# mermaid renders diagrams; lychee validates internal links on the built
# HTML (--offline skips web links; --root-dir resolves the 404 page's '/').
# The git-dates preprocessor (book.toml) stamps every page with git-derived
# "last changed" dates; its tests run first, and `verify` then proves the
# rendered front page carries the same dates git reports, so a build in which
# the preprocessor silently did not run cannot pass. Needs full git history.
# mdbook runs with the book directory as its cwd; book.toml resolves its
# preprocessor command relative to that directory. Test discovery explicitly
# supplies the scripts directory as the helper import root.
book: book-tools-check
    python3 {{ justfile_directory() }}/scripts/check_chat_manual_anchors.py check
    uv run --locked --project "{{ justfile_directory() }}/scripts" python -m unittest discover -s {{ justfile_directory() }}/scripts -p test_mdbook_git_dates.py
    cd {{ justfile_directory() }}/book && PATH="{{ book_tools_bin }}:$PATH" mdbook build
    uv run --locked --project "{{ justfile_directory() }}/scripts" python {{ justfile_directory() }}/scripts/mdbook_git_dates.py verify --book-root {{ justfile_directory() }}/book --page introduction.md {{ justfile_directory() }}/book/build/index.html
    PATH="{{ book_tools_bin }}:$PATH" lychee --offline --root-dir {{ justfile_directory() }}/book/build {{ justfile_directory() }}/book/build

# Serve the book locally with the repo-local pinned mdBook toolchain.
book-serve: book-tools-check
    cd {{ justfile_directory() }}/book && PATH="{{ book_tools_bin }}:$PATH" mdbook serve

# The gate's evidence end to end: the pre-push hook, the local-only receipt,
# the `local-only` status and the release verdict over canned GitHub answers.
gate-receipts-test:
    bash scripts/test-gate-receipts.sh

# The manifest half of the strict lint baseline (scripts/rust_strict_lints.toml):
# both workspace roots declare it at least as strictly, and every member
# inherits it. A crate that forgets `[lints] workspace = true`, or a level
# quietly weakened, fails here before Clippy is reached.
strict-lints-check:
    python3 -I scripts/check_rust_strict_lints.py

# Explicit acceptance checks for the owned uv development-tools project.
# Depends on `lockfile-check`, which fetches the locked dependency graph the
# source-generator dependency control reads offline.
python-tools-check: lockfile-check
    uv sync --locked --project "{{ justfile_directory() }}/scripts" --all-groups
    cd scripts && uv run --locked ruff check .
    cd scripts && uv run --locked ty check
    cd scripts && uv run --locked pytest -q
