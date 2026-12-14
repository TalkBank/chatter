# Spec System

**Status:** Current
**Last modified:** {{git-dates:page}}

`spec/` owns authored construct examples, diagnostic contracts (the rule,
notation and gallery example directories) and the code registry. These contracts guide implementation; observed output does not define
CHAT validity. Some tests, fixtures and error documentation are generated from
them, alongside hand-written tests and reference data. Change a generated
artifact's owner rather than hand-editing its output.

This chapter is the reference: what the spec files contain, what each field
does, and what checks them. To make a change, follow
[Spec Workflow](../contributing/spec-workflow.md).

## Start here: ask the system

For a current derived inventory, use:

```bash
just spec-status
```

It reports, derived from the same code the gates use rather than from prose:
how many rule pages exist and the registry status of each one's code, how
many example files they hold, the state of CLAN CHECK parity, and which check
covers what. Whether each example's claim holds is `just examples`'s answer. If this page and
that command disagree, investigate both against the source contracts. A report
describes observations; it does not decide whether behavior is correct.

## The specification's sources

Every example in the specification is a real, standalone CHAT file in an
example directory, judged where it is. Until 2026-11-27 there was a second
kind, fenced fragments under `spec/constructs/` with expected Tree-sitter
trees, from which a generator wrote the grammar corpus and a Rust table
checked only for a clean parse. Each of those constructs moved into a
`spec/notation/` directory, where it is validated on both parsers, its
models compared, its round trips and CLAN CHECK run, and the generator, its
templates and its outputs were deleted. Tree-sitter's own tests are the
hand-maintained cases under `grammar/test/corpus/manual/`, which pin the
tree shape of every node kind the examples reach.

### Example directories, `spec/rules/`, `spec/notation/`, `spec/gallery/`

Diagnostic contracts are real, standalone CHAT files with authored claims,
one directory per rule or notation:

- `rules/<CODE>/`: the examples for one error code, invalid cases beside
  their repairs, plus valid controls;
- `notation/<name>/`: valid examples of one notation;
- `gallery/`: short realistic transcripts that combine notations.

Each directory's `README.md` explains the rule or notation (a rule page's
first line is `# <CODE>: <title>`) and holds a table whose header is exactly
`File | What it shows | Must report`, one row per `.cha` file in the
directory, searched recursively:

```markdown
| File | What it shows | Must report |
| --- | --- | --- |
| `two-form-markers-on-one-word.cha` | Two form markers on one word | E203 line 6 |
| `one-form-marker-before-a-part-of-speech.cha` | One form marker before a part of speech | nothing |
```

The last cell is the claim: `nothing` (no diagnostic of any severity), or the
decided diagnostics separated by `;`, each `E### line N` or `E### end of
file`. A person writes every claim; no tool writes one.
`talkbank_parser_tests::example_claims` admits a page (`ExampleDirectory::load`)
and refuses a malformed cell, a duplicate row, a row without a file and a file
without a row before anything runs.

### How a claim is judged

The example harness
(`cargo test -p talkbank-parser-tests --test integration example_specification`,
or `just examples`) validates every file through the same runner `chatter
validate` uses, once per parser, and judges each report against its claim
(`example_claims::judge`):

- Tree-sitter must report every claimed diagnostic under its claimed code
  at its claimed place. Error codes matter because
  users, the language server and downstream editors act on them. A place
  holding only other errors is `Miscoded`; a place with no error at all is
  `Unflagged`, the worse failure. For a file claimed valid, reports must
  stay at claimed places. A `nothing` claim requires silence;
- re2c is judged by verdict only: on a file claimed invalid some error
  anywhere in the file suffices, whatever its code or place, because
  identical codes and places across backends are a non-goal; on a file
  claimed valid it may report no error, and on a `nothing` claim nothing at
  all.

Every example claimed `nothing` must also survive the CHAT roundtrip and a
JSON roundtrip. Every example is also validated with CRLF and with CR line
endings (`EndingJudgment`): an example claimed invalid must still report
some error, whatever its codes or places, since which diagnostics report an
invalid file is detail; any other example must report exactly what it
reports with LF, so a `nothing` example reports nothing under every ending.
`just examples-check` holds every example against the newest CLAN CHECK, in
both directions and in one CHECK pass, reading Chatter's verdict from its own
run rather than from the claim. Each example lands in one `Standing`, an
exhaustive match over Chatter's verdict, CHECK's verdict and what
`spec/check-divergences.toml` records for it:

