---
name: regen-spec-artifacts
description: Regenerate the artifacts derived from spec/ (the error-code registry sources and published error documentation) after touching spec/rules/, spec/notation/ or spec/gallery/ (adding a rule page, an example, or editing a claim table). Use after ANY spec change.
allowed-tools: Bash, Read, Edit, Write, Grep, Glob
---

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/.claude/skills/regen-spec-artifacts/SKILL.md)

# Spec Artifact Regeneration

The example specification is authored: each rule page `spec/rules/<CODE>/`,
notation family `spec/notation/<family>/` and gallery entry holds a
`README.md` claim table and standalone `.cha` files. Nothing generates tests
from it; the example harness reads the files directly. What is generated from
`spec/` is listed in the artifact registry, `spec/tools/src/artifacts.rs`.

## After any spec change

```bash
just spec-gen      # rewrite every committed artifact from the specs
just spec-check    # or ask whether the committed copies are current
just examples      # every claim holds on both parsers
```

`spec-gen` writes the model's generated error sources
(`crates/talkbank-model/src/errors/`, named files only) and the published
error documentation (`docs/errors/`). With CLAN available, also run
`just examples-check` (needs `CHATTER_CLAN_RUN`), which judges every example
Chatter accepts through CLAN CHECK and reads `spec/check-divergences.toml`.

If the grammar also changed, the grammar-change skill's sequence runs FIRST.
Grammar shape lives only in the hand-maintained cases under
`grammar/test/corpus/manual/`.

## Not part of `spec-gen`

`gen_form_markers` has its own registry and its own drift gate
(`just form-markers-gen`).

## Where the rest lives

- The example and claim format, what checks what:
  `book/src/architecture/spec-system.md`.
- The procedure: `book/src/contributing/spec-workflow.md`.
- Live state, derived rather than written down: `just spec-status`.

Reference corpus files must be valid CHAT (roundtrip gate); invalid examples
belong in `spec/rules/<CODE>/`.
