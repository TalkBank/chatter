# Contributing to chatter

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/CONTRIBUTING.md)

## Development setup

Start with [Contributor Setup](book/src/contributing/setup.md), which owns the
toolchain, native dependencies and package-specific first checks. A full
workspace build includes the desktop app and its platform prerequisites;
it is not the minimum setup for every parser or documentation change.
Regenerating derived artifacts with `just regen`, which a grammar, spec or
registry change requires, needs two pinned producers: the upstream
Tree-sitter executable named by `TREE_SITTER_STOCK_CLI` (at the release in
`tree-sitter-version`) and the traversal generator checkout named by
`TSGU_DIR` (at `tsgu-revision`). Neither variable has a default.
`just check-local-only`, which a maintainer runs before `main` moves (a
contributor's branch push needs nothing), needs `TSGU_DIR` and the CLAN CHECK
wrapper named by `CHATTER_CLAN_RUN`. Setup
and the [Grammar Workflow](book/src/contributing/grammar-workflow.md) describe
both.

[Developer Verification Checks](book/src/contributing/dev-checks.md) explains
the focused development loop, generation, documentation checks and what to
run before pushing. Use those maintained recipes rather than a second checklist
here. For a first library change, the
[tested library examples](book/src/chatter/integrating/library-usage.md) show
parsing, validation, model access and serialization separately.

## Avoid committing private or internal content (mandatory)

Do not commit secrets, credentials, personally-identifying
information, or details of any private infrastructure. Before every
commit, review your diff for:

- Real first names in non-citation contexts
- Internal or personal email addresses
- Machine/host names used in private infrastructure
- Internal absolute paths (`/Volumes/...`, machine-specific `~` paths)
- Operational detail tied to private infrastructure (deploy logs,
  scratch directories, run state)

The manual review above is the commit contract for all contributors.
Maintainers also perform an explicit publication review. Commit hooks do not
automatically run privacy, publication-date, evidence or changelog checks;
optional contributor-owned local hooks are preserved.

## Coding conventions

The repo's conventions are codified in each crate's AGENTS.md and the
workspace-level `[workspace.lints.clippy]` table in `Cargo.toml`.
High-friction rules to know up front:

- **No panics in long-lived logic.** `unwrap_used`, `expect_used`,
  `panic`, `todo` and `unimplemented` are denied by the workspace Clippy
  policy. Crates inherit that policy; test code may explicitly relax it for
  assertions. Use typed, `thiserror`-based domain errors instead.
- **Types are the primary documentation.** Newtype every stable
  domain boundary; never raw `String`/`&str`/`bool` at a seam.
- **Specs are the source of truth for CHAT format behavior.** Edit
  a notation's or a rule's example files and claim table under
  `spec/notation/<name>/` or `spec/rules/<CODE>/` (checked as they are by
  `just examples`).

## CI

The [CI and Release guide](book/src/contributing/ci-and-release.md) describes
the development loop and the workflow roles. **CI on a `candidate/**` branch
is the gate.** It runs doctests, the whole Rust workspace with its spec crates,
generated-artifact checks and the book, Clippy over the workspace with
`-D warnings` on Linux, macOS and Windows, the feature-off build and the
platform allowlist. `main` and tags are only fast-forwarded to a commit whose
CI and Cross-platform runs are green. The workflow files and `justfile` own the
exact command set.

Locally, `just check` (or `just check <crate>...`) is the everyday loop: the
seconds-tier checks, then Clippy and the tests (on the whole workspace, or on
the named crates), then a Linux and Windows Clippy preview when the change
touches platform-specific code or a Cargo manifest. None of these is a
per-edit check. Push your branch with plain `git push` and open a pull
request: nothing checks a branch push, and the pull request runs every hosted
check. `just gate` is an optional full local run of every check on this host,
not a requirement.

A maintainer lands a change with `just push-candidate <name>`: it refuses
unless an unscoped `just check` has passed on HEAD's tree, then pushes the
committed HEAD to `candidate/<name>`, runs `just check-local-only` (the three
checks hosted CI cannot run; they need the pinned TSGU checkout and the CLAN
CHECK wrapper) unless they already passed on exactly that tree, and posts the
result as the `local-only` commit status. The pre-push hook refuses a push to
`main` or a tag unless the pushed commit (an annotated tag peeled to its
commit) is green in CI and Cross-platform on a candidate branch and carries
that status. The hook does not launch tests while Git holds an open network
connection. Install it with `just install-hooks`; the isolated protocol
regression is `just gate-receipts-test` and also runs in CI.

## Reporting issues

GitHub Issues: <https://github.com/TalkBank/chatter/issues>

Use a minimal synthetic example and include the affected version, command and
expected versus actual result. Do not attach private transcripts or credentials.
For security problems, follow [the private reporting policy](SECURITY.md)
instead of opening a public issue.
