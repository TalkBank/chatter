# Documentation Architecture

**Status:** Current
**Last modified:** {{git-dates:page}}

## Principle: Centralized Book + Subsystem Satellites

User-facing and contributor-facing prose lives in **mdBook**
(`book/`). The repo-level `docs/` directory holds operator-facing
material (release contract, versioning, code-signing, platform
support, validation feature flags). The checked-in error-reference tree under
`docs/errors/` is generated from the rule pages under `spec/rules/`; edit those
and regenerate, not the rendered pages. It complements the book, rather than supplying a
second handwritten user guide. Subsystem-specific working docs stay in place
only when tightly coupled to files in that directory.

```mermaid
flowchart TD
    main["book/ (the unified Chatter mdBook)<br/>Surfaces: chatter, chat-format, architecture, contributing<br/>Audiences: users, integrators, contributors"]
    spec["spec/docs/<br/>Spec authoring guides"]
    errors["docs/errors/<br/>Checked-in generated error reference"]
    api["cargo doc<br/>Rust API docs (auto-generated)"]

    main -->|"links to"| spec
    main -->|"links to"| errors
    main -.->|"complements"| api
```

## Where Documentation Goes

| Content type | Location | Examples |
|---|---|---|
| User guides, CHAT format reference | `book/src/chatter/user-guide/`, `book/src/chat-format/` | CLI usage, validation errors |
| Architecture and design | `book/src/architecture/` | Parsing, data model, concurrency, memory |
| Contributor workflows | `book/src/contributing/` | Grammar workflow, testing, coding standards |
| Integrator contracts | `book/src/chatter/integrating/` | JSON schema, diagnostic contract |
| Technical reference and audits | `book/src/` (Technical Reference section) | Parity audits, UTF-8 audit, risk register |
| Spec authoring guides | `spec/docs/` | Diagnostic taxonomy, curation workflow |
| Generated error docs | `docs/errors/` | Registry artifact, written by `just spec-gen` and gated by `just spec-check`; source of truth stays in `spec/rules/` |
| Historical/archived docs | project archive | Old audits, superseded proposals |
| AI assistant context | `AGENTS.md` files (per repo/subdir) | Not documentation for humans |

## Rules

1. **One canonical page per topic.** No duplicate coverage across locations.
2. **No crate-level `docs/` directories.** Architectural explanations go in the book.
   Crate API docs come from `///` doc comments via `cargo doc`.
3. **Satellites stay only when the audience is editing files in that directory.**
   Spec authors need `WRITING_ERROR_SPECS.md` next to their specs. Everyone else
   reads the book.
4. **Generated docs are build artifacts.** Never hand-edit `docs/errors/`;
   `just spec-check` reports a hand-written file there as `extra` and fails.
   Regenerate with `just spec-gen`.
5. **Historical docs go to project archive.** Don't keep old audit logs,
   investigation notes, or superseded proposals in the public repo.

## Publication dates and content review

`SUMMARY.md` uses an HTML `<a href="…">Git history</a>` link to its own
history; mdBook would interpret a Markdown link there as a chapter entry.

`Last modified` is publication metadata, not a certificate of content review.
Book chapters use `**Last modified:** {{git-dates:page}}`; the configured
Git-date preprocessor renders the date and commit from that chapter's history.
Documents outside the rendered book, including `SUMMARY.md`, use a header
linked to their own Git history, for example
`**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/CONTRIBUTING.md)`.
Both forms follow ordinary edits and content-preserving squashes without a
manual date sweep. Content review remains part of change review.

The date check admits the metadata header itself. A placeholder mentioned in
the body, a non-book rendering placeholder, or a history link to another file
does not exempt a document. Handwritten dates remain supported and checked
against actual and prospective commit dates; update them from real `date`
output when editing. Existing known-stale handwritten dates remain in the
ratchet until their pages are reviewed and corrected.

The Git-date preprocessor admits the current mdBook 0.5 tagged `items`
protocol once. Source-bearing chapters retain their exact content and source
path; drafts remain untouched while their children are still traversed.
Separators and part titles are explicit protocol alternatives. Obsolete
`sections` payloads are refused, and arbitrary dictionaries with similarly named
fields cannot masquerade as chapters.

Rendered-date verification reads visible text from actual HTML footers and
checks each label, date and short hash together. Finding a hash elsewhere on the
page is insufficient: swapped page/book hashes must fail even when both hashes
appear. Pure renderer/placeholder policy uses admitted commit values without Git
fixtures; native history, shallow-clone, command-cwd and rendered-file contracts
remain real adapter checks.

## One unified book

There is one mdBook for this repo at `book/`,
titled "Chatter, TalkBank CHAT Toolchain", organized by audience-first sections
under `book/src/`:

| Section | Audience | Content |
|---|---|---|
| `book/src/chatter/` | chatter CLI users + integrators | CLI reference, library usage, JSON contracts |
| `book/src/chat-format/` | All users + integrators | CHAT format reference (headers, tiers, symbols) |
| `book/src/architecture/` | All devs | Cross-surface architecture, parser/grammar/data-model design |
| `book/src/contributing/` | Contributors | Setup, testing, coding standards, dev checks |

One `book.toml` and one `SUMMARY.md` for the whole tree. Cross-section
links resolve as ordinary in-book paths.

### Search granularity and tool warnings

