# Spec Workflow

**Status:** Current
**Last updated:** {{git-dates:page}}

How to change `spec/` and leave the repository consistent. For what the fields
MEAN, read [Spec System](../architecture/spec-system.md) first; this page is
the procedure.

Commands below describe the intended workflow. If a command disagrees with
this page, inspect its implementation and the governing contract: either the
documentation or the tool may be wrong. Observed output is not a specification.

## Before and after any spec change

```bash
just spec-status      # what state the spec system is in, derived from the gates
```

Run it before you start, so you know what "unchanged" looks like, and again at
the end. It counts the rule pages by their code's registry status and names
the gates; whether each example's claim holds is the example harness's answer:

```bash
just examples   # every rule, notation and gallery example, on both parsers
```

Do not flip a code's registry status merely to move a count. A code the
registry calls `not_implemented` that some held claim shows firing fails the
error-code demonstration gate until its status is corrected.

## Markdown tooling ownership

The independent spec workspace owns Comrak and Markdown admission. The canonical
`just spec-gen` and `just spec-check` routes consume standalone CHAT files and
their Markdown claim tables under `spec/rules/`, `spec/notation/` and
`spec/gallery/`. Error documentation is rendered from each rule page, its
files and the code's registry facts.

Dependency updates qualify the generator library contracts, generated-artifact
currency and the main workspace's resulting dependency graph. The CST replacement
journey exercises a real isolated Markdown file. Its retained exclusive block
loan carries the selected AST node through consuming replacement and releases
before serialization.

## Adding a notation example

A notation example shows one valid CHAT construct and what it means. It is a
complete standalone CHAT file in a `spec/notation/<construct>/` directory,
listed in that directory's `README.md` with the claim `nothing`, exactly as a
rule's control is (see the next section for the table's form). The page says,
in plain words, how to write the construct, what it means, and where the CHAT
manual describes it.

**1. Write the file.** Keep it minimal: the headers it needs and the
utterances that show the construct. Where the construct's meaning shows
through alignment, add a `%mor` tier (or `%pho`, `%wor`), so the example
fails if a parser counts a word it should not, or misses one it should.
Follow the current `%mor` conventions in the existing examples.

**2. Hold it to CLAN CHECK.** Run the newest CHECK on it. If CHECK rejects
it, fix the example, or record the divergence in
`spec/check-divergences.toml` with the ruling that decides it.

**3. Pin the tree shape** if the construct reaches a Tree-sitter node kind
or field no case under `grammar/test/corpus/manual/` shows yet: add a case
there with the reviewed tree (`tree-sitter parse` output without positions).

**4. Verify** with `just examples` and `just examples-check`.

## Adding an error example

A rule is documented by its directory, `spec/rules/<CODE>/`: a `README.md`
and the standalone CHAT files it lists. Examples may violate the rule, be
valid controls, or be rejected by a reviewed other diagnostic; the claim says
which. A `nothing` claim means Chatter reports no diagnostic of any severity
for that file.

**1. Write the file**, a complete standalone CHAT file, in the rule's
directory, named for what it shows (`two-form-markers-on-one-word.cha`). A
mistake's repair sits beside it, or in `fixed/` under the same name.

**2. Claim it** with a row of the page's table, whose header is exactly
`File | What it shows | Must report`:

```markdown
| File | What it shows | Must report |
| --- | --- | --- |
| `two-form-markers-on-one-word.cha` | Two form markers on one word | E203 line 6 |
| `one-form-marker-before-a-part-of-speech.cha` | One form marker before a part of speech | nothing |
```

The last cell is `nothing`, or the decided diagnostics separated by `;`, each
`E### line N` or `E### end of file`. A person writes every claim; no tool
writes one. A row without a file, or a `.cha` file without a row, refuses the
page. The claim rules are covered in full in
[Spec System](../architecture/spec-system.md); in short:

- **The claim is checked on both parsers, by verdict on re2c.** Every claimed
  code must be reported at its claimed place on Tree-sitter; further
  diagnostics at a claimed place are tolerated, and a diagnostic anywhere else
  fails the example. re2c needs some error anywhere in a file claimed invalid
  (identical codes and places across backends are a non-goal), no error in a
  file claimed valid, and nothing at all under a `nothing` claim.
