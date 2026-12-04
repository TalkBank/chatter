#!/usr/bin/env bash
# Exercise the gate's evidence end to end, in an isolated local Git repository
# with a stand-in `gh` on PATH (the real one asks GitHub).
#
# 1. The pre-push hook: a branch push needs nothing; a push to `main` or a tag
#    asks scripts/release/require-green-workflows.sh once per commit, with an
#    annotated tag peeled to its commit, and a red verdict refuses. A push to
#    `main` of any commit but the one the local `main` holds is refused
#    before GitHub is asked.
# 2. The receipt (scripts/gate-receipt.sh): content changed during the checks
#    earns none; committing the checked bytes keeps it; a later edit does not.
# 3. The status: `gate_post_status` refuses a dirty tree, an unchecked HEAD
#    and a commit GitHub does not have, and otherwise posts `local-only`.
# 4. The verdict (the real require-green-workflows.sh over canned API
#    answers): green on a candidate plus the status passes; a red push run
#    hidden behind a newer pull-request run, a missing candidate run or a
#    missing status refuses.
# 5. An optional local pre-push hook receives Git's exact ref stream.
set -euo pipefail
source_root="$(git rev-parse --show-toplevel)"
fixture="$(mktemp -d)"
trap 'rm -r "$fixture"' EXIT
mkdir -p "$fixture/repo/scripts/release" "$fixture/empty-hooks" "$fixture/bin"

# The stand-in for `gh`. It logs every call, answers the runs query and the
# combined-status query from canned JSON (applying `--jq` as gh does), says
# whether it "has" a commit, and accepts a status post.
cat > "$fixture/bin/gh" <<'STUB'
#!/usr/bin/env bash
set -euo pipefail
printf '%s\n' "$*" >> "$GH_TEST_LOG"
jq_expr=""
previous=""
for arg in "$@"; do
    if [[ "$previous" == --jq ]]; then
        jq_expr="$arg"
    fi
    previous="$arg"
