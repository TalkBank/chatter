#!/usr/bin/env bash
# The local evidence: the receipts `just check` and `just check-local-only`
# write, and the commit status `just local-only-status` posts. Sourced, never
# run.
#
# THE ONE OWNER of the receipts' names, their paths, the comparison against
# them and the status context. Nothing else reads a receipt file or spells its
# name; `scripts/release/require-green-workflows.sh` sources this file for the
# context it requires.
#
# The receipts are a closed set, each named for the recipe that writes it:
#
#   check        an unscoped `just check` (the seconds tier, Clippy, the
#                workspace tests, the cross-build preview); `just
#                push-candidate` refuses to push a tree it does not cover
#   local-only   `just check-local-only` (TSGU, CLAN CHECK); the
#                `local-only` commit status is posted from it
#
# The flow (book: CI and Release), RECEIPT one of the names above:
#
#   gate_begin RECEIPT             empty that receipt; stamp the working tree
#   (the checks run)
#   gate_finish RECEIPT            re-stamp; write it only if nothing changed
#   gate_receipt_covers RECEIPT T  does that receipt name tree T?
#   gate_post_status               post the `local-only` success status on a
#                                  clean HEAD the local-only receipt covers
#                                  and GitHub already has
#
# The stamp is the content hash of the working tree (scripts/tree-stamp.sh),
# so checking loose bytes and then committing them keeps the receipt valid.
# The receipt lives in the git directory (`git rev-parse --git-path`, never a
# literal `.git`: in a worktree `.git` is a file), so it is never committed.

# The commit status context the release check requires.
GATE_STATUS_CONTEXT=local-only

# Where RECEIPT lives. An unknown name is refused, never mapped to a default.
gate_receipt_path() {
    case "${1:?gate_receipt_path needs a receipt: check or local-only}" in
        check) git rev-parse --git-path check-passed ;;
        local-only) git rev-parse --git-path local-only-passed ;;
        *)
            echo "gate-receipt: unknown receipt '$1' (check or local-only)" >&2
            return 2
            ;;
    esac
}

# Invalidate RECEIPT, then record the tree about to be checked.
gate_begin() {
    local path
    path="$(gate_receipt_path "${1:?gate_begin needs a receipt}")"
    : > "$path"
    GATE_RECEIPT_TREE="$(bash scripts/tree-stamp.sh)"
}

# Write RECEIPT, only if the tree is still the one `gate_begin` stamped.
gate_finish() {
    local path final_tree
    path="$(gate_receipt_path "${1:?gate_finish needs a receipt}")"
    final_tree="$(bash scripts/tree-stamp.sh)"
    if [[ "$final_tree" != "${GATE_RECEIPT_TREE:?gate_finish runs after gate_begin}" ]]; then
        echo 'gate: content changed during verification; run the checks on the final tree.' >&2
        return 1
    fi
    printf '%s\n' "$final_tree" > "$path"
}

# Succeed when RECEIPT records exactly TREE. An absent or emptied receipt
# covers nothing.
gate_receipt_covers() {
    local receipt="${1:?gate_receipt_covers needs a receipt}"
    local tree="${2:?gate_receipt_covers needs a tree id}" path recorded
    path="$(gate_receipt_path "$receipt")"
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
    if ! gate_receipt_covers local-only "$tree"; then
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
