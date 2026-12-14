# Grammar Workflow

**Status:** Current
**Last modified:** {{git-dates:page}}

The tree-sitter grammar at `grammar/grammar.js` defines Chatter's executable
syntax, including shapes retained for recovery and diagnosis. The grammar
alone does not establish CHAT semantic validity. Changes require review of
both generated structure and the model's validation contracts.

Use `just regen` for the consolidated source-generation batch required by the
repository workflow, then run the relevant verification. The diagram is an
overview of dependencies and review, not a second command scheduler or an
automatic commit gate. The `justfile` owns the exact regeneration order.

```mermaid
flowchart TD
    edit(["Edit grammar/grammar.js"])
    regen["just regen<br/>parser, traversal + metadata bridge,<br/>registries, conformance, specs and audits"]
    review["Review generated changes<br/>and adjudicate observations"]
    checks["Affected grammar, parser, equivalence<br/>and roundtrip contracts"]
    checkpoint(["Reviewed local commit<br/>Publication remains separate"])

    edit --> regen --> review --> checks --> checkpoint
```

## Step-by-Step Procedure

### 1. Edit the Grammar

Modify `grammar.js` in the `grammar/` directory. Key design principles:

- Explicit whitespace (no `extras`)
- Precedence annotations to resolve ambiguities
- Named rules for all semantically meaningful nodes
- Distinct child kinds for repeated separators and optional suffix roles
- Optional ID fields grouped with their own trailing padding, preserving one field per slot