done
case "$*" in
    *"--method POST"*) ;;
    *actions/runs*) cat "$GH_TEST_RUNS" ;;
    *"/status --jq"*) jq -r "$jq_expr" "$GH_TEST_STATUS" ;;
    *commits/*) [[ "$GH_TEST_HAS_COMMIT" == yes ]] ;;
    *) echo "gh stand-in: unexpected call: $*" >&2; exit 2 ;;
esac
STUB
chmod +x "$fixture/bin/gh"
export PATH="$fixture/bin:$PATH"
export GH_TEST_LOG="$fixture/gh-log"
export GH_TEST_RUNS="$fixture/runs.json"
export GH_TEST_STATUS="$fixture/status.json"
export GH_TEST_HAS_COMMIT=yes

# The repository under test carries the receipt code and a stub of the verdict
# script, so the hook's half of the protocol is tested apart from the verdict.
cp "$source_root/scripts/tree-stamp.sh" "$source_root/scripts/gate-receipt.sh" "$fixture/repo/scripts/"
cat > "$fixture/repo/scripts/release/require-green-workflows.sh" <<'STUB'
#!/usr/bin/env bash
set -euo pipefail
printf '%s\n' "$1" >> "$GREEN_TEST_LOG"
[[ "$GREEN_TEST_VERDICT" == success ]]
STUB
export GREEN_TEST_LOG="$fixture/green-log"
export GREEN_TEST_VERDICT=success
git init -q -b work "$fixture/repo"
cd "$fixture/repo"
git config user.name 'Gate Test'
git config user.email 'gate@example.invalid'
git config core.hooksPath "$fixture/empty-hooks"
printf 'old\n' > source.txt
git add -A
git commit -qm old
old="$(git rev-parse HEAD)"
printf 'fixed\n' > source.txt
git commit -qam fixed
fixed="$(git rev-parse HEAD)"
zero=0000000000000000000000000000000000000000

# 1. A branch push needs nothing: no receipt exists and the tree is dirty.
printf 'loose edit\n' > source.txt
printf 'refs/heads/work %s refs/heads/candidate/x %s\n' "$fixed" "$zero" > "$fixture/refs"
: > "$GREEN_TEST_LOG"
bash "$source_root/.githooks/pre-push" < "$fixture/refs" > "$fixture/output" 2>&1
[[ ! -s "$GREEN_TEST_LOG" ]]

# `main` and a tag on the same commit: one question, about the peeled commit.
# The local `main` holds that commit, as the hook requires of a push to `main`.
git branch main "$fixed"
git tag -a tested -m tested "$fixed"
printf 'refs/heads/work %s refs/heads/main %s\nrefs/tags/tested %s refs/tags/tested %s\n' \
    "$fixed" "$old" "$(git rev-parse tested)" "$zero" > "$fixture/refs"
bash "$source_root/.githooks/pre-push" < "$fixture/refs" > "$fixture/output" 2>&1
printf '%s\n' "$fixed" | cmp - "$GREEN_TEST_LOG"
GREEN_TEST_VERDICT=red
if bash "$source_root/.githooks/pre-push" < "$fixture/refs" > "$fixture/output" 2>&1; then
    echo 'FAIL: main moved to a commit that did not pass the gate' >&2
    exit 1
fi
GREEN_TEST_VERDICT=success
# Sending `main` a commit other than the local `main`'s is refused, and the
# refusal comes before any question to GitHub.
printf 'refs/heads/work %s refs/heads/main %s\n' "$old" "$zero" > "$fixture/refs"
: > "$GREEN_TEST_LOG"
if bash "$source_root/.githooks/pre-push" < "$fixture/refs" > "$fixture/output" 2>&1; then
    echo 'FAIL: main moved to a commit the local main does not hold' >&2
    exit 1
fi
grep -q 'local main holds' "$fixture/output"
[[ ! -s "$GREEN_TEST_LOG" ]]
git restore source.txt

# 2. The receipt. Content changed during the checks earns none, and the old
# receipt is gone too.
# shellcheck source=scripts/gate-receipt.sh
source scripts/gate-receipt.sh
receipt="$(gate_receipt_path local-only)"
gate_begin local-only
printf 'changed during checks\n' > source.txt
if gate_finish local-only > "$fixture/output" 2>&1; then
    echo 'FAIL: a receipt recorded content changed during verification' >&2
    exit 1
fi
[[ ! -s "$receipt" ]]
if gate_receipt_covers local-only "$(git rev-parse 'HEAD^{tree}')"; then
    echo 'FAIL: an emptied receipt covered a tree' >&2
    exit 1
fi
# Checking loose bytes, then committing exactly those bytes, keeps the receipt.
printf 'checked\n' > source.txt
gate_begin local-only
gate_finish local-only
git commit -qam checked
checked="$(git rev-parse HEAD)"
gate_receipt_covers local-only "$(git rev-parse 'HEAD^{tree}')"
if gate_receipt_covers local-only "$(git rev-parse "$fixed^{tree}")"; then
    echo 'FAIL: the receipt covered a tree that was not checked' >&2
    exit 1
fi
# The receipts are separate: the local-only receipt is not a `check` receipt
# (push-candidate refuses on it), and an unknown receipt name is refused.
if gate_receipt_covers check "$(git rev-parse 'HEAD^{tree}')"; then
    echo 'FAIL: the local-only receipt covered a check the tree never had' >&2
    exit 1
fi
gate_begin check
gate_finish check
gate_receipt_covers check "$(git rev-parse 'HEAD^{tree}')"
if gate_receipt_path checked > "$fixture/output" 2>&1; then
    echo 'FAIL: an unknown receipt name was given a path' >&2
    exit 1
fi

# 3. The status.
printf 'later edit\n' > source.txt
if gate_post_status > "$fixture/output" 2>&1; then
    echo 'FAIL: a status was posted from a dirty tree' >&2
    exit 1
fi
git restore source.txt
git checkout -q "$fixed"
if gate_post_status > "$fixture/output" 2>&1; then
    echo 'FAIL: a status was posted on a commit whose tree was not checked' >&2
    exit 1
fi
git checkout -q -
GH_TEST_HAS_COMMIT=no
if gate_post_status > "$fixture/output" 2>&1; then
    echo 'FAIL: a status was posted on a commit GitHub does not have' >&2
    exit 1
fi
GH_TEST_HAS_COMMIT=yes
: > "$GH_TEST_LOG"
gate_post_status > "$fixture/output" 2>&1
grep -q -- "--method POST repos/{owner}/{repo}/statuses/$checked .*context=local-only" "$GH_TEST_LOG"

# 4. The verdict, from the real script over canned answers.
runs_for() {
    # $1 ci.yml push conclusion, $2 whether a newer pull-request run says success.
    local pr=""
    if [[ "$2" == newer-pr ]]; then
        pr=',{"path":".github/workflows/ci.yml","event":"pull_request","status":"completed","conclusion":"success","head_branch":"candidate/x","run_started_at":"2026-12-01T12:00:00Z"}'
    fi
    printf '[{"workflow_runs":[%s%s]}]\n' \
        "{\"path\":\".github/workflows/ci.yml\",\"event\":\"push\",\"status\":\"completed\",\"conclusion\":\"$1\",\"head_branch\":\"candidate/x\",\"run_started_at\":\"2026-12-01T10:00:00Z\"},{\"path\":\".github/workflows/cross-platform.yml\",\"event\":\"push\",\"status\":\"completed\",\"conclusion\":\"success\",\"head_branch\":\"${3:-candidate/x}\",\"run_started_at\":\"2026-12-01T10:00:00Z\"}" \
        "$pr" > "$GH_TEST_RUNS"
}
verdict() {
    bash "$source_root/scripts/release/require-green-workflows.sh" "$checked" > "$fixture/output" 2>&1
}
printf '{"statuses":[{"context":"local-only","state":"success"}]}\n' > "$GH_TEST_STATUS"
runs_for success none
verdict
runs_for failure newer-pr
if verdict; then
    echo 'FAIL: a newer, all-skipped pull-request run hid a red push run' >&2
    exit 1
fi
runs_for success none feature/x
if verdict; then
    echo 'FAIL: a workflow green only off a candidate branch passed' >&2
    exit 1
fi
runs_for success none
printf '{"statuses":[]}\n' > "$GH_TEST_STATUS"
if verdict; then
    echo 'FAIL: a commit without the local-only status passed' >&2
    exit 1
fi

# 5. The optional local hook receives Git's original byte stream.
export GATE_TEST_CAPTURE="$fixture/captured"
cat > .git/hooks/pre-push.local <<'HOOK'
#!/usr/bin/env bash
set -euo pipefail
cat > "$GATE_TEST_CAPTURE"
HOOK
chmod +x .git/hooks/pre-push.local
printf 'refs/heads/work %s refs/heads/candidate/x %s\n' "$checked" "$old" > "$fixture/refs"
bash "$source_root/.githooks/pre-push" < "$fixture/refs" > "$fixture/output" 2>&1
cmp "$fixture/refs" "$fixture/captured"
echo 'gate evidence: branch pushes free, main and peeled tags asked once, receipt, status refusals, verdict over canned runs and local-hook replay checked'
