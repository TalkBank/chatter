# Chatter agent guidance

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/AGENTS.md)

Canonical guidance for all coding agents. Read applicable nested guidance and
the task-relevant references below.

## The goal: Chatter decides what valid CHAT is

The goal is to determine what reasonable validation means, and enforce it.
The project decides what validation means. Read this before every narrower
rule below; each of them is a case of it.

- `chatter validate` is the authority on validity, under the maintainer's
  rulings. Reproducing current behavior is not the goal. Neither an earlier
  build nor any collection of existing transcripts is a reference: they
  record what was written and accepted, not what is valid.
- Chatter stands on the shoulders of others: CLAN CHECK, the CHAT manual
  and decades of TalkBank practice. CHECK, although not authoritative, is a
  very good first approximation to validity, and every change uses it: run
  the newest CHECK on each new rule's examples and on every file claimed
  valid (`just examples-check`), and keep the CHECK parity inventory
  (`crates/talkbank-parser-tests/tests/check_parity/`) green and re-grounded
  (`clan_check_grounding`) before further refinement.
- The worst outcome is accepting invalid CHAT. Chatter accepting a file
  CHECK rejects is never left silent: it is a missing rule or a recorded
  divergence with its reason. Chatter rejecting what CHECK accepts is
  allowed, since Chatter may be stricter, and CHECK accepting something is
  not a rule by itself.
- The work changes validation semantics so that bad data surfaces as errors.
  Existing files turning invalid under a stricter rule is the intended
  effect, never damage, and a count of them decides nothing. A refactor is
  checked against the authored spec and reference corpus, which record what
  was decided, never against an earlier build's output on other data.
- The test for any development step: a contributor holding only this
  repository must be able to do it. Nothing in development depends on
  transcripts, or on anything derived from them, that the repository does
  not contain.
- For a rule: propose it with the reasoning for why that validation is
  reasonable, the maintainer decides, then Chatter enforces it with an
  authored error example for each bad form and a legal control for each
  allowed one, in `spec/` and `corpus/reference/`.
- Chatter is verified only against that authored material. External
  transcript collections are never a test, gate or qualification input; a
  pattern worth keeping from one is authored here as an example.

## First principle: typestate

Typestate and type-driven design are a firm mandate for every change, in every
language and every repository: new code, old code, fixes, refactors, tests and
test harnesses alike. Nothing below overrides this. Every project here is
long-term, never a one-off: a type is paid for once, while a bug the
architecture permits recurs for the life of the project.

- Test work is aggressive typestate discovery. Ask "What types and consuming transitions can I invent so this invalid setup or operation fails to compile?"
  Invent the missing types and consuming transitions across production code,
  harnesses and fixtures. A retained test's justification must explain the
  residual gap after that design search. Remove the checks and setup that the
  new graph makes redundant, and count those reductions separately from rubric
  annotations.
- No rubberstamping. Test review is groundwork for the
  typestate improvement of production code and what it delivers, never the
  goal. Decide keep, delete or replace-by-type for each test first; only a kept
  test gets rubric lines, and accurate lines never make a weak test worth
  keeping. Never generate rubric text in bulk or report rubric counts or an
  empty baseline as progress; a found type change not made is still owed.
- Before writing code or a test, ask which type change makes the defect
  unrepresentable, and make it. The compiler is the first test.
- Give each distinct meaning its own type and each step a transition
  `fn(Previous) -> Result<Next>` that consumes the earlier state. Put every
  check on the edge that is the only way to make the next state; consumers
  never re-check it.
- No sentinels, bare flags or catch-alls. A closed set is an enum matched
  exhaustively; a flag that chooses between behaviors is an enum; a field that
  only some states use belongs to those states.