The [deterministic child-position design](../architecture/grammar.md#deterministic-child-positions)
explains the source-language argument and role aliases. Review source-language
preservation, exact contract/traversal child-language agreement and native
model/diagnostic/writer behavior together. Each establishes a different fact.

### 2. Generate the Parser

```bash
TREE_SITTER_STOCK_CLI=/path/to/tree-sitter just grammar-gen
```

This produces `src/parser.c`, `src/grammar.json` and `src/node-types.json`.
Never edit these files by hand.

The producer is the upstream Tree-sitter CLI at the release the file
`tree-sitter-version` pins. `TREE_SITTER_STOCK_CLI` names its executable and
has no default: the producer is never chosen by `PATH` order. The recipe
admits the executable by what it reports about itself: its `--version` must
be the pinned release, and its `generate` must not offer
`--grammar-contract`, the option of the retired fork that earlier releases
of this repository generated with. `just grammar-generate-check`, part of the
gate, generates in staging and reports a stale file without rewriting it.

`tree-sitter test` does NOT detect a stale `parser.c`, so nothing downstream
can be trusted until this has run.

### Generator and native runtime identities

The generator CLI and native runtime are separate dependencies.
`tree-sitter-version` selects the CLI that produces the grammar artifacts; it
cannot change the library linked into Chatter. The workspace, spec crates
included, takes the `tree-sitter` runtime, and the `tree-sitter-language`
binding it requires, from crates.io at the version its one lockfile records;
it does not patch the registry or name a Git source. The `tree-sitter-cli` npm package in `grammar/package.json` is the
same upstream release and is one way to obtain the executable; the CI
grammar job installs that release by the number in `tree-sitter-version`.

Before running the CLI, `just grammar-gen` and `just grammar-generate-check`
compare `tree-sitter-version` with the locked npm CLI and require one
resolution each of `tree-sitter` and `tree-sitter-highlight` at that release
in `Cargo.lock`. The language binding has its own version. A matching
release number still requires the upstream executable check and generation
replay.

```mermaid
flowchart TD
    grammar["grammar/grammar.js<br/>Authored CHAT grammar"] --> producer["Upstream tree-sitter CLI<br/>TREE_SITTER_STOCK_CLI + tree-sitter-version"]
    locks["Cargo.lock runtime and highlight<br/>grammar/package-lock.json CLI"] --> admission{"Match tree-sitter-version?"}
    admission -->|Yes| producer
    admission -->|No| stop["Stop before generation"]
    producer --> parser["grammar/src/parser.c<br/>Generated parser tables"]
    producer --> files["grammar/src/grammar.json and node-types.json"]
    files --> tsgu["tree-sitter-grammar-utils<br/>TSGU_DIR + tsgu-revision"]
    tsgu --> views["generated_views.rs<br/>This grammar's kinds, rule tables and views"]
    tsgu --> vendored["vendor/tsgu-runtime and vendor/tsgu-kernel<br/>Source owners, walk and verified kernel"]
    manifests["Root and spec Cargo.toml<br/>Registry dependency + lockfiles"] --> runtime["Native tree-sitter runtime<br/>crates.io release"]
    parser --> consumer["talkbank-parser<br/>Handwritten consumers + generated interfaces"]
    views --> consumer
    vendored --> consumer
    runtime --> consumer
    tsgu --> replay["Replay views and vendor stamps in scratch"]
    replay --> exact["Check exact module bytes, stamps and vendored files"]
    views --> exact
    vendored --> exact
```

The source selectors are owned by `tree-sitter-version`, `tsgu-revision`, the
root `Cargo.toml` manifest, and its lockfile. The `justfile` owns
generation and source-admission recipes. Review all these identities together
when adopting a producer or runtime change. A native dependency pin does not
establish Wasm qualification, behavior on every platform, universal parse
termination, or crates.io publication readiness; those are separate
validation and distribution questions.

`UpstreamCli` is the admitted executable; only it can generate.
`CompleteGrammarOutput` inventories the stage once, requires the three
mandatory artifacts, and retains their source and destination paths. The
publication plan checks every destination and compares exact bytes before
installing anything. Check mode reports differences from that plan and
leaves published files alone.

```mermaid
flowchart TD
    produced[Successful upstream Tree-sitter run] --> complete[Admit complete staged artifacts]
    complete --> observed[Observe all destinations and compare bytes]
    observed -->|Check| report[Report stale files]
    observed -->|Publish| sync[Synchronize every changed file]
    observed -->|Path blocked| retain[Keep published files]
    sync -->|Failure| retain
    sync -->|All synchronized| install[Install changed files atomically one at a time]
```

A blocked destination or a synchronization failure keeps all published
files in place. If a later installation fails, earlier installs may remain.
Resolve the reported path or error and rerun `just grammar-gen`.

### 3. Regenerate the Typed Traversal

The parser has one generated Rust module, `generated_views.rs`. It states
this grammar only: its catalogue of node kinds, one checked table and one
view per rule, and an alias per kind. Everything that is the same for every
grammar (the source owners, the walk, the edit arithmetic and the verified
placement kernel) is two crates the producer vendors into `vendor/`:
`tsgu-runtime` and `tsgu-kernel`. `talkbank-parser` depends on
`tsgu-runtime` by path, the module re-exports it whole, and both vendored
crates are excluded from the workspace: never run Cargo inside them.

```sh
TSGU_DIR=/path/to/tree-sitter-grammar-utils just traversal-gen
```

`TSGU_DIR` names a clean producer checkout at the full commit in
`tsgu-revision`; it has no default. The recipe:

1. builds the producer's command line tool with Cargo's lockfile and runs the
   executable Cargo reports (the tool records the commit it was built from,
   and only from a clean checkout);
2. vendors the two runtime crates from that commit
   (`vendor-runtime <dir> --producer <checkout>`), each with a
   `TSGU-VENDORED.toml` stamp listing every file's Git blob id;
3. writes the module from `grammar/src/grammar.json` and
   `grammar/src/node-types.json` into a temporary file beside the
   destination (`views --stock-files`), and replaces the module atomically
   only if those two files did not change meanwhile;
4. verifies that both vendored crates and the module are of one producer
   commit and that no vendored file differs from its stamp
   (`vendor-runtime <dir> --verify --module <module>`).

The module retains the generator's bytes, and `lib.rs` exempts it from
`rustfmt`. `just traversal-verify` replays the views and vendor stamps in a
temporary directory. It compares their bytes with the committed artifacts,
then checks the actual vendored files against the verified stamps. This
catches changes to a generated body that leave its producer stamp intact or
changes to vendor files accompanied by a rewritten stamp. It is one of the
three local-only checks in `just check-local-only`, which a branch push
requires. Hosted CI builds from the committed artifacts.

The recipe uses `views --stock-files` on the committed files
`just grammar-gen` wrote, so the consumer and the generator use the same
grammar inputs. The producer's `views --stock <grammar>` form runs upstream
Tree-sitter separately with its output in a scratch directory.

Regeneration and the gate's verify step need the producer tool, which is not
yet public; building Chatter needs only this repository and crates.io.

For a grammar change, run `just grammar-gen` before `just traversal-gen`. For a
generator-only change, update `tsgu-revision` and regenerate against the same
grammar files. Adapt handwritten readers when the generated API changes. Fix
generated code in TSGU and regenerate from its reviewed commit.

The usual producer is TSGU's current `main`. Before preparing a release
candidate, run `just check-tsgu-current` to compare the pin with the selected
checkout's `origin/main`. A maintainer can select a qualified local candidate
by exact commit. Contributors currently need a maintainer-provided checkout
to regenerate.

The integration suite checks, without the producer tool, that the module and
both vendored stamps name the commit in `tsgu-revision`, then compares
generated placement with native CSTs from Chatter's authored reference
corpus. Every parser also compares the linked language's node kinds with the
module's catalogue when it is created, so a module of another grammar cannot
parse at all. The example specification separately checks accepted models,
validation and serialization for both parsers.

### Deterministic rule bodies

A deterministic rule body admits at most one position for the next child
kind. Chatter gives between-item separators distinct CST kinds for the
grouped `%pho`/`%mod` and `%sin` rules and the `%wor` and `%mor` item lists. Each alias
uses the original token expression. `%wor` has a list introduced by its first
item, a terminator by itself, or no content. A named
`trailing_compound_markers` wrapper separates a word-final run of `+` from a
compound join. The lowering still passes the individual located markers to
the shared word model. The trailing run always leaves an empty compound
part. The authored E233 example exercises its refusal, and the valid
reference corpus census flags any occurrence of that CST kind.

```mermaid
flowchart LR
    grammar["CHAT grammar with distinct child roles"] --> stock["Stock grammar and node-type documents"]
    grammar --> parser["Native Tree-sitter parser"]
    parser --> source["Immutable tree and producing source"]
    source --> views["Source-owned deterministic views"]
    stock --> views
    views --> positions["One native walk yields placed children and checked text"]
    positions --> dispatch["Document, utterance, and word lowering"]
    positions --> body["Typed header and dependent-tier lowering"]
    positions --> selected["Selected singleton carries a child or native MISSING"]
    selected --> dispatch
    selected --> body
    dispatch --> model["Shared CHAT model"]
    body --> model
    source --> error["Admitted native ERROR"]
    error --> recovered["Recovered document view"]
    stock --> recovered
    recovered --> dispatch
    lexer["re2c lexer and parser"] --> model
```

Each placed child carries its checked source slice. The named body selectors
use placements from that walk, and the concrete wrappers and grammar supertypes
classify a selected slice without looking it up again. A selected singleton
alternative carries a `SourceSelectedMember` with a present child or a native
`MISSING` child. The enclosing choice represents an unselected alternative.
Ordinary named fields still use `SourceMember` when an accessor may find no
child at its position. Document, utterance,
main-tier, word, annotation, header and dependent-tier lowering all use these
views. Chatter retains domain-level admission for clean values such as
nonempty phonology groups and a timing bullet attached to an observed word.

A normal document uses its rule view even when it contains a recovered child.
An actual native ERROR occupying the document position enters through
`ErrorSource` and is the only input to `full_document::RecoveredView`. The outer
source-file walk retains siblings of that node. Chatter lowers both document
views through the same policy and reports native recovery where it owns the
finding. See [Parsing](../architecture/parsing.md#source-bound-deterministic-views).

The authored examples and reference journeys check the models produced
by both parsers through validation and serialization. A native agreement
probe checks that the view tables can place the children of the Tree-sitter
tree. The agreement probe observes placement. The authored journeys observe the
result after Chatter has lowered and validated the model.

### 4. Run Grammar Tests

```bash
(cd grammar && tree-sitter test)
```

Every test under `grammar/test/corpus/` must pass. Tests live there
and are partially auto-generated from specs (primarily via
`just spec-gen`).

### 5. Run Parser Tests

```bash
cargo test -p talkbank-parser
```

This exercises the parser package's selected test targets. It does not prove
that every possible CST shape or recovery state is handled correctly.

### 6. Run Parser Equivalence

```bash
cargo test -p talkbank-parser-re2c --test integration equivalence_reference_corpus
```

The selected test compares the backends over the checked-in reference corpus.
Confirm the named test actually runs and review its reported failures. A finite
corpus comparison is not full grammar or error-recovery equivalence.

### 7. Regenerate Spec Tests

If the grammar change affects any spec examples:

```bash
just spec-gen      # every artifact derived from spec/
just spec-check    # or: is the committed copy current?
```

This regenerates tree-sitter corpus tests and other generated outputs that
still depend on the spec pipeline.

Do this when the grammar change actually affects generated artifacts.

### 8. Run the example specification

`just examples` validates every example under `spec/rules/`, `spec/notation/`
and `spec/gallery/` with both parsers and judges each against its page's
claim. A grammar change that moves what an example reports fails here, and
each failure is adjudicated: INTENDED (the behaviour change was the point;
revise the claim, with its reason, in the same change) or UNINTENDED (a
regression; fix the code, never the claim). A construct the suite does not
exercise is a missing spec example, and adding one is part of the change, not
a follow-up.

## The reference corpus is a regression signal, NOT a validity authority

`corpus/reference/` must stay green, but it is not "the ultimate arbiter of
correctness", and a single failure is not a reason to revert immediately:
acting on that would entrench bad data.

The corpus is SYNTHESIZED. When a change makes it reject a file, adjudicate the
FILE against the real authorities (`spec/`, the grammar, and real corpus data)
and fix the data, or move it to `spec/rules/` as an invalid example if the
construct is genuinely invalid. Weakening the parser to keep a reference file green is the one
response that is always wrong. The roundtrip gate stays green either way.

## Common Patterns

### Adding a New Token

1. Define the token in `grammar.js`
2. Regenerate the typed traversal and add exhaustive handling of its associated
   carriers in the Rust tier parser; do not add a parallel raw kind walker
3. Add a spec construct example
4. Run the relevant generation and verification steps

For small, isolated syntax additions, the grammar workflow should stay local:

- one grammar change
- one grammar corpus example
- one full-file fixture if needed

### Changing a Rule

1. Modify the rule in `grammar.js`
2. `just grammar-gen` (with `TREE_SITTER_STOCK_CLI`), then `just grammar-test`
3. Update Rust parser if CST node structure changed
4. Update spec examples if the expected CST changed
5. Run the current local verification sweep from `contributing/dev-checks.md`
