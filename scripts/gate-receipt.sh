#!/usr/bin/env bash
# The local-only evidence: the receipt `just check-local-only` writes, and the
# commit status `just local-only-status` posts from it. Sourced, never run.
#
# THE ONE OWNER of the receipt's name, its path, the comparison against it and
# the status context. Nothing else reads the receipt file or spells its name;
# `scripts/release/require-green-workflows.sh` sources this file for the
# context it requires.
#
# The flow (book: CI and Release):
#
#   gate_begin            empty any old receipt; stamp the working tree
#   (the checks run)
#   gate_finish           re-stamp; write the receipt only if nothing changed
#   gate_receipt_covers   does the receipt name this tree?
#   gate_post_status      post the `local-only` success status on a clean,
#                         checked HEAD that GitHub already has
#
# The stamp is the content hash of the working tree (scripts/tree-stamp.sh),
# so checking loose bytes and then committing them keeps the receipt valid.
# The receipt lives in the git directory (`git rev-parse --git-path`, never a
# literal `.git`: in a worktree `.git` is a file), so it is never committed.

# The commit status context the release check requires.
GATE_STATUS_CONTEXT=local-only

# Where the receipt lives.
gate_receipt_path() {
    git rev-parse --git-path local-only-passed
}

# Invalidate any previous receipt, then record the tree about to be checked.
gate_begin() {
    : > "$(gate_receipt_path)"
    GATE_RECEIPT_TREE="$(bash scripts/tree-stamp.sh)"
}

# Write the receipt, only if the tree is still the one `gate_begin` stamped.
gate_finish() {
    local final_tree
    final_tree="$(bash scripts/tree-stamp.sh)"
    if [[ "$final_tree" != "${GATE_RECEIPT_TREE:?gate_finish runs after gate_begin}" ]]; then
        echo 'gate: content changed during verification; run the checks on the final tree.' >&2
        return 1
    fi
    printf '%s\n' "$final_tree" > "$(gate_receipt_path)"
}

# Succeed when the receipt records exactly TREE. An absent or emptied receipt
# covers nothing.
gate_receipt_covers() {
    local tree="${1:?gate_receipt_covers needs a tree id}" path recorded
    path="$(gate_receipt_path)"
    [[ -s "$path" ]] || return 1
    recorded="$(< "$path")"
    [[ "$recorded" == "$tree" ]]
}

# Post the `local-only` success status on HEAD, refusing unless the working
# tree is clean, the receipt covers HEAD's tree, and GitHub has HEAD.
gate_post_status() {
    local head tree
    if [[ -n "$(git status --porcelain)" ]]; then
        echo 'local-only-status: REFUSED: the working tree is not clean; the status names a commit, so commit first.' >&2
        return 1
    fi
    head="$(git rev-parse HEAD)"
    tree="$(git rev-parse 'HEAD^{tree}')"
    if ! gate_receipt_covers "$tree"; then
        echo "local-only-status: REFUSED: 'just check-local-only' has not passed on HEAD's tree $tree." >&2
        return 1
    fi
    if ! gh api "repos/{owner}/{repo}/commits/$head" --silent 2> /dev/null; then
        echo "local-only-status: REFUSED: GitHub does not have $head; push it first." >&2
        return 1
    fi
    gh api --method POST "repos/{owner}/{repo}/statuses/$head" --silent \
        -f state=success \
        -f "context=$GATE_STATUS_CONTEXT" \
        -f "description=traversal-verify, check-grounding, examples-check passed on tree ${tree:0:12}"
    echo "posted '$GATE_STATUS_CONTEXT' success on $head"
}
