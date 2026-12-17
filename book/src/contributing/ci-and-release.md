# CI and Release

**Status:** Current
**Last updated:** {{git-dates:page}}

## The development loop

**CI on a `candidate/**` branch is the gate.** `main` and release tags are
only ever fast-forwarded to a commit that is already green there and carries
the maintainer's `local-only` commit status. Local checks are the fast signal,
not a second gate: they take minutes, and every check runs in CI unless it
genuinely cannot.

```mermaid
flowchart LR
    edit["Edit"] --> check["just check"]
    check --> commit["Commit"]
    commit --> pushc["just push-candidate NAME"]
    pushc --> ci{"CI and Cross-platform green on this commit?"}
    pushc --> local["check-local-only (unless already passed on this tree), then the local-only status"]
    ci -->|No| edit
    ci -->|Yes| main["Fast-forward main to the same commit"]
    local --> main
```

1. **While working:** `just check`, or `just check <crate> <crate>...` to
   lint and test only some crates. It runs the seconds tier (`just
   fast-checks`: the lockfile and its fetch, formatting, workflow lint, the
   CI sync check, the strict-lint manifests, the platform allowlist, app
   versions, doc dates, the test rubric, shellcheck and the generated node
   types), then Clippy, then the tests at the inner-loop tier `just test`
   uses; both on the whole workspace, or both on the named crates only. Last,
   when the change touches platform-specific code, it previews Linux and
   Windows Clippy (see [The cross-build preview](#the-cross-build-preview)).
   After any change under `grammar/`, `spec/` or a registry, run `just regen`
   first; every derived artifact has a currency test, and they are far cheaper
   to satisfy together than one at a time.
2. **Push a candidate:** commit, then `just push-candidate <name>`. It refuses
   a dirty tree, pushes HEAD to `candidate/<name>` on `origin` (CI and
   Cross-platform start at once), runs `just check-local-only` unless that
   already passed on exactly this tree, and then posts the result as the
   `local-only` commit status (`just local-only-status`). CI on the candidate
   is the gate. A red run is fixed by a new commit on the same candidate
   branch; `main` has not moved, so nothing public is red.
3. **Fast-forward `main`** to the same commit: `git merge --ff-only
   <commit>` in the checkout that has `main`, then `git push origin main`.
   The pre-push hook refuses a push to `main` of any commit other than the
   one the local `main` holds, so the local `main` is never behind GitHub.
   No new commit is made, so the candidate's runs and the status apply to it
   unchanged. A push to `main` starts no CI run: it would only repeat the
   green one.

A contributor without the private inputs pushes any branch with plain `git
push`; nothing checks a branch push, and their pull request runs every hosted
check (see [Pull requests](#pull-requests)).

`just gate` remains as an optional full local run: every recipe CI runs and
the local-only checks at its end, whose receipt `just push-candidate` then
reuses. It runs on one host, so it neither lints nor tests the platforms the
host is not.

### The cross-build preview

`just cross-build` lints the workspace for Linux and Windows (GNU) from any
host, one Clippy pass per target through `cargo-zigbuild` and `zig`. `just
check` runs it through `just cross-build-if-needed` only when the change
touches platform-specific code: some file that differs from the merge base
with `origin/main` (uncommitted and untracked files included) is covered by
`scripts/platform-allowlist.txt`, or is a `Cargo.toml` or `Cargo.lock`.
Otherwise it prints one line saying why it skipped. `scripts/cross_build_needed.py`
decides, reading the allowlist through the platform-allowlist checker's own
parser. It is an early warning, not a gate: candidate CI lints Linux, macOS
and Windows natively, so the preview is named in `PREVIEWS` (not
`LOCAL_ONLY`) in `scripts/check_ci_gate_sync.py` and has no part in the
`local-only` status.

Functional tests use the repository's finite specs and reference corpus;
they do not require private transcript data. Building still requires the
documented tools and dependencies. Publishing additionally needs GitHub access,
the signing credentials below and candidate-bound runtime verification.

### The tests: one recipe owns the tier

`_test tier [packages...]` is the only place the compiled-test command and
`CHATTER_GATE_TIER` are spelled. At `inner-loop` (`just test`, `just check`,
`just test-spec`) it is `cargo test`, and an absent input is a skip. At the
strict tier (`just test-workspace`) an absent input is a failure, and the
run goes through `cargo insta test --check --unreferenced=reject`, so the one
test run also rejects a snapshot no test loaded. CI runs `test-workspace` on
Linux and Cross-platform on macOS and Windows; it needs cargo-insta locally.
`just test-all` is `test-workspace`, `test-doc` and `test-ui`, and `just gate`
runs it.

### The local-only status

The three checks hosted CI cannot run (see [Local-only checks](#local-only-checks))
leave evidence on GitHub, attached to the commit they passed on:

- `just check-local-only` runs them one after another (concurrent CLAN CHECK
  runs race) and, when they pass on an unchanged tree, keeps a receipt of the
  tree's content stamp in the git directory. The stamp hashes content, so a
  run on uncommitted changes stays valid once the same bytes are committed.
- `just local-only-status` posts the `local-only` success status on HEAD
  through the GitHub statuses API. It refuses unless the working tree is
  clean, the receipt names HEAD's tree, and GitHub already has HEAD.
- An unscoped `just check` writes a second receipt, `check`, the same way,
  and `just push-candidate` refuses to push a tree it does not cover: a run
  scoped to the crates edited misses their reverse dependencies, generated
  artifacts and repository-wide checks.
- `scripts/gate-receipt.sh` is the one owner of the receipts' names, paths and
  comparison and of the status context.

### What the pre-push hook checks

`just install-hooks` points git at `.githooks/`. The pre-push hook runs no
checks; it reads evidence that already exists, so it is fast and nothing
tempts anyone to bypass it.

- **A push to any branch other than `main`** needs nothing.
- **A push to `main`** must send exactly the commit the local `main` branch
  holds. Branch refs are shared by every worktree of a clone, so after any
  accepted push the local `main` equals GitHub's, whichever worktree the push
  ran from.
- **A push to `main` or a tag** needs the pushed commit (an annotated tag is
  peeled to its commit) to have passed the gate, which
  `scripts/release/require-green-workflows.sh` decides, the same script
  `just release-tag` and the tag dispatcher run:
  - every workflow listed in `scripts/gated-workflows.txt` (CI and
    Cross-platform) has its newest completed run for the commit green, and a
    successful run on a `candidate/` branch; pull-request runs are ignored,
    because a pull request from a candidate branch skips every job and would
    otherwise count as a green run;
  - the `local-only` commit status is `success`.

  It reads every run for the commit with one paginated query to the Actions
  runs API and the status with one combined-status query, and decides with
  `jq`. It needs `gh` and a login with read access to the repository's
  Actions runs and statuses; without them the push is refused.

An executable `.git/hooks/pre-push.local` runs after these checks, with Git's
original ref stream.

### Pull requests

CI and Cross-platform also run on pull requests to `main`, so a contributor
without the private inputs gets every hosted check. A pull request from a
`candidate/` branch runs no jobs: the push to that branch already runs both
workflows on the same commit. Landing a pull request follows the same route
as any other change: its final commit is pushed to a candidate branch and
`main` is fast-forwarded to it once that is green, so `main` never holds a
commit that candidate CI has not passed.

### Local-only checks

Three checks need an input a hosted runner does not have. They are the only
entries in `LOCAL_ONLY` in `scripts/check_ci_gate_sync.py`, each with its
reason, and `just check-local-only` runs them. (The checker's other tables
are `PREVIEWS`, local previews of what CI checks natively, and `CI_ONLY`,
the checks CI runs that `just check` does not, each with the reason it is
kept out of the everyday loop; a check of a few seconds that needs nothing
CI provisions goes in `fast-checks` instead.)

| Recipe | Needs | Why not in CI |
|--------|-------|---------------|
| `traversal-verify` | `TSGU_DIR`, the TSGU checkout at `tsgu-revision` | The generator checkout is not public |
| `check-grounding` | `CHATTER_CLAN_RUN`, the CLAN CHECK wrapper | Hosted runners have no CLAN |
| `examples-check` | `CHATTER_CLAN_RUN` | Hosted runners have no CLAN |

A missing input fails `check-local-only` before anything runs; it never
prints a skip.

### One list of checks: `just ci-gate-sync`

`scripts/check_ci_gate_sync.py` keeps the local loop and candidate CI from
describing different checks. It reads the justfile through `just --dump
--dump-format json` and the workflows as YAML, and reads the gated workflows
from `scripts/gated-workflows.txt`, the list `require-green-workflows.sh` also
reads. It fails when:

- a recipe that `check`, `check-local-only` or `gate` reaches is run by no
  gated workflow and is not local-only (a recipe that only calls other
  recipes, such as `fast-checks`, is covered by its callees);
- a recipe a gated workflow runs is not reached by `gate` (no exceptions);
- a command line in a gated workflow is neither a `just` call nor
  provisioning (installing a tool): give it a recipe;
- a gated workflow does not run on a push to `candidate/**`, or that trigger
  has a `paths` or `paths-ignore` filter;
- a gated job does not skip a pull request from a `candidate/` branch, or
  runs `just` without setting up through `.github/actions/setup`;
- CI calls a private recipe, or any name the justfile does not define (all
  such names are listed in one finding);
- the Tauri Linux library list is named anywhere but its owner, or the setup
  action stops installing `just`.

## How CI spends its time

`ci.yml` runs on Linux, in parallel jobs, and the run takes as long as its
longest job:

| Job | Runs | Cache key |
|-----|------|-----------|
| Rust tests (strict tier, snapshot hygiene) + doctests | `just gate-receipts-test`, `just fmt-check`, `just test-workspace`, `just test-doc` | `rust-test` |
| Clippy + proc-macro UI suite | `just clippy`, `just test-ui` | `clippy-root` |
| Clippy (talkbank-transform, default features off) | `just check-feature-off` | `feature-off` |
| Static checks | `just actionlint`, `just ci-gate-sync`, `just platform-allowlist`, `just breaking-changelog-test`, `just evidence-gate-test`, `just node-types-check`, `just verify-vendored-lexer` | none (the pinned re2c build is cached per version) |
| Foundation publication readiness | `just crates-io-foundation-check` | none |
| Rust build + test | Passes only when all five jobs above passed | none |
| wasm32 check | `just wasm-check` | `wasm-job` |
| mdBook build | `just book` | `book-job` |
| Rust version pins in sync | `just doc-dates`, `just test-rubric` | none |
| App version in sync | `just app-sync-check` | none |
| Shell scripts | `just shellcheck` | none |
| Grammar | `just release-verifier-test`, `just grammar-generate-check`, `just grammar-test` | none |
| Dependency policy | `just deps-check` | none |
| Python development tools | `just python-tools-check` (after `just lockfile-check`, its dependency), `just strict-lints-check` | none |

Three of those names are required by branch protection ("Rust build + test",
"mdBook build", "Rust version pins in sync"), so they keep their names even
where, as with the last, the name no longer describes the job; the jobs that
compile nothing stay separate for the same reason.

`cross-platform.yml` is a matrix of OS (macOS, Windows) by task: `clippy`
runs `just clippy`, and `test` runs `just test-workspace` and `just
test-doc`. The four jobs run in parallel, each with its own cache key. It has
no Linux leg: CI's `rust-test` and `rust-clippy` jobs run the same recipes on
Linux at the same tier.

Branch protection requires a check named "Rust build + test", so the
aggregate job keeps that name and reports the result of the five jobs it
needs. `test-workspace` is the workspace test run itself: `cargo insta test
--check --unreferenced=reject` over the compiled test targets at the strict
tier, so rejecting unreferenced snapshots costs no second test run.

```mermaid
flowchart LR
    push["Push to candidate/NAME"] --> test["Tests at the strict tier, snapshot hygiene"]
    push --> clippy["Clippy + UI suite"]
    push --> off["Feature-off Clippy"]
    push --> static["Static checks"]
    push --> crates["crates.io readiness"]
    push --> other["wasm32, book, grammar, policy jobs"]
    push --> cross["Cross-platform: Clippy and tests, macOS and Windows, four parallel jobs"]
    test --> required["Rust build + test (required check)"]
    clippy --> required
    off --> required
    static --> required
    crates --> required
```

What decides the time:

- **One crate is the floor.** `talkbank-parser-re2c` contains a generated
  lexer of about 59,000 lines. On a hosted runner it takes over four minutes
  to compile, or even to check, and nothing else can start until it is done.
  So every job that compiles it takes at least that long, whatever the job
  layout. The macOS runner is the slowest (about five minutes for that crate),
  so the macOS leg sets the time for Cross-platform.
- **Dependencies are cached, workspace crates are not.** rust-cache restores
  each job's compiled dependencies. It does not keep the workspace's own
  crates, because Cargo decides freshness by file modification time and a
  checkout gives every file the time of the checkout. Setting files back to
  their commit times would not help: a commit made before the cache was saved
  would look up to date, and its tests would run against artifacts built from
  other source.
- **Only `main` saves caches, through the scheduled runs.** Pull requests,
  tags and `candidate/**` branches restore `main`'s caches and save nothing.
  GitHub lets a ref read its own caches and the default branch's, so a cache
  saved anywhere else can be read only by that same ref, and it takes space in
  the repository's cache allowance, pushing out the caches every run needs.
  Pushes to `main` run no CI, so CI runs nightly on `main` at 10:00 UTC and
  Cross-platform at 11:00 UTC; those runs save every cache key, and catch
  dependency and toolchain drift. The rule lives in `.github/actions/setup`,
  the composite action every job sets up through (uv, `just`, the stable
  toolchain and rust-cache), decided once and published as its `save-caches`
  output, which the re2c action takes as an input rather than spelling the
  rule again. It is not an environment variable: rust-cache adds every
  variable whose name starts with `CARGO` or `RUST` to the cache key, so a
  per-branch value there would stop other refs from finding `main`'s cache.
- **A dependency change starts cold.** The cache key includes every
  `Cargo.toml` and the lockfile, so a release bump or a dependency update
  rebuilds the dependencies that changed. Expect that first run to take two to
  three times as long.
- **A newer push cancels the run it supersedes.** Pushes and pull requests
  are grouped per ref with `cancel-in-progress`: only the newest commit on a
  candidate can move `main`, so finishing an older run spends minutes on a
  verdict nobody uses. Scheduled and dispatched runs are grouped by commit and
  never cancelled, so the nightly runs that save the caches always finish.

To get per-step times for a run, use
`gh run view <run-id> --json jobs` and compare each step's `startedAt` with
its `completedAt`.

## Generated artifact drift

After changing grammar, spec, or a registry, run `just regen`, then `just test`.
The regeneration recipe builds derived artifacts in dependency order; currency
tests detect stale output. It needs `TREE_SITTER_STOCK_CLI`, naming the pinned
upstream Tree-sitter executable, and `TSGU_DIR`, naming the pinned traversal
generator checkout (see [Setup](setup.md)). Never hand-edit generated artifacts.

See [Spec Workflow](spec-workflow.md) and `spec/AGENTS.md` for the current
source-of-truth guidance.

## Release Process

`TalkBank/chatter` is the public release source of truth. `release.yml`
(cargo-dist) builds the CLI artifacts and publishes the GitHub Release;
`release-desktop.yml` creates the unpublished draft and builds its installers
while the CLI targets build. `release-candidate.yml` verifies the combined
inputs before announcement. Signing differs by platform as described below.
The full publication order is in `docs/strategy/coordinated-release.md`.

### Cutting a release: one command

With release authorization, on the local `main`:

1. Write the `## [X.Y.Z]` CHANGELOG section and its comparison link, and
   squash unpublished work if you want it as one commit (the command never
   rewrites history).
2. Run `just release X.Y.Z`.

It runs steps 1 and 3 to 6 below in order and does the waiting itself:
it bumps every version copy and commits `Release X.Y.Z`; runs the
app-version check and `dist plan` (the Release workflow's first step,
about a second here, so a plan error cannot strand a tag); runs `just
check` unless its receipt already covers the tree; pushes the candidate;
polls GitHub until the gated workflows finish, stopping at the first red
one rather than waiting for the slowest; requires them green with
`require-green-workflows.sh`; pushes `main`; and tags. If it stops (a red
run, a closed terminal), fix what it names and run it again: it reads back
from git and GitHub which phase the release is in (not bumped, committed,
on `main`, tagged) and continues from there. It refuses rather than guesses
when the repository fits no phase, for instance an edit other than the
CHANGELOG before the bump, or a tag already on another commit.
`scripts/release.py` holds the phases as types, one transition per step;
every rule stays with the check that owns it.

Before 2026-12-04 the steps were run by hand, and each gap between a step
finishing and someone noticing went onto the wall clock: 0.37.0 took about
50 minutes from authorization to tag, much of it waiting to be looked at.

### The steps, one at a time

The version literal lives in many places (the workspace version, every
internal path-dep pin, the desktop `package.json`, the CHANGELOG section),
and the tag is the release trigger, so both steps are mechanized and
fail-closed. Hand-editing version fields or tagging with raw `git tag` is
how releases break (v0.1.1 shipped a desktop version mismatch; v0.5.0
tagged a bump commit before its CI reported and the desktop build died on
drift CI would have caught). `just release` runs these; run them yourself
only to do one step by hand:

1. `just release-bump X.Y.Z` rewrites the canonical
   `[workspace.package] version`, every `path = "crates/…"` pin, and
   `package.json` and both root-version fields in `package-lock.json`, then
   refreshes `Cargo.lock`.
   The app-version check exercises this command against temporary manifests
   and lockfiles before checking the checkout, including independent drift in
   each lockfile version and preservation of dependency versions. The command
   accepts normal `X.Y.Z` versions: ASCII numeric components without leading
   zeros, as defined by [SemVer](https://semver.org/#spec-item-2). It does not
   trim input or treat an empty bump argument as a check. Stored canonical
   versions use the same admission. An optional `--release-tag` must agree
   before any version file is written; identity rejection preserves all files.
   The Python 3.11+ command parses the Cargo manifest before preparing an edit.
   It updates the explicit workspace-package version and inline internal
   dependency version fields, retaining quotes, comments and line endings.
   Missing, malformed or ambiguous fields refuse before writing; unsupported
   field layouts are reported rather than guessed. The prepared TOML is checked
   against exactly the owned version-key changes before it can be written.
   Check mode detects internal dependency-pin drift, and fix mode repairs it.
   Cargo, both npm documents and changelog input are prepared before any file
   changes. Missing fields, non-string or invalid version values, malformed
   JSON and duplicate keys refuse the whole preparation without writes.
   Every replacement is then written and closed in a private temporary directory
   beside its destination before publication starts. Staging failures leave all
   originals unchanged. Destinations must be regular files, not symlinks;
   replacement preserves permission bits, but not inode identity or other
   metadata. Other hardlinks keep their original content. Publication replaces
   files sequentially: a later rename failure can leave earlier replacements
   applied. Inspect the version files before retrying such a failure. This is
   not a multi-file transaction or a crash-durability guarantee.
2. Write the `## [X.Y.Z]` CHANGELOG section and its comparison link. The
   app-version check requires them; it does not write release notes for you.
3. Format, run `just check`, then squash the commits since the last push
   onto `origin/main` into one release commit whose message is the CHANGELOG
   section. The full local run (`just gate`) is optional here.
4. With maintainer authorization for that candidate, push it to a candidate
   branch, not to `main`: `just push-candidate X.Y.Z`. CI and Cross-platform
   run on that push, and the local-only checks run beside them unless their
   receipt already covers this tree (the stamp hashes content, so a squash
   that preserves the bytes keeps it); the `local-only` status is then posted.
   Wait until both workflows are green on that commit. A red run is fixed by a
   new squash pushed to the same candidate branch; `main` has not moved, so
   nothing public is red.
5. Fast-forward the local `main` to the same commit (`git merge --ff-only
   <commit>`) and push it: `git push origin main`. No new
   commit is made, so the candidate's runs and status apply to it unchanged;
   the pre-push hook refuses the push unless they passed.
6. With release authorization, `just release-tag X.Y.Z` tags and pushes
   `vX.Y.Z`, refusing on a dirty tree, HEAD not equal to `origin/main`, any
   version-copy drift, a missing CHANGELOG section, or a commit that has not
   passed the gate: a gated workflow whose newest completed run for the exact
   tagged commit is not green or has no successful run on a `candidate/`
   branch, or a `local-only` status that is not `success`. Runs are matched by
   commit, not branch, so the candidate branch's runs count; the newest
   completed run of each workflow decides, so a later run on the same commit
   (the nightly run of `main`, say) that has finished red refuses the tag.
   `scripts/release/require-green-workflows.sh` owns these rules.

```mermaid
flowchart LR
    squash["Squash onto origin/main"] --> candidate["just push-candidate X.Y.Z"]
    candidate --> checks{"CI and Cross-platform green, local-only status posted?"}
    checks -->|No| fix["Fix, squash again"] --> candidate
    checks -->|Yes| main["Fast-forward main to the same commit (hook checks the runs)"]
    main --> tag["just release-tag X.Y.Z"]
    tag --> verify["release-tag-dispatch: same check on the tagged commit"]
    verify -->|Passed| release["release.yml builds and publishes"]
```

Why a candidate branch: `main` used to be the first place a release commit
was built for Linux and Windows, so a release commit that failed there was
already public, and the fixes followed it onto `main` one push at a time.

After the tag: `release-tag-dispatch.yml` runs
`scripts/release/require-green-workflows.sh` on the tagged commit, the same
check `just release-tag` ran, and only if it passes dispatches `release.yml`
for that tag. It re-checks recorded runs rather than running the checks again:
the commit is the one CI already passed, so a second lint run could only
repeat that result. The dependency lives in the dispatcher because
`release.yml` is generated by cargo-dist and never edited by hand.
`release.yml` itself can still be dispatched by hand (`workflow_dispatch`),
which bypasses that check; do so only to re-run a release whose tag has
already passed it. The release workflow builds CLI and desktop artifacts in
parallel, verifies the draft, publishes and then adds the app banner; verify the release page carries the CLI archives, the LSP standalone
artifacts, the desktop installers and the CHANGELOG notes before announcing.

### Workflows that actually exist in this repo

| Workflow | Purpose | Notes |
|----------|---------|-------|
| `.github/workflows/ci.yml` | The Linux half of the gate: build, test, Clippy, book, static checks, crates.io readiness | Runs on pushes to `candidate/**`, on PRs, nightly on `main` and on demand, with the work split into parallel jobs (see [How CI spends its time](#how-ci-spends-its-time)); required green before `main` or a tag moves |
| `.github/workflows/cross-platform.yml` | The macOS and Windows half of the gate: Clippy and tests, as four parallel jobs | Runs on pushes to `candidate/**`, on PRs, nightly on `main` and on demand; required green before `main` or a tag moves |
| `.github/workflows/book.yml` | GitHub Pages | Builds the book on pushes to `main` that touch it, and publishes it once Pages is enabled; the book check itself is CI's |
| `.github/workflows/release-tag-dispatch.yml` | Tag trigger | On a version tag push, checks that the tagged commit passed the gate (`require-green-workflows.sh`: the gated workflows green on a candidate branch and the `local-only` status), and only then dispatches `release.yml` for that tag |
| `.github/workflows/release.yml` | cargo-dist release automation | Generated by dist (`dist generate`; never hand-edit). Builds CLI and desktop artifacts concurrently, calls the candidate verifier, then publishes the draft in its announce step |
| `.github/workflows/release-desktop.yml` | Desktop installer release automation | dist local-artifacts job: creates the draft with dist's announcement title and CHANGELOG body, then builds and uploads desktop installers and updater bundles. Manual and dry runs stay build-only |
| `.github/workflows/release-candidate.yml` | Pre-announcement verification | dist publish job: assembles the updater manifest and verifies it and the desktop assets against the same-run CLI installer inputs |
| `.github/workflows/release-app-banner.yml` | Release page banner | dist post-announce job: prepends the desktop app banner to the published release notes |
| `.github/workflows/clippy-rolling.yml` | New-stable clippy lints | Weekly scheduled clippy, so a new stable's lints surface within days |

### Current release stance

Cross-platform workspace verification uses Cargo's normal Windows dynamic C
runtime through a job-local `TAURI_CONFIG` override. Tauri 2.7's static-runtime
build shim otherwise shadows `msvcrt.lib` for unrelated workspace doctests.
Doctests remain enabled. This override does not apply to desktop release
packaging, which retains Tauri's static-runtime default; passing workspace tests
does not replace verifying the packaged Windows artifact.

- `release.yml` is about workspace artifact packaging via cargo-dist, not about
  crates.io publication.
- The first-wave crates.io path is documented separately in
  [Crates.io Publication](crates-io-publication.md) and is checked by
  `just crates-io-foundation-check`, which CI's "Foundation publication
  readiness" job runs on every candidate.

### Qualifying packaged targets

Freeze the candidate source before the build. Record its tree identity, the
toolchain and packaging versions, and the intended target. If the candidate
includes pending edits, build from an isolated, clean source snapshot that
contains those edits and record how it was made. Build CLI and LSP archives with
the pinned cargo-dist version and explicit `--artifacts=local --target <triple>`.
For an LSP-only refresh, add `--tag talkbank-lsp-v<VERSION>` to select the
standalone server. Record the package source tree and the harness revision
independently when the test harness changes after the package build.
Build desktop installers through Tauri; [desktop testing](desktop-testing.md)
describes the separate runtime checks.

```mermaid
flowchart TD
    source["Frozen source and toolchain"] --> archive["Build product archives and installers"]
    archive --> verify["Check archive digest, contents and executable architecture"]
    verify --> runtime{"Where did the extracted program run?"}
    runtime -->|Native target OS and CPU| native["Record native runtime result"]
    runtime -->|Translation or compatibility layer| translated["Record result for that layer"]
    runtime -->|No suitable runtime| inspected["Record archive inspection"]
    native --> receipt["Bind result to archive and program digests"]
    translated --> receipt
    inspected --> receipt
    archive --> signed["Verify release signing and updater artifacts"]
    receipt --> qualify{"Required package checks complete?"}
    signed --> qualify
    qualify -->|Passed| publish["Authorized release publication"]
    qualify -->|Missing or failed| pending["Keep qualification open"]
```

1. Check the archive digest against the producer manifest and checksum file.
   Check member paths and the expected product executable before extracting
   into an empty directory. Record the executable's digest and binary format.
   For Windows MSVC, verify that each ZIP contains its expected `.exe` with
   a PE32+ AMD64 header. Retain the runner's observations of DLL loading
   separately from the list of DLL imports in the file.
2. Run the extracted `chatter` against Chatter's authored Phon spec and
   reference examples with both parsers. Check each parser's verdict against
   the fixture claim, compare the models for accepted input, and exercise
   the current JSON conversion format.
   Include [CLIARE](cliare-compliance.md) for CLI discovery, outcome and effect
   evidence. Keep the executable's archive basename in its target directory.
   CLIARE uses that basename to interpret help and plan follow-up probes.
3. Run the real stdio harness with `TALKBANK_LSP_TEST_BINARY` set to the
   extracted server's absolute path. Keep the runtime and inputs isolated.
   The harness can be built on one machine and copied to the target runner.
   Run the unpacked programs with a standard user account. Record the OS,
   CPU and any translation or compatibility layer for every result. A macOS
   Intel run under Rosetta, Linux x86-64 under emulation, or Windows PE under
   Wine qualifies that runtime only.
4. For desktop, record the installed application identity and exercise its
   launch, validation and updater boundaries. Record each omitted step. A local
   unsigned bundle build can establish contents and assembly. Release
   qualification also needs the prescribed signatures, notarization and
   installation evidence for the shipping bytes.

Reuse a result only for the artifact and scope named by its receipt. Source
tests, simulated release-tool tests, archive inspection, target execution and
installation each establish different facts. Retained tests document the
external bytes or effects they still need to exercise, along with their
isolation and concurrency assumptions.

### Desktop release workflow: how the release jobs compose

`dist-workspace.toml` schedules `release-desktop.yml` through
`local-artifacts-jobs` and `release-candidate.yml` through `publish-jobs`.
Once planning finishes, the CLI target matrix and desktop builders run
concurrently. An explicit tag must match the checkout before the desktop
workflow creates or opens an unpublished draft. Each desktop upload consumes
the tag from that step. The candidate job waits for the CLI and desktop
outputs, assembles `latest.json`, and verifies the draft. Announcement then
uploads the CLI archives, checksums and installer scripts and publishes the
draft. A failed build or verification leaves any draft unpublished.
The Intel macOS CLI archive still contains an `x86_64` executable. Its
builder runs on `macos-15` with an Apple Silicon host and passes the Intel
triple to Rust. Review actual hosted build intervals with `scripts/ci_timings.py`
and verify the resulting package architecture and executable behavior.
Canonical installer staging consumes
the completed global Actions artifact. Installers are uploaded only once during
announcement; no legacy filenames or environment-variable bridges are produced.
Release-bound admission distinguishes pending inputs from uploaded assets.
Candidate CI (`just release-verifier-test`) executes the actual preparation,
verification and announcement commands with a stateful transport regression.
See [Coordinated release publication](https://github.com/TalkBank/chatter/blob/main/docs/strategy/coordinated-release.md)
for the full phase and partial-draft recovery contract. Complete recovery requires
both CLI and LSP product inventories; a plan omitting either product cannot
certify the draft as complete. Each product must reference executable archives
covering all five CLI/LSP targets:
macOS Apple Silicon and Intel, Linux ARM64 and x86-64 musl, and Windows x86-64.
Each product's archive claims consume its required targets exactly once. Each
archive declares one executable with the expected product name and target
path, including the Windows `.exe` suffix. A duplicated target, a product
claiming another program's path, or an omitted target cannot establish
completeness. The resulting inventory admits declared metadata. The package
receipt above binds actual executable bytes to runtime evidence.

The updater producer and candidate verifier share one complete platform inventory:
macOS Apple Silicon and Intel, Windows x86-64 and Linux x86-64. Missing, duplicate
or unknown platforms, shared bundle filenames across platforms, blank signatures
and unsafe asset basenames reject before a manifest can be emitted. Target
triples must match the supported inventory exactly. This checks metadata
consistency; it does not inspect executable architecture or verify signatures.
Producer and verifier also share release-tag admission: a literal `v` followed
by a SemVer core and optional prerelease, with no build metadata. Leading zeros
in numeric identifiers, empty prerelease identifiers and trailing whitespace
reject. The updater version must equal the admitted tag without `v`; conflicting
metadata is refused before the generator opens its output file.

Two platform notes baked into the workflow:

- **macOS**: Tauri signs, notarizes, and staples the `.app`, but NOT the
  `.dmg` it wraps around it. The workflow therefore submits the `.dmg`
  itself to the notary service and staples it, then verifies `codesign`,
  `spctl`, and `stapler validate` on both artifacts. The signing identity is
  supplied via environment, never hardcoded in `tauri.conf.json`.
- **Windows / Linux**: artifacts are currently unsigned by decision; see
  `docs/strategy/distribution-and-signing.md` ("Decisions, 2026-06-12") and
  the SmartScreen guidance in the install docs.

### Release secrets (Actions secrets on this repository)

The macOS jobs of `release-desktop.yml` use:

| Secret | Content |
|--------|---------|
| `APPLE_CERTIFICATE` | base64-encoded Developer ID Application `.p12` |
| `APPLE_CERTIFICATE_PASSWORD` | password for the `.p12` |
| `APPLE_SIGNING_IDENTITY` | full identity string, `Developer ID Application: <Name> (<TEAMID>)` |
| `APPLE_API_KEY` | App Store Connect API key ID (notarization) |
| `APPLE_API_ISSUER` | App Store Connect issuer ID |
| `APPLE_API_KEY_CONTENT` | contents of the `AuthKey_*.p8` file |

Every desktop platform also uses `TAURI_SIGNING_PRIVATE_KEY` and
`TAURI_SIGNING_PRIVATE_KEY_PASSWORD` to sign updater bundles. These are
separate from Apple code signing and notarization. Their matching public key
is committed in `apps/chatter-desktop/src-tauri/tauri.conf.json` under
`plugins.updater.pubkey`; the private key must never enter the repository.
An unsigned Windows or Linux installer does not mean its updater bundle can
omit this signature.

The cargo-dist CLI signing path uses the separate `CODESIGN_CERTIFICATE`,
`CODESIGN_CERTIFICATE_PASSWORD` and `CODESIGN_IDENTITY` secrets. Maintainers
must verify access to each required credential before an authorized release;
the presence of a secret name does not prove its value is usable. Do not print
secret values in logs or paste them into issues.

Replacing an Apple certificate or notary key updates the corresponding
secrets. Do not treat replacing the updater key as the same operation: existing
installations trust their embedded public key, so a key change needs a reviewed
update/reinstallation migration. Handover must preserve the updater key and
verify the successor's access without publishing it. Repository secrets do not
automatically transfer to a new repository.