- Never replace missing, malformed or failed model data with silent defaults
  or plausible sentinels. They fabricate facts, cause spurious diagnostic
  cascades and can silently corrupt serialized/transformed data. Preserve
  explicit recovery states or propagate rejection. See the
  [design principle](book/src/architecture/chat-model/chat-model.md#no-silent-defaults-or-sentinels).
- After each type change, count what it removed (checks, branches, panics,
  tests). If it removed nothing, the defect was moved, not eliminated.
- Carry computed artifacts and their source/phase identity through transitions.
  Consumers use that evidence instead of reparsing, revalidating or traversing
  again to recover facts already established. Mutation consumes or invalidates
  affected evidence. Review repeated work explicitly and justify each additional
  pass by the distinct result it establishes.
- Every review checks for typestate opportunities explicitly. A fix that could
  have been a type is not finished.

## Portability: one behaviour on every platform

Chatter runs on macOS, Linux and Windows, and nothing it does is
platform-specific. Local checks build on one platform, so a line that
compiles or behaves differently elsewhere is a defect that only candidate CI
(Linux, macOS and Windows) finds.

- **No platform-conditional code** (`cfg(target_os ...)`, `cfg(windows)`,
  `cfg(unix)`, `cfg(target_family ...)`) outside the allowlist: `send2clan`
  (it drives the CLAN application) and the desktop app shell
  (`apps/chatter-desktop`). Everywhere else use `std` and portable crates.
  Existing exceptions are debt to remove, not precedent.
  `scripts/platform-allowlist.txt` lists the permanent entries and the current
  debt, and `just platform-allowlist` (in `just check` and CI) fails on
  anything unlisted and on a listed file that no longer offends: remove its entry in
  the commit that removes its last platform line.
- **No `unsafe` and no FFI outside the same allowlist.** The workspace denies
  `unsafe_code`; a scoped `#[allow(unsafe_code)]` does not satisfy this rule.
- **Paths that identify things are typed and written with `/`.** A
  repository-relative path (an example page, a spec file, a fixture) is a
  value built from its components. Identity, lookup keys and comparisons never
  come from `Path::to_string_lossy`, `Path::display` or concatenated path
  strings; those are for messages. This is the typed-model rule applied to
  paths.
- **Files are written portably:** a temporary file in the destination
  directory, renamed over the target. No per-platform metadata preservation.
- **Tests use portable behaviour only:** no pseudo-terminals, Unix modes, raw
  descriptors or OS-specific timestamps, unless the code under test is on the
  allowlist.
- **Other platforms are linted and tested by candidate CI:** Clippy and the
  tests run on Linux (CI) and on macOS and Windows (Cross-platform) on every
  `candidate/**` push, before `main` moves. `just cross-build` previews Linux
  and Windows (GNU) Clippy from any host through `cargo-zigbuild` and `zig`;
  `just check` runs it when the change (since the merge base with
  `origin/main`, uncommitted files included) touches a file on
  `scripts/platform-allowlist.txt` or a Cargo manifest. It is an early
  warning, not a gate.
- **Use a best-of-class crate before writing infrastructure.** Before writing
  code that is not CHAT domain logic (file writing, paths, locking, caching,
  concurrency, retries, formats, CLI, HTTP, terminal or platform calls),
  look for a crate, in this order: [blessed.rs](https://blessed.rs/crates),
  the hand-curated directory (it lists `tempfile` for temporary files); then
  [lib.rs](https://lib.rs) and crates.io search (`cargo search`, `cargo
  info`); then the candidate's docs.rs page and source, read for its
  limitations. Use the best maintained, portable option. Write it ourselves
  only when none fits, and say why in the commit message.

Current exceptions to remove: the cache key bytes in `talkbank-cache`, the
grammar bindings' compiler flag, and the tests listed in
`scripts/platform-allowlist.txt` (terminal and closed-stdout helpers, Unix
modes and write limits). File publication has none: every writer goes through
`talkbank_transform::file_replacement`, the same code on every platform.

## Scope and safety

- **Non-goal: identical errors across backends.** It is unimportant for re2c
  and Tree-sitter to report the same error codes, messages, counts, places or
  recovery. Do not spend work on cross-backend diagnostic parity, and do not
  add tests or harness checks that require it. What both backends must do is
  accept every valid CHAT file into an identical data model (critical: the
  shared model from both backends must be equal), and flag every invalid one
  as invalid (some error); see the
  [backend compatibility mandate](book/src/architecture/parser-backends.md#backend-compatibility-mandate).
- Tree-sitter and re2c are peers. Both can drive changes to the shared model,
  including malformed/recovery states; follow
  [shared model ownership](book/src/architecture/parser-backends.md#equal-backends-one-shared-model).
- This is the canonical, self-contained CHAT format implementation. Keep
  grammar, spec, parsing, validation and generic transforms here. Corpus-specific
  workflow belongs downstream; use documented corpus-agnostic input seams.
- Chatter is a standalone project. Its tests and release gates use only
  Chatter-owned inputs committed to this repository. When a production or
  upstream input exposes a rule, author a minimal example with no sensitive
  data in `spec/` or `corpus/reference/`. Keep the original evidence outside
  Chatter and perform production measurements outside the test suite.
- All content is public. Follow `CONTRIBUTING.md`; do not introduce private
  identities, paths, hosts, operational records or data.
- Keep the existing checkout and unrelated changes. Push/release needs explicit
  maintainer authorization, which persists within the stated scope. Squash
  unpublished commits since the last push; preserve published history. Never
  force-push, bypass hooks, push to `archive` or change repository visibility.
- Adjudicate diagnostics before changing data: distinguish tool defects from
  invalid input using the spec and real evidence. Recovery grammar acceptance
  is not validity. Do not change expectations merely to make a test pass;
  ask only when a semantic decision lacks a specification or ruling.
- Generated parser, traversal, registry, fixtures, schema and audit artifacts
  must be regenerated from their sources. Schema doc comments are inputs too.
  `release.yml` comes from cargo-dist; change its source configuration.
- No panics in long-lived code. Preserve the 16 MiB program thread and workspace
  lint inheritance. Use spec examples/reference fixtures, not ad hoc CHAT files.

## Development workflow

Authorized work includes implementation, investigation, review and verification;
no repeated design approval is needed. Use types to express invariants and
transitions. Validating constructors still need tests; keep policy, serialization
and external-boundary tests. Remove only tests whose checks are truly redundant.
Design the whole provenance and dependency graph. Carry completed computations
and admission proofs through consuming transitions. Use phantom state parameters
to share implementations while restricting methods, and state payloads or enums
for phase-specific data. Remove bypass fixture APIs and redundant traversals,
checks and tests. See the [graph and phantom-state examples](book/src/contributing/testing.md#design-the-dependency-graph-before-retaining-a-test).
A test is the last resort. Every test created, changed or deliberately reviewed
receives retrospective review. Retained tests carry the rubric as `///`
lines (Rust) or docstring lines (Python): `Guards:` (the behaviour and the
defect, report or person that made it necessary), `Kind:` (boundary, wire,
policy, measurement, contract, journey or transcript), `Not a type:` (why no
type, typestate or state machine can make the failure unrepresentable),
`State:` and `Concurrency:` (each `none` or what it builds or shares and why).
`just test-rubric`, in `just check` and CI, enforces it; tests from before the
policy await review in `test-rubric-baseline.tsv`. Inspection or reliance during
work triggers migration of retained tests out of that baseline. The list only
shrinks. `scripts/test_rubric.py` is a copy kept identical upstream;
never edit it here.
Documentation/configuration edits receive proportional verification.
Publication metadata is Git-derived, not a claim of content review. Use the
book's page-date placeholder or a source-bound Git-history link; handwritten
dates still require real `date` output on edits. See
[documentation architecture](book/src/contributing/documentation-architecture.md).

`just test` is the inner loop. Changes to grammar, spec, registries or generated
inputs require `just regen`, then tests. Review the final diff for reuse,
simplicity, efficiency, abstraction boundaries and typestate before committing.
Review production-change evidence and breaking-change notes explicitly.
CLI-affecting changes must follow the
[CLIARE compliance review](book/src/contributing/cliare-compliance.md#required-development-review)
and update its evidence ledger at the coherent acceptance boundary. Record
no CLI impact when reusing applicable evidence; do not add a per-edit sweep.
Commit hooks only chain to optional contributor-owned local hooks; do not
reintroduce automatic date, evidence or changelog commit gates.

CI on a `candidate/**` branch is the gate; `main` and tags are only
fast-forwarded to a commit already green there (the workflows in
`scripts/gated-workflows.txt`, CI and Cross-platform) that carries the
`local-only` commit status. The loop: `just check` (seconds-tier checks, then
Clippy and the tests on the workspace or on `just check <crate>...`, then the
cross-build preview when the change touches platform-specific code) while
working, unscoped before a candidate push (it records the `check` receipt);
commit; then, with authorization, `just push-candidate <name>`, which
refuses a dirty tree or one no unscoped `just check` covers, pushes HEAD to `candidate/<name>`, runs `just
check-local-only` (the checks CI cannot run, needing `TSGU_DIR` and
`CHATTER_CLAN_RUN`; it fails, never skips) unless its receipt already covers
that tree, and posts the `local-only` status. Wait for CI and Cross-platform
there; then fast-forward the local `main` to that commit (`git merge
--ff-only` where `main` is checked out) and push it with `git push origin
main`. The pre-push hook allows a push to `main` only of the commit the local
`main` holds, so the local `main` is never behind GitHub, and only for a
commit that passed (`scripts/release/require-green-workflows.sh`). A branch
push needs nothing. `just gate` is an optional full local run, never a
requirement. Every check runs in candidate CI unless it is named in
`LOCAL_ONLY` (or, for a preview of a check CI runs natively, `PREVIEWS`) in
`scripts/check_ci_gate_sync.py`, which `just ci-gate-sync` enforces, along
with every workflow command being a recipe or provisioning. In the other
direction, every check candidate CI runs is reached by `just check` or named
in `CI_ONLY` with the reason it is kept out of the everyday loop, so a check
is never first met on a candidate push. The compiled-test
command and its tier are spelled only in the private `_test` recipe. Never
run concurrent cargo-family commands in the same workspace.
Release: write the CHANGELOG section (and squash unpublished work if wanted),
then, with authorization, `just release X.Y.Z` on the local `main`. It bumps,
commits, checks, pushes `candidate/X.Y.Z`, waits for CI and Cross-platform
itself, pushes `main` and tags; rerun it after any stop and it resumes. The
single steps (`just release-bump`, `just push-candidate`, `just release-tag`)
remain for doing one by hand.

## Task references

| Task | Read |
| --- | --- |
| Build, generated files, commit/release gates and book | [Development](docs/agent-reference/development.md) |
| Typestate, AST ownership, cache keys and coding rules | [Design](docs/agent-reference/design.md) |
| Validity, architecture, cache policy, LSP and nested guidance | [Architecture and validity](docs/agent-reference/architecture-and-validity.md) |

This entry point resolves workflow conflicts in the references. Dated examples
are evidence, not current version or deployment claims. Generic skills do not
create extra approval gates or authorize publishing.

## Nested guidance

Each file below adds the ownership and boundary rules of its tree. None
defines another gate, approval step or release workflow; this file and the
references above own those. Read the one for the tree you are editing.

| Tree | Guidance | What it adds |
| --- | --- | --- |
| `grammar/` | [grammar/AGENTS.md](grammar/AGENTS.md) | Grammar source and generated-output ownership, strict plus catch-all |
| `spec/`, `spec/tools/` | [spec/AGENTS.md](spec/AGENTS.md), [spec/tools/AGENTS.md](spec/tools/AGENTS.md) | Authored inputs, generated artifacts, claims, generator boundaries |
| `crates/talkbank-model/` | [AGENTS.md](crates/talkbank-model/AGENTS.md) | The typed AST, locations, validation context, alignment owners, what cannot be tested here |
| `crates/talkbank-parser/` | [AGENTS.md](crates/talkbank-parser/AGENTS.md) | Typed CST traversal, `span_of`, fragment rebasing, zero unlocated values |
| `crates/talkbank-parser-re2c/` | [AGENTS.md](crates/talkbank-parser-re2c/AGENTS.md) | Second backend, compatibility mandate, located and unlocated items |
| `crates/talkbank-lexer-re2c/` | [AGENTS.md](crates/talkbank-lexer-re2c/AGENTS.md) | The re2c backend's generated lexer as its own crate; sealed token constructors |
| `crates/talkbank-parser-tests/` | [AGENTS.md](crates/talkbank-parser-tests/AGENTS.md) | Where tests live, the gates and ratchets, how a ceiling is lowered |
| `crates/talkbank-transform/` | [AGENTS.md](crates/talkbank-transform/AGENTS.md) | Pipelines, checked rewrites, splice, pseudonymizer, shared rendering |
| `crates/chatter/` | [AGENTS.md](crates/chatter/AGENTS.md) | CLI surface, exit codes, stdout, the program thread, the TUI as reference |
| `crates/talkbank-language-audit/`, `crates/chatter-languages/` | [Language Audit](book/src/architecture/language-audit.md) | The language audit library and its own binary; only these two link the detector's models |
| `crates/talkbank-lsp/` | [AGENTS.md](crates/talkbank-lsp/AGENTS.md) | Protocol adapter over model-owned relationships; index spaces |
| `apps/chatter-desktop/` | [AGENTS.md](apps/chatter-desktop/AGENTS.md) | Desktop app; TUI parity mandate; no desktop-local domain logic |

Two rules cut across every tree and are stated once, in the design reference:
a model value's `Location` is set at construction and never defaulted, and a
validation rule fires on a construct's presence while its location only
decides where the diagnostic points. The ratchet gates in
`crates/talkbank-parser-tests` (fabrications, parser-minted unlocated values,
content catch-alls, undemonstrated codes) may only fall, and a ceiling is
lowered in the commit that earned it.

## Optional: a local trail index

Some maintainers index this repository locally with trail (the npm package
`@trailhq/trail-code`). Its index lives in `.trail/`, which is gitignored, so
a fresh clone has none and nothing in this repository depends on it. When
`trail` is installed and `.trail/cache/` exists, use it before searching
blindly:

- `trail ask "<question>" --source`: ranked code spans that answer a
  question, each with its file and line range.
- `trail grep "<literal>"`: every occurrence, grouped by enclosing symbol.
  Use it whenever completeness matters, since `ask` ranks only the top hits.
- `trail skeleton <file>`: a file's signatures without reading the file.
- `trail callers <symbol>`: exact call edges; `--direction out` for callees
  and `--depth N` for the blast radius of a change.
- `trail build`: refresh the index after large changes.

Without trail, use `rg` and the nested AGENTS.md files above.
