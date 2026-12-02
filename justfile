# chatter: top-level recipes.
#
# Uniform shape across the workspace. More commands (cli, lsp, gui, docs)
# arrive in later staging sessions.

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

# The spec workspace is a SECOND cargo workspace, so every spec binary needs its
# manifest named. This was spelled out per recipe and had drifted into two
# spellings of `justfile_directory()`. Two recipes stay expanded on purpose and
# cannot use this: `spec-ca-census` adds `--release` (it runs over a corpus) and
# `form-markers-gen` deliberately omits `--quiet`. Do not "tidy" either into
# `spec_run`; doing so silently drops what makes them different.
#
# Recipe descriptions use the `[doc("...")]` attribute where the comment block
# is more than one line, because `just --list` shows only the LAST comment line
# and would otherwise render a sentence fragment.
spec_run := "cargo run --quiet --manifest-path " + justfile_directory() + "/spec/Cargo.toml --bin"
book_tools_bin := book_tools_root + "/bin"

# The Clippy lint flags, one owner for `clippy`, `clippy-spec`,
# `check-feature-off` and `cross-build`, so the host and cross-target lints
# cannot disagree. Staged for 0.35.0; see the comment on `clippy` for when
# the four staging flags go.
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

# The compiled workspace test targets, at the tier the CALLER names.
#
# `CHATTER_GATE_TIER` is what a gate's `Precondition` is compared against: an
# input this checkout does not have is a SKIP in the inner loop and a hard
# FAILURE at the pre-push gate. Parameterised, and private, because the tier
# belongs to the caller rather than to the command. It was exported from `test`
# on 2026-09-08 and `test-all` depends on `test`, so `just gate` inherited
# `inner-loop` and could have skipped a gate and stayed green, which is
# precisely the state the mechanism exists to forbid and which the recipe
# comment then claimed was impossible.
_test tier:
    CHATTER_GATE_TIER={{ tier }} cargo test --workspace --tests --locked --no-fail-fast

# Run the full workspace test suite via cargo. The inner loop.
test: (_test "inner-loop")

# Native CI's compiled test targets, with strict prerequisite admission.
test-workspace: (_test "pre-push")

# The full TEST set: compiled tests, doctests, both workspaces, the UI suite.
#
# NOT the pre-push gate, which is `just gate` and includes this. This recipe
# used to say "what CI runs; use before pushing", which was true of the tests
# and false of everything else CI does.
#
# `--tests` above restricts the first pass to compiled test targets, because a
# bare `cargo test` ALSO runs doctests: without it, `test` and this recipe both
# ran the whole doctest suite twice over. Doctests are merged into one binary
# per crate (edition 2024), so they are cheap to RUN; the cost is the rustdoc
# compile, which is what the inner loop skips.
# Depends on `test-workspace` at the STRICT tier, not on `test`: this is what `gate`
# runs, so an absent input must fail here rather than print a skip.
test-all: test-workspace test-spec test-doc test-ui

# The root workspace's doctests. Their own recipe so CI's jobs and `test-all`
# name one command.
test-doc:
    cargo test --doc --workspace --locked

# The trybuild proc-macro UI suite, `#[ignore]`d without its feature because it
# spawns a cargo build per fixture.
test-ui:
    cargo test -p talkbank-derive --features ui-tests --tests ui_tests --locked

# The spec workspace, which `--workspace` above does not reach.
#
# `spec/tools` generates the tree-sitter corpus tests, the Rust parser tests
# and the validation fixture corpus, so a break here stops the regeneration
# every other gate depends on. It went untested by CI and by this justfile
# until 2026-08-04.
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

[doc("Run the spec workspace's own tests.")]
test-spec:
    cargo test --manifest-path spec/Cargo.toml --workspace --locked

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

# Lint the root workspace in one pass. Production strictness and test-only
# allowances live in source. The separate spec workspace uses clippy-spec;
# `gate` and CI run both. Use the maintained verification workflow, not a
# per-edit lint ritual.
clippy:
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
    cargo clippy --workspace --all-targets --locked -- {{ clippy_lints }}