- **`status` and `kind` are NOT the page's to declare.** They are facts about
  the CODE and live in `spec/codes/error-codes.toml`, one entry per code. A
  rule directory named for an unregistered code is refused. So is the rule's
  rule profile: a code registered with `rules = "strict_linkers"` runs its
  examples as `chatter validate --strict-linkers` would.
- **The file's own name is its transcript name**, which rules about the
  file's name (E531) compare against. Where the name under test cannot be a
  tracked file name, `transcript-names.toml` in the directory gives it.
- **An example a parser does not yet satisfy** is listed in
  `spec/known-failures.toml` with the reason and an owner; a listed example
  that passes fails the run until its entry is removed.

Then run `just examples`, and `just examples-check` to hold every example
against the newest CLAN CHECK. Adding or editing an example recompiles
nothing.

**An error example must be rejected by CHECK too.** Run the newest CHECK on
every new error example. If CHECK accepts it, the example claims a rule
stricter than CHECK, which needs the maintainer's ruling: propose the rule with
its reason, and once it is ruled, record it under `[[stricter]]` in
`spec/check-divergences.toml` (example and reason). Otherwise rewrite the
example so CHECK rejects it too, or drop the stricter claim. `just
examples-check` fails on an unruled stricter example that is not in
`spec/check-stricter-baseline.txt`, and that list is never added to.

**Write the failing case first.** A new example should fail before the rule
exists; that is what proves the file actually triggers it.

**A brand-new code is bootstrapped before its consumers compile.** Add the
registry entry, spec and rule, then run `just regen`. Its source-only bootstrap
produces the `ErrorCode` and `DiagnosticKind` sources without linking the model,
so a rule may already reference the new variant. Cargo then rebuilds the runtime
consumers before observing behavior. `just spec-gen` also includes this bootstrap
dependency; `just model-sources-gen` is the narrower recovery command for missing
or broken generated model sources. Neither repairs a bug in the generator itself.

## Regenerating

### Mutation candidates are not golden tests

For source-bound main-tier terminator deletions, use:

```bash
just spec-mutation-candidates corpus/reference/content/terminators-standard.cha
```

This runtime command admits one seed only after diagnostic-free parsing and
alignment-aware validation, including rules about its actual transcript stem.
Warnings also refuse admission. Add `--strict-linkers` to select the optional
cross-utterance rules; admission does not claim validity under unselected rules.
It produces one candidate per present typed main-tier terminator, verifies that
the model's span matches the complete token, and preserves all other bytes.
Missing optional terminators produce no candidate. It never rewrites the model
or guesses a token from line endings.

Output is JSON on stdout, containing the exact seed, transcript identity,
selected linker policy, and each candidate's deleted byte range, removed text,
and resulting CHAT. Every candidate is explicitly unreviewed, with no expected
diagnostic. No output files are created by the command. Seed or span rejection
occurs before candidate output; stdout I/O can still fail partway through a
write. Retain the seed record when saving candidates so provenance does not
depend on an input path continuing to hold the same bytes.

The API lives in `spec-runtime-tools::mutation`, where live parser/model
dependencies belong. `AdmittedSeed` privately owns its model and borrows its
immutable source; candidates can only be constructed from that model's checked
spans. This is AST-source association, not an assertion that the generated CST
API has already migrated every mutation family. Only terminator deletion is
implemented here; the legacy mutators below are not migrated.

`just spec-perturb` produces **unreviewed candidates**, not diagnostic oracles.
Its JSON records have `assessment: "unreviewed"` and no `expected_error` field.
The removed diagnostic table had drifted from canonical rules; a mutation's
name cannot establish which diagnostics a particular input should produce.

The legacy text mutators do not admit a valid seed through the parser/model.
They can affect continuation lines, normalize final newlines, select a speaker
code already declared by a seed, or introduce multiple defects. Do not use
their outputs directly as goldens or treat a syntax-error census as validity.
Before running them, review output-name collisions and the intended input scope.

