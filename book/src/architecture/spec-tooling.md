# Spec Tooling

**Status:** Current
**Last modified:** {{git-dates:page}}

What the generator crates ARE. For the spec system's contract, which is what
you need to write or change a spec, read
[Spec System](spec-system.md); for the procedure,
[Spec Workflow](../contributing/spec-workflow.md). This page covers only the
tooling and routes authoring and execution details to those owners.

## Three crates, one workspace

The three spec crates are members of the root Cargo workspace, sharing its
one lockfile and lint table. Direct Cargo commands run from the repository root
and select a spec crate by package name (`-p generators`,
`-p spec-runtime-tools`, `-p talkbank-spec-vocabulary`); the maintained `just`
recipes already do that.

| Crate | Owns | Dependency boundary |
|---|---|---|
| `spec/vocabulary` | shared spec and registry schemas | Model-independent by default; `model-runtime` enables the typed rule-selection adapter |
| `spec/tools` (`generators`) | reading specs and emitting artifacts, including grammar CST extraction | Tree-sitter and the CHAT grammar; its package-selected build does not link the production model or parser |
| `spec/runtime-tools` | live model conversion, diagnostic observation and runtime validation | Yes, including `talkbank-parser` and `talkbank-model` |

The split separates live diagnostic observation from model-independent rendering.
`spec/tools` reads markdown and JSON and produces
tests, fixtures, docs and generated Rust. It also parses wrapped CHAT examples
with Tree-sitter to extract CSTs. Work needing the production typed model or
diagnostics (verifying a spec example emits its codes, for example) lives in
`spec/runtime-tools`. Grammar parsing and semantic validation are distinct.

The artifact registry is split along the same line, and for the same reason:
`generators::artifacts::BOOTSTRAP_ARTIFACTS` owns the generated `ErrorCode` and
`DiagnosticKind` sources. `just model-sources-gen` selects only `generators`,
without the vocabulary's model feature, and writes these before runtime
consumers compile. Selecting all workspace packages would unify features and
defeat that build boundary.

The remaining `ARTIFACTS` are the tree-sitter corpus, the construct example
table and the published error documentation. `just spec-gen` first
bootstraps, then Cargo builds the runtime writer. That writer refuses stale
bootstrap sources before writing anything; it writes the spec artifacts and
the book table, never the model sources already compiled into itself. Direct invocation of an
old executable is not a substitute for the recipe's rebuild boundary.
The table included in [the spec-system chapter](spec-system.md) describes all
registered artifacts, including the separately executed bootstrap stage.

`just regen` also orders symbols before grammar generation, form-marker and
model sources before compiled consumers, and traversal/node types before schema
and runtime tooling. Its dependencies execute once per invocation. Artifact
currency alone does not establish independent-machine bootstrap or semantics.

## Layout of `spec/tools`

```text
src/
  bin/          one binary per generator
  spec/         markdown spec loaders (constructs, errors)
  output/       formatters (tree-sitter corpus, Rust tests, docs)
  form_markers/ the form-marker registry: typed model, renderers, drift gate
  generated/    generated symbol sets (never edited by hand)
templates/      literal templates wrapping fragments into whole CHAT files
```

## Determinism, and what enforces it

Generation is expected to be idempotent for unchanged inputs and toolchain.
The following mechanisms support that requirement; they do not establish
correct dependency ordering or semantic correctness by themselves.

- **Rust renderers use the shared formatting helper**, which runs `rustfmt`.
  Otherwise `just fmt` and the generator each rewrite the same bytes forever,
  both correct. Toolchain changes can affect the rendered bytes.
- **Drift checks compare registered artifacts against what the generators
  produce**, calling the real generators rather than a second description of
  their output. See [Spec System](spec-system.md) for the full list.

## Artifact publication

The artifact writer compares the rendered bytes with the files on disk
before changing the destination. An exclusive owner inventories its tree
once and derives obsolete paths from that inventory. A shared-directory
owner inspects only its current generated names. Update tracked obsolete
shared files in the same change as the producer that removes them. The writer uses observed directory entries to
detect when a requested name resolves to a different spelling on disk.
An obstructed path or a conflicting spelling must be resolved before the
artifact can be published.

The form-marker generator renders its Rust, re2c, and book sites together
before sending the named paths to the same writer. The currency check
compares the output of that rendering. The command reports paths as written
or unchanged after the publication succeeds.

```mermaid
flowchart TD
    expected[Rendered artifact files] --> prepare[Observe destination names and compare bytes]
    markers[Form-marker registry] --> sites[Render all three form-marker sites]
    sites --> prepare
    sites --> currency[Compare with committed bytes]
    ownership[Directory ownership] --> prepare
    prepare -->|Refused| stop[Report the obstructing path]
    prepare -->|Ready| plan[PublicationPlan holds changed files]
    ownership -->|Exclusive directory| inventory[Bind the obsolete paths to its directory claim]
    inventory --> plan
    plan --> stage[Write and sync a temporary sibling for each changed file]
    stage -->|Complete| ready[StagedWrite holds the complete file and destination]
    ready --> install[Install the complete file atomically]
    stage -->|Fails| retry[Keep prior destination bytes and obsolete files]
    install -->|Fails| retry
    install -->|All files installed| published[PublishedArtifact completes the write]
    published -->|Exclusive inventory admitted| retire[Remove obsolete files]
    published -->|Shared directory| done[Return the installed-file count]
```

Byte-identical files keep their modification times. A failed write or
installation keeps the prior bytes at that destination and discards the
temporary sibling. Creating a new file refuses to overwrite an entry that
appeared after preparation. Replacing an existing file changes its directory
entry and preserves its Unix permission bits. A hard link to the old file
keeps the old contents.

Atomicity applies to each file. Earlier successful installations can remain
after a later failure, and obsolete files stay until every current file has
been installed or observed unchanged. After resolving the reported path or
I/O error, rerun `just spec-gen`. It uses the bytes now on disk.

### Symbol and tier-label generators

`just symbols-gen` runs the Node generators before the grammar and Rust
consumers build. Each invocation finishes its entire rendering before
inspecting destinations. The Phon tier-label generator, for example,
prepares its grammar and model files together. The same observed output
set serves read-only drift checks and publication.

```mermaid
flowchart TD
    inputs[Symbol registry or tier labels] --> rendered[Complete rendered output set]
    rendered --> observed[Observe paths and compare expected bytes]
    observed -->|Check| drift[Report current and stale paths]
    observed -->|Publish changed files| stage[Synchronize a temporary sibling]
    stage -->|Complete| install[Install the file atomically]
    stage -->|Failure| retained[Keep the prior file]
    install -->|Failure| retained
```

If a destination is obstructed, that generator refuses before writing any
of its files. If installation fails after earlier files succeeded, those
files can remain. Resolve the reported error and rerun `just symbols-gen`.