| Chatter | CHECK | Recorded | Standing |
| --- | --- | --- | --- |
| accepts | accepts | nothing | agree |
| rejects | rejects | nothing | agree |
| accepts | rejects | `[[divergence]]` | recorded acceptance |
| accepts | rejects | nothing | fails: add the rule or record the reason |
| rejects | accepts | `[[stricter]]` | ruled stricter |
| rejects | accepts | nothing | unruled stricter: passes only while listed in `spec/check-stricter-baseline.txt` |
| any other pairing | | a record | fails: the record is stale |

Chatter may be stricter than CHECK, but CHECK accepting is not itself a rule,
and each stricter choice needs the maintainer's ruling. The stricter examples
that predate that requirement are listed in `spec/check-stricter-baseline.txt`,
grouped by the code each is rejected for under a per-code summary: the
inventory of unruled stricter choices. It is a ratchet that only shrinks. A
new unruled example fails; so does a listed one whose ruling is now recorded,
that CHECK now rejects, that Chatter now accepts or that no longer exists.
The harness writes the file: `CHATTER_STRICTER_BASELINE=shrink just
examples-check` rewrites it from the lines that still hold and never adds one.

One population serves every reader that needs "all the spec examples":
`example_claims::every_committed_example()` admits every page and resolves
each example's rule profile, and the harness, the error-node oracle, the
re2c parity corpus and the async-admission contract all read it rather than
walking `spec/` themselves.

### What comes from outside the table

- **Rule profile.** A rule directory's examples run under the rule selection
  its code's registry entry names (`rules = "strict_linkers"` runs them as
  `chatter validate --strict-linkers` would); notation and gallery pages use
  the default. The type is `talkbank_spec_vocabulary::rule_profile::RuleProfile`.
- **Transcript names.** A file is validated under its own stem, which rules
  about the file's own name (E531, W109, W110) compare against. Where the name
  under test cannot be a tracked file name (a decomposed Unicode spelling, or
  two names differing only in case), the optional `transcript-names.toml`
  maps the file to the name it is validated under, and the harness judges a
  copy written under that name.
- **Known failures.** An example a parser does not yet satisfy is listed in
  `spec/known-failures.toml` with the reason and an owner. A listed example
  that passes fails the run until its entry is removed, so the list only
  shrinks by being kept true.
- **No example.** A code the registry marks `unreachable_from_chat` may have
  a page with an empty table; any other code must list at least one file.

### `kind` and `status` are facts about a CODE, and live in the registry

