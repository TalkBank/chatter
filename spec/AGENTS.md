# Specification agent guidance

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/AGENTS.md)

The [repository guidance](../AGENTS.md) governs workflow and publication.
This file adds spec-specific ownership and review rules; it does not introduce
automatic checks or replace the contributor documentation.

## Canonical references

- [Spec System](../book/src/architecture/spec-system.md): schemas, claims,
  generated artifacts and their acceptance limits.
- [Spec Workflow](../book/src/contributing/spec-workflow.md): authoring,
  bootstrap, regeneration and verification.
- [Specification Format](docs/ERROR_SPEC_FORMAT.md): claim tables, construct
  format and rules that types cannot express.
- [Generator guidance](tools/AGENTS.md): implementation boundaries.

Use `just spec-status` when a live derived status is needed. Reuse retained
source-bound results where appropriate; a status report is not the authority
for changing a rule.

## Authored inputs and generated outputs

Specs own the examples and claims from which their registered tests and
error-reference pages are generated. They are not the source of every
handwritten integration test or manual grammar case.

- `spec/codes/error-codes.toml` defines diagnostic codes, variants, documentation,
  kinds and implementation status. Spec files document a code; they do not
  duplicate its registry metadata.
- `spec/rules/<CODE>/`, `spec/notation/` and `spec/gallery/` hold standalone
  CHAT examples; each directory's `README.md` claim table says what Chatter
  must report for each file (`nothing`, or codes at places). A person writes
  every claim; the example harness checks it on both parsers.
- `spec/known-failures.toml` lists examples a parser does not yet satisfy,
  each with its reason and owner; `spec/check-divergences.toml` gives the
  reason for each example Chatter accepts and CLAN CHECK rejects
  (`[[divergence]]`), and the maintainer's ruling for each example Chatter
  rejects and CHECK accepts (`[[stricter]]`).
- A new error example must be rejected by CLAN CHECK too, or carry a recorded
  `[[stricter]]` ruling. `spec/check-stricter-baseline.txt` lists the unruled
  stricter examples that predate that rule; it only shrinks, and nothing is
  ever added to it to make a new example pass (`just examples-check`).

The generated artifact table in Spec System is derived from the owning
registry. Do not keep another hand-maintained destination list here.
`grammar/test/corpus/manual/` is hand-maintained and never a generated
destination: the grammar's tests pin tree shape, while what is valid and what
it means is specified here, by the example directories. Never hand-edit generated outputs or redirect a generator into a
shared authored tree.

## Review and verification

Use the canonical recipes from the repository root: `just spec-gen` owns
registered spec artifacts; `just spec-check` checks their currency without
rewriting them. Changes to generated inputs follow the complete `just regen`
workflow and affected behavioral verification described in the root guidance.
Documentation-only edits need proportional documentation checks, not regeneration.

The spec crates (`generators`, `spec-runtime-tools` and
`talkbank-spec-vocabulary`) are members of the root Cargo workspace, so the
root `just test`, `just check`, `just clippy` and candidate CI cover them. For a scoped loop,
run `just test-spec`, or select a package with `-p` from the repository root
(for example `cargo test -p generators --locked`).
Do not launch concurrent Cargo commands in the same workspace or interpret
artifact currency as behavioral, feature-completeness or release acceptance.

The corpus emitter checks `Expected CST` against the native root for a complete
document or the exact source-bound subtree of a wrapped fragment. Review the
intended construct when that check reports a mismatch. Generated tests and the
example harness provide finite evidence about CHAT coverage.

When a grammar change alters which diagnostics an example emits, review its
claim and rationale before changing either. Preserve valid controls and
examples another code reviewably reports. Do not delete an example merely
because its original diagnostic disappeared or change registry status to
improve a count. Deferred implementation does not excuse a contradicted claim.

Preserve unrelated dirty and staged work when a command fails. Investigate the
failure and repair owned inputs; do not automatically revert or delete outputs.
Publication and independent-operator acceptance remain separate from local
generation and testing.
