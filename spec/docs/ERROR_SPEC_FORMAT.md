# Specification Format Reference

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/docs/ERROR_SPEC_FORMAT.md)

This document describes the format of the examples under `spec/rules/`,
`spec/notation/` and `spec/gallery/`. They are the **source of truth** for what
Chatter must report; generators in `spec/tools/` publish the error pages from
them, and the example harness in `talkbank-parser-tests` checks them.

## Example directories

Each directory holds real, standalone CHAT files and one `README.md`:

```
spec/rules/E{NNN}/README.md       one rule, named for its registered code
spec/rules/E{NNN}/*.cha           its examples (subdirectories such as fixed/ allowed)
spec/notation/<name>/README.md    valid examples of one notation
spec/gallery/README.md            realistic transcripts combining notations
```

A rule page's first line is `# E{NNN}: <title>`; the title is what the
published page and the error index show. The page's first table with the
header `File | What it shows | Must report` is the claim, one row per `.cha`
file under the directory:

```markdown
| File | What it shows | Must report |
| --- | --- | --- |
| `a-curly-apostrophe-in-a-word.cha` | A curly apostrophe in a word | E256 line 6 |
| `a-legal-shortening-before-a-character-mutation.cha` | A legal shortening before a character mutation | nothing |
```

**The reference is `talkbank_parser_tests::example_claims`**, which admits a
page (`ExampleDirectory::load`) and judges a report against a claim
(`judge`). It refuses, before anything runs: a page with no claim table, a
malformed cell, a duplicate row, a row naming a missing file and a file no
row names.

### Claims

- `nothing`: no diagnostic of any severity.
- Otherwise the decided diagnostics, separated by `;`, each `E### line N`
  or `E### end of file` (where a missing header is reported).

Every claimed code must be reported at its claimed place; for the re2c
parser, some error at a claimed invalidity's place suffices. Further
diagnostics at a claimed place are tolerated, and a diagnostic anywhere else
fails the example. A person writes every claim; no tool writes one.

### What comes from outside the table

- Code-level `kind`, implementation `status` and the rule profile
  (`rules = "strict_linkers"`) live only in `spec/codes/error-codes.toml`. A
  rule directory's examples run under its code's rule profile; notation and
  gallery pages use the default.
- `transcript-names.toml` (optional) gives an example a transcript name its
  file name cannot carry.
- `spec/known-failures.toml` lists examples a parser does not yet satisfy,
  each with a reason and an owner.
- A code the registry marks `unreachable_from_chat` may have an empty table;
  any other code lists at least one file.

The old `spec/errors/*.md` format, with `+++` TOML frontmatter and
`[[example]]` entries, was retired on 2026-11-25.

# Tools Reference

The [Spec System](../../book/src/architecture/spec-system.md) includes the
artifact table generated from the owning registry. Use that table instead of
a second hand-maintained destination inventory.

- `just spec-gen` writes registered spec artifacts; `just spec-check` checks
  currency without rewriting them.
- `just spec-status` reports derived counts and dispositions.
- `just examples` checks every rule, notation and gallery example against its
  claim on both parsers; `just examples-check` holds the valid ones against
  the newest CLAN CHECK.
- `just spec-node-coverage` reports reference-corpus grammar-node reach,
  not complete semantic or recovery coverage.
- `just spec-corpus-candidates`, `just spec-perturb` and
  `just spec-mutation-candidates` produce discovery material with different
  admission guarantees. Follow the canonical workflow before promotion.
- `just symbols-gen` and `just form-markers-gen` regenerate their closed
  vocabulary consumers from the respective registries.

Use `just --list` for wired recipes. Maintained golden generators are separate
binaries under `crates/talkbank-parser-tests/src/bin/`; inspect the relevant
owner before running one. Do not infer a complete regeneration workflow from
a directory's binary count.

Registry implementation status is authored metadata, not an observation.
The example harness establishes finite example behavior under selected
rules; neither counts nor artifact currency prove complete implementation.