Both are properties of the CODE, not of a document about it. They live in
[`spec/codes/error-codes.toml`](#the-code-registry), one entry per code, and a
rule page reaches them through the code its directory is named for. Generated
Rust still needs to be current, and declared implementation status still
needs behavioral evidence: the error-code demonstration gate fails when an
implemented code is named by no claim the harness holds, or when a code the
registry calls not implemented, deprecated or unreachable is named by one.

The old `spec/errors/*.md` pages, with `+++` TOML frontmatter and
`[[example]]` entries, were retired on 2026-11-25, together with the fixture
corpus generated from them and the observation snapshot of what fired on
their examples. The claim tables are the one record of what fires on each
example now.

## The code registry

`spec/codes/error-codes.toml` is the source of truth for everything true of a
CODE, as opposed to true of a document about one:

```toml
[[code]]
code    = 'E202'
variant = 'MissingFormType'   # the ErrorCode variant it compiles to
summary = 'Missing form type on special word.'   # the variant's rustdoc
kind    = 'Invalidity'
status  = 'implemented'

[[retired]]
code   = 'W601'
reason = 'renumbered to E756 on 2026-07-16; the warning prefix was the bug'
```

`crates/talkbank-model/src/errors/codes/generated_error_code.rs` (the
`ErrorCode` enum) and `generated_diagnostic_kind.rs` are both GENERATED from
it. The currency check compares those outputs with the registry; it does not
prove that every declared implemented code has a reachable, correct producer.

The schema, with a reason per field, is
`talkbank_spec_vocabulary::registry`. It refuses, at load: an unrecognised key,
a code registered twice, two codes compiling to one Rust identifier, and a
RETIRED number brought back; the load error names the retirement's own
recorded reason. Reusing a retired number such as `W210`, `W601` or `E754` is
therefore unrepresentable.

Registry loading has distinct wire and admitted representations. Private
`CodeDefinition` values hold the decoded fields. Consuming registry admission
checks uniqueness and retirement while moving each definition into a sealed
`CodeEntry`. The public entry type has private fields and implements no
deserialization. Successful `CodeRegistry` values expose the admitted entries.
Failed admission drops partially built entries and returns its classified error.

```mermaid
flowchart TD
    text[TOML bytes] --> definitions[Private CodeDefinition values]
    definitions --> admission[Consuming registry admission]
    admission --> refused[RegistryError]
    admission --> registry[CodeRegistry]
    registry --> entries[Registered CodeEntry values]
    entries --> status[Runtime status admission]
    status --> runtime[RuntimeCode]
    entries --> docs[Documented metadata]
```

Entry construction shares the cross-entry checking traversal. Retirement
lookups borrow codes and reason text from the retained retirement records.
Identifier and code lookup keys remain owned for the duration of the admission
pass. A downstream compile-fail contract guards the public deserialization
boundary. Raw TOML tests establish the remaining wire and cross-entry policies.

What the registry deliberately does NOT own is whether a code is DOCUMENTED.
That is a coverage question, and `error_code_specs` asks it as one: a variant
with no `spec/rules/<CODE>/README.md` is a coverage gap, not a vocabulary
divergence.

## What is generated, and by what

`just spec-gen` regenerates the artifacts in the combined spec registry:
`spec/tools/src/artifacts.rs` and `spec/runtime-tools/src/artifacts.rs`. The
runtime half owns the combined book table.
The source-only bootstrap writes model sources before Cargo rebuilds the runtime
writer. The combined iterator checks both phases; the runtime writer writes only
post-bootstrap artifacts. These registries do not cover every generated file in
the repository. The broader `just regen` recipe also
invokes other producers. See [Spec Tooling](spec-tooling.md) for the compiled
dependency and bootstrap limits; artifact iteration order alone is not a
complete dependency proof.

Within each generator or currency-check invocation, `ArtifactSources` binds
authored inputs to one checkout. It loads only the source kinds a selected
artifact needs. Once admitted, the registry and specifications stay available
to every renderer in that run. Each code's error page and its index row are
rendered from the same admitted rule page, its files in the table's order and
the code's registry facts. Examples are judged where they are, never lowered into a copy.

```mermaid
flowchart LR
    root[One source checkout] --> registry[Admit the code registry]
    root --> rules[Admit rule pages and their files]
    registry --> bootstrap[Render model sources]
    registry --> rules
    rules --> docs[Render pages and index]
```

{{#include generated/spec-artifacts.md}}

That table is itself generated from the registry, and the currency gate keeps
it true.

A rule page's published files show each example's bytes; a file written
with CR or CRLF endings is displayed with LF and a note saying so, while the
committed file keeps its original bytes.

Other producers sit outside this combined registry, including the separate
form-marker and symbol registries below, schema, traversal and CHECK assessment.

`docs/errors/*.md` is a tracked, committed registry artifact like any other:
`just spec-gen` writes it and `just spec-check` compares it.

Two registries under `spec/` own closed vocabularies and generate every site
that names them: `spec/symbols/symbol_registry.json` (`just symbols-gen`) and
`spec/form_markers/form_marker_registry.json` (`just form-markers-gen`). Each
has its own README and its own drift gate.

The form-marker compiler admits renderable codes and Rust variant names,
checks the exact label payload, and sorts by marker code before claiming
unique marker, variant and anchor identities. The canonical order makes
duplicate marker codes adjacent. The Rust, re2c and book renderers consume
the admitted registry.

```mermaid
flowchart LR
    json[Form-marker registry JSON] --> row[Admit each identifier and label payload]
    row --> order[Sort by marker code]
    order --> registry[Claim distinct codes, variant names and anchors]
    registry --> render[Render Rust, re2c and book outputs]
    render --> plan[Admit the owned output files]
```

Shared-directory artifacts (`Ownership::NamedFiles`) replace their named
files only when the rendered bytes differ. The generator reports actual writes.
Whole-directory artifacts additionally require the directory ownership capability
described below before obsolete files may be pruned.

**The grammar's tests are hand-written.** `grammar/test/corpus/manual/` holds
them; no generator writes into the grammar's test tree. A whole-directory
artifact such as `docs/errors/` is published through `GeneratedDir`, which
requires the directory's regular `.generated-output-dir` marker and refuses
one marked `.human-authored`:

```mermaid
flowchart LR
    target[Observe output directory] -->|Missing| admitted[Admitted generated directory]
    target -->|Existing directory| markers[Observe marker entries]
    target -->|Symlink or other file| refuse[Refuse publication]
    markers -->|Regular generated marker only| admitted
    markers -->|Authored, absent or invalid ownership| refuse
    admitted --> plan[Inventory obsolete files and plan replacements]
    plan -->|Check| report[Report byte and inventory differences]
    plan -->|Write| write[Publish each changed file atomically]
```

The named-node census admits a nonempty required catalogue after exclusions.
It parses one reference file at a time, uses the native root’s ERROR/MISSING
summary, and walks named kinds once with one cursor. It retains filenames
only for observed unconditional violations. Complete node presence still
requires a separate verdict on recovery and observed exclusions.

```mermaid
flowchart LR
    catalog[Node-types JSON and exclusions] --> required[Admit required named kinds]
    source[Authored reference file] --> parse[Parse once with the pinned grammar]
    parse --> health[Observe native recovery summary]
    parse --> kinds[Walk named kinds with one cursor]
    required --> report[Completed census]
    kinds --> report
    health --> report
    report --> verdict[Coverage and policy verdict]
```

## What checks what

| Gate | Checks | Needs |
|---|---|---|
| `every_generated_artifact_is_current` | outputs enumerated by the combined spec artifact registry against current rendering | |
| `example_specification` (`talkbank-parser-tests`) | every rule, notation and gallery example satisfies its claim on both parsers, with roundtrips and line-ending variants | |
| `error codes have spec files` (`talkbank-parser-tests` gate) | every registered code has `spec/rules/<CODE>/README.md` | |
| `error codes are demonstrated` (`talkbank-parser-tests` gate) | every implemented code is named by a held claim, and no excused status is contradicted by one | |
| `manifest_agrees_with_clan_reference` | parity manifest against `check.cpp` | |
| `generated_form_marker_sites_are_current` | form-marker outputs against the registry | |
| `generated_symbol_sets_are_current` | symbol-set outputs against the registry | `node` |
| `clan_check_grounding` | fixtures against the REAL CLAN binary | CLAN, `CHATTER_CLAN_RUN` |

Every row except `clan_check_grounding` runs under `just test`, since the
spec crates are members of the one workspace; `just test-spec` runs the
spec-side rows alone. `clan_check_grounding`
is `#[ignore]`d and catches UPSTREAM drift; `refresh-unix-clan.sh` runs it after
a successful CLAN sync, which is the moment it matters.

The fragment deck consumes each authored occurrence and compares each
distinct combination of exact bytes, public entry point and observed
conversation mode once. A failure names the first authored occurrence.
The structural header fragments are included, and a diagnostic example
without a model exercises the fragment invocations without asserting a
file mode. The ordinary validation worker also has an authored check
with its default roundtrip setting, using a valid and a warning-bearing
overlap example.

```mermaid
flowchart LR
    claims["Authored claims and files"] --> source["Observe file and option headers"]
    source --> cuts["Select whole files and public fragments"]
    cuts --> identity["Deduplicate by bytes, entry point and context"]
    identity --> peers["Compare Tree-sitter and re2c"]
```

## CLAN CHECK assessment

See the generated [CHECK Assessment](errors-and-validation/check-parity-audit.md)
for the current inventory, adjudications, architectural mandate, completion
limits and rules for reopening an obligation. Its authored manifest is the
single authority; this chapter deliberately does not repeat the verdict scheme
or completion claims. `just spec-status` derives its assessment summary from
the same shared types and manifest. Neither report substitutes for a fresh
runtime observation of a specific CHECK executable.

## Related

- [Spec Workflow](../contributing/spec-workflow.md), how to make a change.
- [Testing](../contributing/testing.md), the wider test strategy.
- [Grammar Governance](grammar-governance.md), the grammar side.
