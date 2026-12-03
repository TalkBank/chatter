#!/usr/bin/env bash
# Refuse unless one exact commit has passed the gate: every gated workflow
# green on it, and the maintainer's `local-only` status.
#
# The one owner of that rule. Three callers: `.githooks/pre-push`, before a
# push moves `main` or a tag (main is only ever fast-forwarded to a commit
# already green on a candidate branch); `scripts/release-tag.sh`, before it
# creates the tag; and `.github/workflows/release-tag-dispatch.yml`, after the
# tag is pushed and before it dispatches the release build, so a tag pushed by
# any other route still builds nothing until its commit has passed.
#
# THE WORKFLOWS are listed in scripts/gated-workflows.txt, by file name, the
# list scripts/check_ci_gate_sync.py also reads. Today: CI (Clippy over the
# whole workspace, formatting, app versions, the feature-off Clippy, the tests
# with snapshot hygiene, the book and the static checks) and Cross-platform
# (Clippy and the tests on macOS and Windows).
#
# THE RULE, per workflow: the newest COMPLETED run for this commit must have
# succeeded, and some successful run for it must have been on a `candidate/`
# branch. Runs are matched by commit, never by branch, so the runs on the
# `candidate/X.Y.Z` branch count for the same commit on `main` and on the tag.
# A run still in progress does not count either way; a completed red run that
# is newer than a green one refuses. The candidate requirement refuses a commit
# that reached `main` by some other route even if a later run turns green.
#
# PULL-REQUEST RUNS ARE IGNORED. A pull request from a `candidate/` branch
# skips every job (the push run on the branch already checks that commit), and
# a workflow whose jobs were all skipped concludes `success` while checking
# nothing. Counted, it would be the newest "green" run and would hide a red
# push run.
#
# THE STATUS: the `local-only` commit status (scripts/gate-receipt.sh owns the
# name) must be `success`. `just local-only-status` posts it after the checks
# hosted CI cannot run (TSGU, CLAN CHECK) passed on exactly this commit's tree.
#
# ONE QUESTION EACH: every run for the commit comes from one paginated runs
# query and the status from one combined-status query; jq decides from those.
#
# Needs `gh` with read access to the repository's Actions runs and statuses
# (GH_TOKEN and GH_REPO in a workflow; the maintainer's login locally), and jq.
#
# Usage: scripts/release/require-green-workflows.sh COMMIT
set -euo pipefail

commit=${1:?usage: require-green-workflows.sh COMMIT}
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=scripts/gate-receipt.sh
source "$here/../gate-receipt.sh"

runs="$(gh api --paginate --slurp "repos/{owner}/{repo}/actions/runs?head_sha=$commit&per_page=100")"
local_only="$(gh api "repos/{owner}/{repo}/commits/$commit/status" \
    --jq "[.statuses[] | select(.context == \"$GATE_STATUS_CONTEXT\") | .state] | first // \"absent\"")"

# One line per gated workflow: file, newest completed conclusion, and whether
# a successful run exists on a candidate branch.
verdicts="$(jq -r --rawfile listed "$here/../gated-workflows.txt" '
    [.[].workflow_runs[] | select(.event != "pull_request")] as $runs
    | $listed | split("\n") | map(select(length > 0 and (startswith("#") | not)))[]
    | . as $file
    | [$runs[] | select((.path | split("@")[0]) == ".github/workflows/" + $file)] as $mine
    | ([$mine[] | select(.status == "completed")]
       | sort_by(.run_started_at // .created_at) | last | .conclusion // "absent (none completed)") as $newest
    | ([$mine[] | select(.conclusion == "success" and ((.head_branch // "") | startswith("candidate/")))]
       | if length > 0 then "candidate" else "no-candidate" end) as $candidate
    | [$file, $newest, $candidate] | @tsv' <<< "$runs")"

if [[ -z "$verdicts" ]]; then
    echo "error: scripts/gated-workflows.txt lists no workflow" >&2
    exit 1
fi

refused=0
while IFS=$'\t' read -r file newest candidate; do
    if [[ "$newest" != success ]]; then
        echo "error: workflow $file for $commit is '$newest', not success" >&2
        refused=1
    elif [[ "$candidate" != candidate ]]; then
        echo "error: workflow $file has no successful run for $commit on a candidate/ branch" >&2
        refused=1
    else
        echo "workflow $file: success, on a candidate branch"
    fi
done <<< "$verdicts"

if [[ "$local_only" != success ]]; then
    echo "error: the '$GATE_STATUS_CONTEXT' status on $commit is '$local_only', not success;" >&2
    echo "       run 'just check-local-only', then 'just local-only-status'" >&2
    refused=1
else
    echo "status $GATE_STATUS_CONTEXT: success"
fi

if [[ "$refused" -ne 0 ]]; then
    echo "       push the commit with 'just push-candidate <name>' and wait for its" >&2
    echo "       candidate CI before moving main or tagging (book: CI and Release)" >&2
    exit 1
fi
