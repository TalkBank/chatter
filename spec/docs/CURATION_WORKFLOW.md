# Curating Examples from Candidate Data

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/docs/CURATION_WORKFLOW.md)

Candidate discovery and public spec authoring are separate steps. A corpus
occurrence, successful parser recovery or candidate-tool result is not a
standalone validity oracle.

## Discovery

Use `just spec-corpus-candidates` with an explicitly selected input scope;
inspect its current help for available options. Do not assume a sibling data
directory exists or run an unbounded corpus search. Keep candidate outputs
outside authored and generated release trees.

Use only material authorized for inspection. Private corpus content and
identifiers must not be copied into public specs, fixtures or documentation.
Retain any required provenance in its appropriate authorized location.

## Review and promotion

1. Identify the relevant construct and justify its intended behavior against
   the specification or a reviewed ruling.
2. Write a small synthetic standalone example, in a notation or rule
   directory, that preserves the important interaction without copying
   private transcript content, and claim what Chatter must report for it.
3. Follow [Spec Workflow](../../book/src/contributing/spec-workflow.md) for
   CLAN CHECK, the grammar's shape cases and focused verification.

Mutation candidates follow the separate
[seed and claim review](../../book/src/contributing/spec-workflow.md#mutation-candidates-are-not-golden-tests).
A mutation name does not establish an expected diagnostic.

## Ownership

- Candidate artifacts are unreviewed discovery material, not release fixtures.
- The example directories (`spec/rules/`, `spec/notation/`, `spec/gallery/`)
  hold reviewed authored inputs.
- `grammar/test/corpus/manual/` is hand-maintained.

Do not copy candidate CHAT directly into generated outputs, hand-edit those
outputs, or treat passing generation as full semantic acceptance.
