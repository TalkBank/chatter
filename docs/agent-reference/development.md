# Development reference

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/docs/agent-reference/development.md)

Read the sections relevant to your task. [AGENTS.md](../../AGENTS.md)
is the canonical policy entry point and resolves workflow conflicts here.
Dated incidents, measurements, versions and paths are historical evidence;
verify current source and live artifacts before relying on them. Inline
repository paths are relative to the repository root unless stated otherwise.

## THE LOOP

The development process combines explicit review with focused verification.
Commit hooks do not substitute for either.

1. **Inner loop: `just test`.** Red first (a type change or a failing test),
   then green. Nothing else runs per edit. **The red must be VISIBLE before
   the implementing edit**: the failing test's output, or the compiler
   refusing the old call sites. A red nobody watched is a red nobody ran, and
   that is what the skipped steps looked like from outside. Review the
   test, spec, corpus or fixture evidence explicitly before committing;
   a `Red:` trailer can name the retained failure without introducing a gate.
2. **Touched `grammar/`, `spec/` or a registry: `just regen`, then `just
   test`, once.** Every derived artifact, one command, dependency order.
   Enforced by each artifact's currency test, which fails the gate when it is
   stale. `just regen` always runs the grammar and traversal generators, so it
   needs `TREE_SITTER_STOCK_CLI`, naming the upstream Tree-sitter executable
   at the release `tree-sitter-version` pins, and `TSGU_DIR`, naming a clean
   checkout at the commit `tsgu-revision` pins; neither has a default (see
   the book's Grammar Workflow).
3. **One review, on the final diff, before the commit.** Five angles: reuse,
   simplification, efficiency, altitude, typestate. Not after every edit.
4. **Every commit reduces the bug count and says what it removed.** A commit
   that adds a defect is negative progress: it costs the fix, the retraction
   and a squash. Write slowly and correctly, and be adversarial toward your
   own tests: a test written to pass covers only the states its author
   listed.
5. **Before push: `just gate` on final candidate content.** It runs the
   locally owned publication checks, including strict test prerequisites.
   A local pass does not prove another platform, hosted provisioning or release
   automation; inspect CI results for the exact candidate. Enforced by
   `.githooks/pre-push`, which refuses a push without the stamp. The stamp is
   a hash of tree content (`scripts/tree-stamp.sh`), so gating a dirty tree
   and then committing the same bytes is valid. The hook also checks each
   pushed tree against that receipt; working-tree equality alone is insufficient.
   The gate includes Clippy, the feature-off build, the Linux and Windows
   cross-build (`just cross-build`) and the platform allowlist
   (`just platform-allowlist`).
6. **No push without the maintainer's word, ever.** No hook can know this; it
   is the standing rule and has no exception.
7. **Release: `just fmt`, `just release-lint`, `just gate`, then apply the
   unpublished-history squash rule in the architecture reference, with the
   CHANGELOG section as the release commit message.**
   The content-bound gate receipt survives a squash; reuse it when the tree is
   unchanged. On the maintainer's word push the squash to
   `candidate/X.Y.Z`, never first to main; when CI, Cross-platform and
   release-lint are green on that commit, fast-forward main to it, then
   `just release-tag X.Y.Z`.

**The spec system owns authored construct/error examples.** The checked-in
reference corpus and boundary tests have complementary obligations. A construct
with no spec example is a gap to investigate. These finite inputs do not require
private corpus access, but contributor execution still needs the documented
toolchains, native dependencies and generator prerequisites. Checked-in fixtures
alone do not establish clean-machine or public-bootstrap readiness.

## Danger rules

1. **`just gate` is the pre-push gate**, and it is the only one. `just test`
   is `--tests` only and cannot see doctests; never substitute it for the
   gate. **The justfile owns maintained verification recipes**;
   `scripts/check_ci_gate_sync.py` checks its selected `GATED_WORKFLOWS`, with
   explicit provisioning, raw-command baseline and exemption handling.
   It does not prove that every hosted workflow or native platform is covered
   locally. Keep the recipe/synchronizer owners authoritative rather than
   mirroring their command lists here.
2. **Never run two cargo-family commands concurrently against one workspace**
   (the root or `spec/`). The target-dir lock serializes them silently.
3. **`grammar/src/parser.c`, `grammar/src/grammar.json` and
   `grammar/src/node-types.json` (the typed traversal generator's inputs),
   `node_types.rs`, `generated_views.rs`, the vendored `vendor/tsgu-kernel`
   and `vendor/tsgu-runtime`, the spec fixtures and snapshot, the symbol and
   form-marker sites, `docs/audits/check-parity-audit.md`, and
   `schema/chat-file.schema.json` are all generated.** Never hand-edit any of
   them; `just regen` rebuilds every one, and a currency test refuses each
   stale one. `tree-sitter test` does not detect a stale `parser.c`. The audit
   was in no recipe until 2026-09-08 while its currency test gated it, which is
   the trap this rule exists to close: a derived artifact outside the one
   command that claims to rebuild them is sprung by an edit that looks
   unrelated. The schema is generated from DOC COMMENTS, so a comment-only
   change is a regeneration.
4. **`release.yml` is generated by cargo-dist; never hand-edit.** Change
   `dist-workspace.toml` and regenerate.
5. **Investigate test failures.** Fix implementation defects autonomously
   within the authorized scope. Change expectations only when supported by
   the specification or an existing ruling; never merely to make a test pass.
   Ask about unresolved semantic changes, especially `cleaned_text()`, overlap
   markers, CA notation, lengthening, zero-words and CST structure.
6. **No panics, in production or in tests**: typed errors, no
   `unwrap`/`expect`/`panic!`. Both workspace lint tables carry the strict
   baseline (`scripts/rust_strict_lints.toml`): `unsafe_code` denied, Clippy's
   `all`, `pedantic` and `nursery` groups, and the panic family, catch-all
   arms and clone lints denied. Tests are held to it too and return `Result`;
   there is no crate-root or file-wide relaxation. Every crate declares
   `[lints] workspace = true`, and `just strict-lints-check` (in the gate)
   refuses a crate that does not, or a level that was weakened. An `allow` is
   item-scoped with a `// Reason:` comment, and only for `unsafe` FFI items and
   the module that includes re2c's generated lexer.
7. **Never create ad hoc `.cha` test files.** Use `corpus/reference/` or the
   spec system. Every error code tests through its `spec/rules/<CODE>/`
   page and example files.
8. **Program stack discipline:** `main()` spawns the program onto a 16 MiB
   thread; never move program logic onto the bare OS main thread. Gate:
   `crates/chatter/tests/integration/stack_limit_tests.rs` (Unix startup control;
   native Windows acceptance is separate).
9. **Commit review is explicit, not an automatic gate.** Review breaking-change
   notes and production-change evidence before committing. The tracked commit
   hooks only chain to optional contributor-owned local hooks. The standalone
   scripts remain available for deliberate review; retirement is not a bypass
   flag and does not change publication authorization or release checks.
10. **Ratchets only fall, and they fall in the commit that earned it.** The
    gates in `crates/talkbank-parser-tests/src/` hold reviewed baselines:
    `fabricated_ast` (per-crate `CEILING` on `new_unchecked` and
    `from_checked_literal`, and `PARSER_UNLOCATED_CEILING` on production
    `Location::Unlocated` in the parser crates), `content_catch_alls`
    (`UNPROTECTED`) and `error_code_demonstration` (`UNDEMONSTRATED`). A
    ceiling above reality is a failure like a ceiling below it, so a cleanup
    is banked by editing the `const` the gate names; the gate prints the
    replacement row. Every gate's probes must fail on a planted violation
    (`gates::every_gate_fails_on_a_planted_violation`), and a limit a probe
    cannot reach is declared as an unproven rule, mirrored in
    `tests/integration/gates.rs`. See `book/src/contributing/testing.md`.
11. **`clippy` is part of the pre-push gate and per-push CI, not inner-loop.**
    `just clippy` and `just clippy-spec` run it with `-D warnings` over all
    targets of both workspaces, as the strict lint baseline requires;
    `just cross-build` runs it for Linux and Windows too. A finding you intend to
    keep gets a scoped `#[expect]` or `#[allow]` naming the reason. Do not
    add other checks to the gate without the maintainer.

## Building, testing, releasing

- Dev commands: the `justfile` and `book/src/contributing/dev-checks.md`.
- **Parser and model regression contracts:** the backend comparison
  `equivalence_reference_corpus` in `talkbank-parser-re2c` (both backends over
  the reference corpus, identical models) and `equivalence_legal_specification_examples`
  (the same over every legal specification example); the complete
  `roundtrip_reference_corpus` transcript journeys; the example harness
  `example_specification` (`just examples`), which judges every rule,
  notation and gallery example against its page's claim on both parsers and
  roundtrips every valid one; and
  `backends_reject_each_invalid_authored_example` in `talkbank-parser-re2c`, which
  requires both backends to reject each authored invalid example. Follow the testing guide for target selection and
  the distinction between inner-loop prerequisites and strict gate execution.
  Snapshot changes are adjudicated in the commit, never regenerated blindly.
  A diagnostic-set baseline cannot exempt silent acceptance from the 1.0
  contract. Fragment coverage and isolated-fault controls remain separate.
- Releases: cargo-dist on `vX.Y.Z` tags, via two commands and never a hand
  bump or raw `git tag`: `just release-bump X.Y.Z`; the squash goes to
  `candidate/X.Y.Z` and main is fast-forwarded to it only when CI,
  Cross-platform and release-lint are green there; then `just release-tag
  X.Y.Z` (fail-closed on drift, a missing CHANGELOG section, or any of the
  three workflows not green on the exact commit).
  `book/src/contributing/ci-and-release.md`. The desktop version inherits the
  workspace version; `tauri.conf.json` carries no `version` key.

## The book

`book/` owns maintained user/contributor narratives and is built in CI with a
link check (`just book` locally). Crate READMEs, agent references, authored specs,
generated inventories and historical design records have separate roles; route
to their owners instead of duplicating a book chapter. See
[documentation architecture](../../book/src/contributing/documentation-architecture.md).
Release notes are `CHANGELOG.md` via include, never a copy.