# Format BOTH workspaces.
#
# `cargo fmt --all` means "every member of THIS workspace", not "every crate in
# the repository", and `spec/` is a separate workspace. Formatting only the root
# left spec/ ungated from the day it was split out: by 2026-08-04 nine of its
# files had drifted, and nothing ever said so.
fmt:
    cargo fmt --all
    cargo fmt --manifest-path spec/Cargo.toml --all

# Check formatting (CI-style; non-mutating). Both workspaces, same reason.
fmt-check:
    cargo fmt --all -- --check
    cargo fmt --manifest-path spec/Cargo.toml --all -- --check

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
# [workspace.package] version, all internal path-dep pins, npm manifests, and
# both lockfiles. The one remaining manual step (deliberately) is writing the
# `## [X.Y.Z]` CHANGELOG section; the check gates enforce it. Then: commit,
# `just push`, wait for CI, `just release-tag X.Y.Z`.
release-bump VERSION:
    uv run --locked --project "{{ justfile_directory() }}/scripts" python scripts/sync-app-version.py --bump {{VERSION}}
    cargo update --workspace
    cargo update --workspace --manifest-path spec/Cargo.toml

# Tag and push vX.Y.Z, fail-closed: refuses on a dirty tree, an unpushed
# HEAD, any version-copy drift, a missing CHANGELOG section, or CI not yet
# green on this exact commit. Mechanizes away the tag-races-CI failure mode
# (v0.5.0, 2026-07-30).
release-tag VERSION:
    bash scripts/release-tag.sh {{VERSION}}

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
node-types-check:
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