Book search splits at H1/H2. Deeper headings and body text remain searchable
inside their enclosing section. This reduces duplicated search documents while
retaining chapter content. Qualify index size and representative browser queries
after changes to this setting.

The pinned Mermaid 0.17.1 lockfile selects mdBook's 0.5.0 preprocessor library.
Its exact-version comparison warns under the pinned mdBook 0.5.4 runtime.
Retain that upstream warning until a released fix is qualified, and verify real
diagram rendering separately. [Upstream lockfile](https://docs.rs/crate/mdbook-mermaid/0.17.1/source/Cargo.lock)

## Diagram Authoring Rules (canonical)

**Architecture and design documentation MUST include Mermaid
diagrams.** GitHub renders Mermaid natively; all mdBook builds have
`mdbook-mermaid` enabled.

### Diagram runtime and theme ownership

`book/mermaid-init.js` reads mdBook's active CSS theme from the document root
and initializes Mermaid with one immutable `DiagramTheme` (`default` or `dark`).
A `MutationObserver` watches only root-class changes. A sidebar change or a
change between themes of the same polarity keeps the existing diagrams; a
light/dark transition reloads the page to render with the new mode. The
initializer does not bind to theme-menu element IDs.

The rendering mode belongs to the current page generation. Reloading creates
new mode evidence; changing a flag without rendering would leave colors and
state inconsistent. Verify both light and dark transitions, same-polarity theme
changes, actual diagram readability and browser errors. A book/link build alone
does not execute this lifecycle.

```mermaid
stateDiagram-v2
    state "Rendered page with captured DiagramTheme" as Page
    state "Reloading page" as Reload
    [*] --> Page: Initialize with diagramTheme()
    Page --> Page: Same mode after root class changes
    Page --> Reload: diagramTheme() differs
    Reload --> Page: Initialize a new page generation
```

The owner is `book/mermaid-init.js`; mdBook owns setting and persisting the CSS
theme. Rendering does not change command behavior or CLIARE output contracts.

#### When to Create a Diagram

Add a diagram when documenting:
- Data flow pipelines (how data transforms through stages)
- Architecture boundaries (what owns what, who calls whom)
- State machines and lifecycles (valid transitions, terminal
  states)
- Decision trees (option routing, fallback paths)
- Type relationships (trait hierarchies, enum variants, ownership)
- Protocols (request/response sequences, IPC message flows)

**If a page describes a pipeline, boundary, or decision flow in
prose without a diagram, the page is incomplete.**

#### Diagram Type Selection

| Situation | Use | Not |
|-----------|-----|-----|
| Data flows through stages | `flowchart TD` or `flowchart LR` | `sequenceDiagram` (no named participants) |
| Request/response between components | `sequenceDiagram` | `flowchart` (hides back-and-forth) |
| Type hierarchies, trait impls | `classDiagram` | `flowchart` (wrong semantics) |
| State transitions, lifecycles | `stateDiagram-v2` | `flowchart` (no state semantics) |
| Decision trees, option routing | `flowchart TD` with diamond nodes | Text lists (hard to follow branches) |

#### The Seven Diagram Rules

These rules exist because a successor who has never met the team
will read these diagrams to understand the system. Every rule
directly addresses a documented failure mode that produces
misleading diagrams.

1. **Name every resource.** Every node must have a specific name
   AND its type/role. Not `"Cache"`, use
   `"SQLite cache\n(talkbank-cache crate)"`. A reader must be able
   to grep the codebase for the node label and find it.
2. **One concept per diagram.** Each diagram tells one coherent
   story. When in doubt, split.
3. **No conveyor belts for interactive flows.** If two components
   exchange messages (request/response, IPC, HTTP), use
   `sequenceDiagram`. Reserve `flowchart` for genuinely
   one-directional data pipelines.
4. **Show real decision points.** Decision diamonds must use real
   function names, flag names, and condition expressions, not
   `"check condition"`.
5. **Include error and fallback paths.** Every decision node must
   show what happens on failure. Mark optional paths with dashed
   lines (`-.->`).
6. **Anchor to source locations.** Architecture diagram nodes
   should include the crate, module, or file path in the label or
   in prose immediately below.
7. **Never generate diagrams from source code without
   verification.** Read the actual source files for every entity
   in the diagram; verify every node corresponds to a real module,
   function, or type; if you cannot verify a connection, omit it,
   gaps are better than lies.

#### Formatting Standards

- **Node labels:** `["Name\n(role or path)"]` for multi-line
- **Decision nodes:** `{"condition?\ndetail"}` diamond syntax
- **Edge labels:** `-->|"label"| target` for all non-trivial edges
- **Colors/styles:** Do not use custom colors. Default Mermaid
  themes ensure consistent rendering across GitHub and mdBook
- **Size limit:** Keep diagrams under about 30 nodes. If larger,
  split into focused diagrams.
- **Angle bracket escaping:** Raw angle brackets in Mermaid labels
  (`Arc<str>`, `Cow<str>`, `&str`) trigger mdBook "unclosed HTML
  tag" warnings. Escape as `&lt;str&gt;` inside labels.

#### Placement

- Place each diagram **inline**, immediately after the prose
  paragraph that introduces the concept it illustrates.
- Every diagram must have a prose introduction explaining what it
  shows and why the reader should care.
