# spec, CHAT Specification

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/README.md)

## Example-file specification

Diagnostic contracts are real, standalone CHAT files with authored claims,
one directory per rule or notation:

- `rules/<code>/`: the examples for one error code, each mistake beside its
  repair in `fixed/` under the same name;
- `notation/<name>/`: valid examples of one notation;
- `gallery/`: short realistic transcripts that combine notations.

Each directory's `README.md` explains the rule or notation and ends with a
table, `File | What it shows | Must report`, whose last column is the claim:
`nothing`, or the decided diagnostics, such as `E543 line 4` or
`E504 end of file`, separated by `;`. A person writes every claim; no tool
writes one. Further diagnostics on a claimed line are tolerated, and any
diagnostic elsewhere fails the example.

Three facts about a directory come from outside its table:

- **Rule profile.** A rule directory's examples run under the rule selection
  its code's registry entry names (`rules = "strict_linkers"` in
  `codes/error-codes.toml` runs them as `chatter validate --strict-linkers`
  would); notation and gallery pages use the default.
- **Transcript names.** A rule about the file's own name (W109, W110) has the
  name as the content under test, and some names cannot be a tracked file
  name (a decomposed Unicode spelling, or two names differing only in case).
  The optional `transcript-names.toml` maps an example file to the name it
  is validated under, spelled exactly with TOML's `\u` escapes; the harness
  and the CHECK comparison write a copy under that name and judge the copy.
- **No example.** A code the registry marks `unreachable_from_chat` may have a
  page with an empty table; any other code must list at least one file.

`just examples` checks every page with both parsers through the same runner
`chatter validate` uses. An example a parser does not yet satisfy is listed
in `known-failures.toml` with the reason and an owner. Adding or editing an
example recompiles nothing. The old `errors/*.md` page format, with TOML
frontmatter, was retired on 2026-11-25; every code is documented by its
`rules/<code>/` directory.

## Overview

The example directories above define what Chatter reports for real files,
valid and invalid. `spec/tools/` publishes the error documentation from the
rule pages and generates the model's code enum from the registry. Corpus candidate selection and live parser/model validation live in the
sibling `spec/runtime-tools/` crate.

**Specs are the source of truth.** Generated artifacts should never be edited
by hand.

## Structure

```
spec/
├── rules/                One directory per error code: README.md + .cha examples
├── notation/             Valid examples of one notation per directory
├── gallery/              Realistic transcripts combining notations
├── codes/                The code registry (error-codes.toml)
├── symbols/              Shared symbol registry (JSON + generators)
├── tools/                Core generator crate (package `generators`)
│   └── src/bin/          Spec-to-artifact entry points
├── runtime-tools/        Candidate selection + live parser/model validation
│   └── src/bin/          Live parser/model-aware entry points
└── docs/                 Format reference and guides
    ├── ERROR_SPEC_FORMAT.md   ← Example-directory format reference
    └── WRITING_ERROR_SPECS.md ← Quick guide to writing rule examples
```

## Key Commands

```bash
# Regenerate every committed artifact derived from spec/: the model's
# generated sources and the published error documentation.
just spec-gen

# Report which of them are stale, writing nothing. This is what the gate runs.
just spec-check

# (docs/errors/ is a spec-gen artifact; no separate command.)

# Does every rule, notation and gallery example satisfy its claim?
just examples
```

## Current coverage

**Run `just spec-status`.** This section used to hold a
five-row table of counts, and on 2026-08-21 every one of them was wrong:
construct specs 164 against 134, error specs 197 against 238, codes covered
181/181 against 224/224, examples 169 against 180, stubs 12 against 4. It had
been wrong long enough that the doc-dates ratchet listed this file as known
stale, and a sweep that restamped the header without re-grounding the body
briefly made it certify as CURRENT, which is worse than being listed as stale.

Numbers that two commands derive do not belong in prose.

Run `just coverage-authored target/authored-coverage` with a new output
directory to measure code reached by the authored files and their public
parser fragments. Use the receipt's language-path total and uncovered spans
to select the next example.

## Workflows

See `docs/ERROR_SPEC_FORMAT.md` for the format reference: claim tables
and template usage.

See `docs/WRITING_ERROR_SPECS.md` for the step-by-step rule-example workflow.
See `docs/CURATION_WORKFLOW.md` for turning candidate material into authored examples.

## See Also

- `tools/AGENTS.md`: Core generator crate details
- `runtime-tools/`: Runtime-aware spec tooling
- `AGENTS.md` (spec directory), AI assistant guidance
- `../crates/talkbank-parser-tests/AGENTS.md`: Parser test crate

---
