#!/usr/bin/env bash
# Refuse unless every workflow a release requires passed on one exact commit.
#
# The one owner of that list and of the rule that decides it. Two callers:
# `scripts/release-tag.sh`, before it creates the tag, and
# `.github/workflows/release-tag-dispatch.yml`, after the tag is pushed and
# before it dispatches the release build, so a tag pushed by any other route
# still builds nothing until its commit has passed.
#
# REQUIRED: CI (both workspaces' Clippy, formatting, app versions, the
# feature-off Clippy, the tests, the book and the static checks) and
# Cross-platform (build and test on Linux, macOS and Windows). Until
# 2026-12-01 a third workflow, release-lint, ran the CI lint jobs a second
# time on the same candidate commit and again on the tag; its only check CI
# lacked, the feature-off build, is now a CI job.
#
# THE RULE: for each workflow, the newest COMPLETED run for this commit must
# have succeeded. Runs are matched by commit, never by branch, so the runs on
# the `candidate/X.Y.Z` branch count for the same commit on `main` and on the
# tag. A run still in progress does not count either way; a completed red run
# that is newer than a green one refuses.
#
# THE CANDIDATE STEP: a successful CI run for this commit must also exist on a
# `candidate/` branch, so a release commit pushed straight to `main` (where a
# red run is already public) is refused even once `main` turns green. The
# release-lint workflow enforced this incidentally, by running on candidate
# branches only; it is explicit here.
#
# Needs `gh` with read access to the repository's Actions runs (GH_TOKEN in a
# workflow; the maintainer's login locally).
#
# Usage: scripts/release/require-green-workflows.sh COMMIT
set -euo pipefail

commit=${1:?usage: require-green-workflows.sh COMMIT}

for workflow in "CI" "Cross-platform"; do
    conclusion=$(gh run list --commit "$commit" --workflow "$workflow" \
        --status completed --limit 1 --json conclusion \
        --jq 'if length == 0 then "absent (none completed)" else .[0].conclusion end')
    if [ "$conclusion" != "success" ]; then
        echo "error: workflow '$workflow' for $commit is '$conclusion', not success;" >&2
        echo "       push the release squash to a candidate/X.Y.Z branch and wait" >&2
        echo "       for CI and Cross-platform there before tagging" >&2
        exit 1
    fi
    echo "workflow '$workflow': success"
done

candidate_runs=$(gh run list --commit "$commit" --workflow "CI" --status success \
    --json headBranch --jq '[.[] | select(.headBranch | startswith("candidate/"))] | length')
if [ "$candidate_runs" -eq 0 ]; then
    echo "error: no successful CI run for $commit on a candidate/ branch; push the" >&2
    echo "       release squash to candidate/X.Y.Z before main (book: CI and release)" >&2
    exit 1
fi
echo "CI passed on a candidate branch for $commit"