# The grammar's own corpus tests and editor queries.
grammar-test:
    cd grammar && tree-sitter test
    cd grammar && for q in queries/*.scm; do tree-sitter query "$q" ../corpus/reference/edge-cases/postcodes-and-gems.cha >/dev/null || exit 1; done

# Clippy over the spec workspace, which `just clippy` does not reach.
clippy-spec:
    # Same `clippy_lints` as `clippy` above.
    cargo clippy --manifest-path spec/Cargo.toml --all-targets --locked -- {{ clippy_lints }}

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

# Prove the breaking-change changelog gate fires, and stays quiet when it
# should. Seven cases against a throwaway repo, well under a second.
breaking-changelog-test:
    bash scripts/lint/test-breaking-needs-changelog.sh

# Prove the red-evidence commit gate fires, and stays quiet when it should.
#
# The gate refuses a commit that changes production Rust while staging no test,
# spec, corpus or fixture beside it, unless the message names what was red in a
# `Red:` trailer. Twelve cases, both directions, including the near miss that
# the sibling gate's test taught: a filename merely CONTAINING "test"
# (`attests.rs`) is production code, not a test.
evidence-gate-test:
    bash scripts/lint/test-production-rust-needs-evidence.sh

# RELEASE-TIME REPORT, deliberately not a gate: name every breaking commit
# after REF that did not touch CHANGELOG.md. Its verdict depends on history
# rather than on one commit, so a developer cannot make it pass before pushing.
# Read it while preparing a release; the commit-msg hook is what prevents new
# ones. Default REF is the newest reachable tag.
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
    @echo "hooks installed: pre-push now requires a gate stamp (see just gate)"

# Type-check and lint the root workspace, every target kind, for Linux
# (x86_64-unknown-linux-gnu, without the desktop app) and Windows
# (x86_64-pc-windows-gnu) from any host, one Clippy pass per target through
# cargo-zigbuild and zig. Catches platform-only compile and lint errors before
# a push; it neither links nor runs anything. Fails, never skips, when
# cargo-zigbuild, zig or a Rust target is missing. See scripts/cross-build.sh.
cross-build:
    bash scripts/cross-build.sh {{ clippy_lints }}

# Platform-conditional code, `unsafe` and FFI only in the files that
# scripts/platform-allowlist.txt names (AGENTS.md, Portability). The list is a
# ratchet: a listed file that no longer offends fails too. Seconds. The
# checker's own tests run once, under pytest in `python-tools-check`.
platform-allowlist:
    uv run --locked --project "{{ justfile_directory() }}/scripts" python scripts/check_platform_allowlist.py

# Assert CI and the gate cannot describe different checks.
ci-gate-sync:
    uv run --locked --project "{{ justfile_directory() }}/scripts" python scripts/test_check_ci_gate_sync.py
    uv run --locked --project "{{ justfile_directory() }}/scripts" python scripts/check_ci_gate_sync.py

# Refuse a snapshot no test loads.
#
# On 2026-09-07 there were 399 of them, 2.15 MB, and nothing had ever asked:
# the question needs a real run, and the run was blocked. 332 were dead by two
# independent witnesses (unreferenced by the run, and no test function of that
# name anywhere in the tree) and were deleted without changing what the suite
# proves. This is what stops them coming back.
#
# Wired into `gate` on 2026-09-08, when the last 56 were resolved. They fell
# into four families, and each needed the second witness the first sweep
# insisted on: 47 named `.cha` stems no file in the repository has, from a
# corpus layout that was reorganised; 4 belonged to a `snapshot_tests` module
# that kept its name after being rewritten to `assert_eq!`; 3 were superseded
# copies left behind when their test target was renamed, with the live ones
# present under the new name; 1 was the same, one directory up; and 1 named a
# test file that does not exist. The first grep for a surviving `fn` of each
# name said eight were live, which was the grep matching a PREFIX: `fn
# pho_tier` also matches the accessor `pho_tier(`. A witness that can be
# satisfied by a different function is not a witness.
#
# It costs 17.6 s in `gate` on a warm build, measured 2026-09-08, because it is
# a second workspace test run: `cargo insta` can only see which snapshots were
# referenced by running the tests. Folding it into `test-all` would buy that
# back and is deliberately not done here, because `gate` cannot be run without
# the maintainer's word and an unverifiable restructuring of it is worth less
# than 17 seconds.
snapshot-hygiene:
    cargo insta test --unreferenced=reject --workspace


# THE PRE-PUSH GATE. Locally owned publication checks, one content stamp.
#
# It used to be two halves, `gate-fast` and `gate-slow`, and the slow half
# compiled the same code four or five times (tests, clippy, a feature-off
# build in its own target dir, and a second cargo workspace for spec/, each
# a separate cargo unit sharing no artifacts): 10 to 13 minutes, run nine
# times in one day. The feature-off build was moved out to a release-time
# recipe then, and came back on 2026-12-01 with the cross-build, because a
# check that runs only at release time fails only after the release commit is
# public; CI runs it on every push now too.
# Clippy came back into the gate on 2026-11-24, once the strict lint baseline
# (2026-11-20) was clean: a standard counts only when a tool fails on it, and
# Clippy shares the build cache the tests then reuse. Selected CI workflows
# share recipes checked by ci-gate-sync; a local pass does not prove hosted
# provisioning or another platform. Verify CI on the exact candidate.
# `git rev-parse --git-dir`, never a literal `.git`: in a worktree `.git` is a
# file.
#
# ORDER: EVERY CHECK THAT TAKES SECONDS COMES BEFORE THE FIRST COMPILE, so a
# formatting slip, a stale generated file, a workflow or shell lint or a doc
# date fails in seconds instead of after minutes of Clippy and cross-builds.
# The compiling steps follow in their previous order, with the full test run
# and the CHECK comparisons last.
gate:
    #!/usr/bin/env bash
    set -euo pipefail
    source scripts/gate-receipt.sh
    gate_begin
    # Seconds each, no Rust compilation. Stale dependency graphs first.
    cargo metadata --locked --format-version 1 >/dev/null
    cargo metadata --manifest-path spec/Cargo.toml --locked --format-version 1 >/dev/null
    just fmt-check
    just actionlint
    just ci-gate-sync
    just strict-lints-check
    just platform-allowlist
    just app-sync-check
    just doc-dates
    just test-rubric
    just shellcheck
    just breaking-changelog-test
    just evidence-gate-test
    just gate-receipts-test
    just release-verifier-test
    just python-tools-check
    just verify-vendored-lexer
    just node-types-check
    just grammar-generate-check
    just book
    # Compiling from here on. Clippy for both workspaces, then the platforms
    # this host is not: platform-only code type-checked and linted for Linux
    # and Windows, and talkbank-transform with default features off.
    just clippy
    just clippy-spec
    just cross-build
    just check-feature-off
    just traversal-verify
    just grammar-test
    just wasm-check
    just deps-check
    just snapshot-hygiene
    just test-all
    # CHECK, the first approximation every change is held to: the parity
    # inventory re-grounded against the newest real CLAN CHECK, and every
    # example Chatter accepts accepted by CHECK too, or a recorded reason.
    # Local-only (hosted CI has no CLAN); both need CHATTER_CLAN_RUN and
    # fail, never skip, without it.
    just check-grounding
    just examples-check
    gate_finish

# Candidate admission, installer compatibility and executable publication-order
# contracts share this gate/CI selection; new release test files cannot be orphaned.
release-verifier-test:
    node --test scripts/release/*.test.mjs

# Gate, then push. Use this instead of `git push`.
#
# The gate runs BEFORE git opens its connection, deliberately: a long run
# between connection and transfer can stall the push past GitHub's SSH idle
# timeout. That is also why the pre-push hook only READS the gate's stamp and
# runs no checks of its own.
push *ARGS:
    just gate
    git push {{ARGS}}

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
    cargo run --quiet --manifest-path {{ justfile_directory() }}/spec/Cargo.toml -p generators --bin model_sources_gen

# Refresh the schema before later builds embed it. Select only the generator:
# the currency test in the same binary sees the old compile-time schema.
schema-gen:
    cargo test --quiet -p talkbank-transform --test integration generate_schema::generate::generate_chat_file_schema -- --exact --ignored

# The typed views module and its vendored runtime, from the producer at
# tsgu-revision (`TSGU_DIR`, no default). The script builds the producer's
# tool, vendors `vendor/tsgu-kernel` and `vendor/tsgu-runtime`, writes the
# module from the committed upstream Tree-sitter files with
# `views --stock-files`, and verifies all three against one producer commit.
# `views --stock` is avoided at this pin: it removes the grammar's generated
# files before running upstream Tree-sitter and leaves them removed on failure.
traversal-gen:
    uv run --locked --project "{{ justfile_directory() }}/scripts" python scripts/regenerate_traversal.py

# The committed views module and vendored runtime are of the pinned producer
# commit, and no vendored file was edited (`vendor-runtime --verify --module`).
# Needs `TSGU_DIR`, like `traversal-gen`; writes nothing.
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
    cargo run --quiet --release --manifest-path {{ justfile_directory() }}/spec/Cargo.toml --bin ca_census -- {{ ARGS }}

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
    cargo run --quiet --manifest-path {{ justfile_directory() }}/spec/Cargo.toml --bin mutation_candidates -- {{ ARGS }}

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
    cargo run --manifest-path {{ justfile_directory() }}/spec/Cargo.toml -p generators --bin gen_form_markers

# Verify the committed re2c lexer matches lexer.re (and everything it includes).
#
# Uses the exact generator version in re2c-version.toml. Run after changing
# lexer.re or its generated includes; the local publication gate also invokes
# this recipe. A currency check is not a parser-behavior test.
verify-vendored-lexer:
    #!/usr/bin/env bash
    set -euo pipefail
    expected="$(uv run --locked --project "{{ justfile_directory() }}/scripts" python -c 'import tomllib; print(tomllib.load(open("{{ justfile_directory() }}/re2c-version.toml", "rb"))["re2c"]["version"])')"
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

# Gate receipts authorize exact pushed trees, including annotated tags.
gate-receipts-test:
    bash scripts/test-gate-receipts.sh

# The manifest half of the strict lint baseline (scripts/rust_strict_lints.toml):
# both workspace roots declare it at least as strictly, and every member
# inherits it. A crate that forgets `[lints] workspace = true`, or a level
# quietly weakened, fails here before Clippy is reached.
strict-lints-check:
    python3 -I scripts/check_rust_strict_lints.py

# Explicit acceptance checks for the owned uv development-tools project.
python-tools-check:
    # The source-generator dependency control consumes offline Cargo metadata.
    # Provision its locked graph first, including on a fresh CI runner.
    cargo fetch --manifest-path spec/Cargo.toml --locked
    uv sync --locked --project "{{ justfile_directory() }}/scripts" --all-groups
    cd scripts && uv run --locked ruff check .
    cd scripts && uv run --locked mypy
    cd scripts && uv run --locked pytest -q