Candidate output has an explicit planning phase: duplicate destinations
and existing output paths are refused before candidate writes begin. Execution
uses exclusive file creation as well, so a file created after preflight cannot
be overwritten. This protects output, not seed validity. A mid-run I/O failure
may leave earlier newly created candidates; preserve and review them rather
than assuming the batch was atomic or automatically deleting them. The legacy
`--mine` summary path is separate and is not covered by this candidate contract.

For promotion, retain the valid control, describe the precise mutation and its
source relationship, justify a claim from the specification or a recorded
ruling, then add the reviewed example file and its claim row to the rule's
`spec/rules/<CODE>/` directory. Review observations separately from expectations. A changed
parser output is evidence to adjudicate, not permission to rewrite the claim.

### Generate owned artifacts

One command, from anywhere in the checkout:

```bash
just spec-gen      # rewrite every generated artifact from the specs
just spec-check    # or ask whether the committed copies are current
```

It first generates model sources without linking the model, then builds the
runtime generator against those sources. The runtime writer refuses stale bootstrap inputs rather than rewriting
source code already compiled into its process. The generated artifact
table included in the
[spec-system chapter](../architecture/spec-system.md) is the live list. There is nothing to choose and no path to type:
every destination is a constant in `spec/tools/src/artifacts.rs`, so a
generator cannot be aimed at the wrong tree.

`just spec-check` writes nothing and is exactly what the
`every_generated_artifact_is_current` check runs. Success establishes artifact
currency, not that behavioral tests or the complete publication gate pass.

The published error-reference pages under `docs/errors/` are part of
`spec-gen` like every other artifact, and `spec-check` gates them.

Never hand-edit generated artifacts. A whole-directory owner retains unchanged
files and prunes obsolete ones through `GeneratedDir`; it does not wipe the
directory on every run. Admission requires the `.generated-output-dir` marker
and refuses conflicting human ownership and linked entries. Keep authored
examples outside generated destinations.

## Verifying

```bash
just spec-status                                  # the derived summary
just examples                                     # every example's claim, both parsers
cargo test --manifest-path spec/Cargo.toml --workspace   # every spec-side gate
just test                                         # the main workspace
```

If your change touched the grammar, follow the full
[Grammar Workflow](grammar-workflow.md) as well: a
`grammar.js` edit needs `just grammar-gen` before any parser behaviour can be
trusted.

## Updating a registry

Two closed vocabularies live under `spec/`, each generating every site that
names it. Neither is edited anywhere but its registry.

```bash
just symbols-gen        # spec/symbols/symbol_registry.json
just form-markers-gen   # spec/form_markers/form_marker_registry.json
```

```mermaid
flowchart TD
    registry["Edit the registry JSON"]
    gen["Run its generator<br/>(loading validates; there is no separate check step)"]
    fmt["Generator runs rustfmt on Rust output"]
    gate["Drift gate compares committed output<br/>against what the generator produces"]

    registry --> gen --> fmt --> gate
```

The generators format their own Rust output deliberately: otherwise `just fmt`
and the generator each rewrite the same bytes and the drift gate fails forever,
with both sides correct.

Each registry's README covers its authorities and the follow-ups its generator
cannot do:
[`spec/symbols/README.md`](https://github.com/TalkBank/chatter/blob/main/spec/symbols/README.md),
[`spec/form_markers/README.md`](https://github.com/TalkBank/chatter/blob/main/spec/form_markers/README.md).

## Common mistakes

- **Editing generated files.** Change the spec or the registry, then regenerate.
- **Choosing a claim merely to match observed output.** `claim` is required,
  but each claim needs a rule or reviewed ruling. If the intended claim fails,
  investigate the implementation or fixture; do not relabel it `legal` or
  `subsumed_by` just to make it pass.
- **Flipping `status` to `implemented` without regenerating.** The `ErrorCode`
  enum and the published pages are generated from the registry, so they keep
  the old status until `just spec-gen` runs.
- **Regenerating reflexively.** Regeneration is for artifacts that genuinely
  changed, not a substitute for deciding what the change needs.
