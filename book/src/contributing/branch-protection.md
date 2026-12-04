# Branch Protection and Required CI Checks

**Status:** Current
**Last updated:** {{git-dates:page}}

This page describes the branch-protection settings configured for `main` and
the CI checks that pull requests must pass. The live settings live in the
repository's GitHub configuration and are changed there by a maintainer;
editing this page changes nothing on GitHub.

## How `main` moves

CI on a `candidate/**` branch is the gate ([CI and Release](ci-and-release.md#the-development-loop)).
`main` is only ever fast-forwarded to a commit already green there, in both
CI and Cross-platform. A push to `main` starts no CI run, because it would only
repeat the green one; CI and Cross-platform run nightly on `main` instead.

Today this is enforced on the pushing side: the tracked pre-push hook refuses
a push to `main` or a tag unless `scripts/release/require-green-workflows.sh`
finds every workflow in `scripts/gated-workflows.txt` green on the commit, with
a successful run on a `candidate/` branch, and the `local-only` commit status
`success`; the tag dispatcher applies the same script before any release
build. GitHub's own settings below do not yet express it. The same hook
refuses a push to `main` of any commit other than the one the local `main`
branch holds, so after every push the local `main` equals GitHub's.

A pull request from a `candidate/` branch runs no jobs: the push to that branch
already ran both workflows on the same commit. Its jobs report as skipped.

## Branch Protection Settings
`main` is configured with:
- A pull request before merge, with at least one approving review; stale
  approvals are dismissed when new commits are pushed.
- Conversation resolution before merge.
- The required status checks below. Branches need not be up to date with
  `main` before merging.
- No force pushes and no branch deletion.

Administrators are not subject to these rules, so maintainers can push
directly to `main`; the pre-push hook is what holds that push to a commit
green on a candidate branch.

## Required Status Checks
Three checks are required. The names are GitHub check names, taken from each
job's `name:` in `.github/workflows/ci.yml`:

- `Rust build + test` (the aggregate job: it is green only when the root
  workspace tests, both Clippy jobs, the static checks and the crates.io
  readiness check all are)
- `mdBook build`
- `Rust version pins in sync`

Every other job in `ci.yml` also runs on every pull request to `main`; a red
result is a defect to fix before merging, but GitHub does not block the merge
on it:

- `wasm32 check (model + re2c parser)`
- `App version in sync`
- `Shell scripts (shellcheck, strictest)`
- `Grammar (generate staleness, tree-sitter test, queries)`
- `Dependency policy (cargo-deny)`
- `Python development tools`

When you add a job to `ci.yml`, either add it to the `needs` of the
`Rust build + test` aggregate or list it in the second group above, in the
same commit. Making a job required is a settings change by a maintainer;
update the lists here when that setting changes.

`cross-platform.yml` (macOS and Windows Clippy and tests) also runs on every
pull request to `main` and on every candidate branch, so it reports a status
on a pull request and could be made required (its check names are
`macos-latest` and `windows-latest`). It is not required today.

## Optional Hardening
Not configured today; possible later:
- A ruleset that lets `main` move only by fast-forward to a commit whose CI
  and Cross-platform checks passed, so the candidate rule holds on GitHub
  rather than only in the pushing clone's hook.
- Require the Cross-platform checks on pull requests.
- Enable merge queue if PR volume increases.
- Restrict who can dismiss stale reviews.

## Operational Rule
If required checks fail:
- Do not bypass protection or the pre-push hook.
- Fix the issue or revert the breaking change.
- Re-run checks until green.
