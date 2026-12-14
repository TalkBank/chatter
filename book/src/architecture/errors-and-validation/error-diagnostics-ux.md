# Error Diagnostics UX Standard

**Status:** Current
**Last modified:** {{git-dates:page}}

Workspace-wide standard for diagnostic shape, severity, recovery
behavior, span correctness, and integrator output formats. Applies
to the [CHAT-core error system](chat-core-errors.md). External application
errors belong to their owning projects; this page does not define their schema.

## Objective

Make diagnostics precise, explainable, and actionable for both
developers and non-technical editors, while keeping machine
readability for downstream tools.

## Open concerns

- Message quality across the error catalog is not yet governed by
  one central style standard. Different error codes were authored at
  different times and converge unevenly on the message-quality
  guidance below.

## Core evidence and output contracts

`ParseError` is the core evidence type. It carries a typed code, severity,
source location, secondary labels, message, optional suggestion and
optional help URL, and no source text. See the [core types](chat-core-errors.md#core-types)
for the actual fields; there is no core `Info` severity or `category` field.

Original source evidence and checked display context are distinct types.
A `ParseError` renders through miette without a snippet. A snippet exists
only once `SourceDiagnostic` attaches the file's source and
`SourceDiagnostic::named` attaches the file's name (a `SourceName`, one per
file); the resulting `NamedDiagnostic` is the only type miette renders with
a source window, so every snippet says which file it shows. Snippet
line-offset overflow is a rendering error, not a wrapped or fabricated line
number.

Consumer projections are not identical serializations of `ParseError`:
CLI NDJSON, audit records and LSP diagnostics have their own shapes and
coordinate conventions. The [diagnostic contract](../../chatter/integrating/diagnostic-contract.md)
owns the CLI wire format and source-presentation boundary.

### Source-owned diagnostic windows

`SourceIndex` retains the immutable source and its physical line map: each
line's start and content end (terminator excluded), computed by the one line
splitter, `PhysicalLines`. Its `line` and `line_containing` return
`PhysicalLine`s borrowing that same source, so a line's extent always comes
from the producing source. A caller cannot supply an unrelated length for a
line-end calculation. The former `LineMap::line_end(line, source_len)` API is
removed. The LSP's protocol positions use this same index
(`LineIndex` wraps `SourceIndex`); there is no second line table.

Display admission checks the primary range, then checks each secondary range
while accumulating the window bounds in the same pass. The greatest referenced
byte determines the last line through one index lookup. Zero-width labels use
their actual position, including EOF. Nonempty ranges use their last included
byte. This preserves labels ending inside CRLF and avoids a binary line search
for every secondary label. Display conversion still walks the selected snippet
and projects each admitted label into its output coordinates.

```mermaid
flowchart TD
    source[Immutable source] --> index[SourceIndex and physical line map]
    ranges[Primary and secondary ranges] --> admission[Check ranges and accumulate extents]
    admission -->|accepted| bounds[First and last referenced bytes]
    admission -->|refused| unavailable[Explicit unavailable presentation]
    index --> lines[Borrowed PhysicalLine bounds]
    bounds --> lines
    lines --> window[Source-owned display window]
    window --> projection[Display text and projected labels]
    projection --> console[Move projection into console renderer]
    projection --> desktop[Produce text, ANSI and navigation evidence]
    console --> snippet[Miette reads the borrowed display window]
    desktop --> snippet
```

Range admission establishes bounds and UTF-8 boundaries. The producing parser
or editor snapshot remains responsible for diagnostic origin. The immutable
index prevents mutation of its source while borrowed line views remain live.
Miette borrows the admitted display window and its original line offset.
The console streams formatted text and the desktop receives both rendered
forms with the source projection needed for navigation.

### Positioned validation results

The validation worker gives the reported findings and the source it read
to one `SourceDiagnostics` owner. The first needed position builds a
line map. JSON output reads the absolute findings. Console, terminal UI
and desktop display reuse the retained source and map. The displayed
primary position comes from the wire observation when the range was
admitted against that same source. Raw diagnostics from a failed tool
attempt use the input that attempt retained.

```mermaid
flowchart LR
    source["Original source and completed findings"] --> index["Own source and build line map on demand"]
    index --> positioned["Absolute positioned findings"]
    positioned --> model["JSON and audit records"]
    positioned --> display["Admit labels and borrow display bounds"]
    index --> display
    display --> surface["Console, terminal UI and desktop"]
```

### Consuming output

Desktop and terminal rendering move each original finding into its
projection. Once rendering completes, the iterator transfers its producing
CHAT to the viewer. The audit route takes absolute findings from the same
status. A failed tool attempt carries its original findings and the source
it used. The authored example runner consumes that display path in one
pass to read the miette label ranges and record each finding's claimed line.

```mermaid
flowchart LR
    status["Completed status"] --> owner["Consume into an owned display result"]
    owner --> positioned["Transfer positioned findings and their index"]
    owner --> attempts["Transfer raw findings and their attempt source"]
    positioned --> display["Move each finding through display projection"]
    attempts --> display
    display --> desktop["Move producing CHAT into the viewer"]
    owner --> audit["Send one positioned batch per transcript with visible findings"]
    audit --> findings["Stream JSONL and count findings and files by code"]
    status --> run["Runner counts processed and failed files"]
    findings --> admission["Join flushed output to the run ending"]
    run --> admission
    admission --> summary["Audit summary when the run has totals"]
```

Discovery supplies each resolved transcript once. The audit writer can count
distinct files per code by recording the most recent diagnostic batch for
that code. It keeps one entry per code and streams each JSONL record directly.
The summary reads processed and failed file counts from the runner, including
files with no visible findings. Completion joins those totals to the flushed
writer. A stopped run with totals can show a partial summary, and an abort
before the runner tallies outcomes has no summary.

A terminal entry with only a tool or read failure has no displayed
transcript. Selecting a diagnostic borrows it and its producing text from the
same entry, which authorizes location resolution for Open in CLAN.

## Message Quality Standard

Each diagnostic must answer:

1. What failed.
2. Where it failed.
3. Why it likely failed.
4. What to do next.

Avoid internal jargon unless accompanied by user-facing explanation.

## Severity Policy

- `Error`: a CHAT finding blocks complete admission under the selected policy.
  It need not prevent recovery from producing a model. An internal failure
  determines neither validity nor invalidity of the input.
- `Warning`: a reportable finding that does not itself block admission;
  it does not prove that the rest of the content is valid or usable.

Severity must not be overloaded for tooling convenience. It is not chosen per
diagnostic at all: it is derived from the code's registry kind (an invalidity
or an internal failure is an error, every other kind a warning), so changing a
code's severity means changing its kind in `spec/codes/error-codes.toml`, and
a rule that needs both severities is two codes.

## Recovery Policy: Diagnostic-First, Not Sentinel-First

When parser recovery is required:

- do not invent semantic fallback values to keep type construction
  convenient,
- do not use empty strings or arbitrary enum defaults as recovered
  content.

Instead:

1. Report a diagnostic with expected/actual node context.
2. Preserve span information for tooling and UI.
3. Propagate partial/failure status explicitly.

Any synthetic placeholders that are unavoidable for internal
plumbing must be:

- non-semantic (not exposed as real model content),
- marked internal-only,
- excluded from serialized semantic content and never presented as real
  source evidence. Report the underlying internal failure honestly.

### Sentinel vs error-variant rule

If an unexpected condition changes semantic trust in parsed content:

- Represent that explicitly as an error-bearing state (enum variant,
  parse-taint flag, or explicit outcome type).
- Never represent it as `None` or a default payload that can be
  mistaken for valid content.

This applies both to parser outputs and to runtime metadata consumed
during validation.

### Diagnostic construction

Use shared constructors/helpers for common diagnostics to reduce
drift:

- span-only diagnostics (`code + span + message`),
- source-backed diagnostics (`code + span + source + offending +
  message`).

No constructor takes a severity; the code decides it.

Benefits: consistent location/context population, fewer ad-hoc
`ParseError::new(...)` call shapes, simpler migration to richer
miette rendering.

## Error Code Governance

- `spec/codes/error-codes.toml` owns identifiers, descriptions, diagnostic
  kinds, implementation status and retired numbers.
- `spec/rules/<CODE>/` owns examples and claims; a code can need multiple
  examples, including valid controls and interactions with other findings.
- Generated Rust definitions and error pages are outputs, not editing targets.
- Follow [Spec Workflow](../../contributing/spec-workflow.md) for regeneration
  and focused verification. Generated currency does not prove rule correctness.

## Span and Location Correctness

- Keep original document byte ranges distinct from snippet-relative display
  spans. Use the producing source snapshot, not a later reread.
- Source-location line/column metadata is one-based and currently counts
  bytes; LSP uses zero-based UTF-16 positions. Use the owning conversions.
- Reject invalid display ranges rather than clamping them or inventing a
  location. Missing context is an explicit presentation outcome, not a new
  validity verdict. Bounds checks alone cannot prove source identity.
- Review boundary tests for:
  - single-byte and multi-byte UTF-8 content,
  - embedded content offsets,
  - continuation lines and tabs.
  - zero-width EOF, unavailable context and invalid UTF-8 boundaries.

## Integrator Output Formats

- Human-readable CLI diagnostics.
- Machine-readable JSON diagnostics.
- LSP diagnostic mapping.

All consume core findings, but their wire representations differ. Do not
assume CLI NDJSON carries every core field or copy byte columns into LSP ranges.

## Review criteria

These are obligations for a diagnostic change, not a claim that every code
and consumer has already passed an exhaustive review:

- Preserve code, severity and original evidence; make unavailable source
  context explicit and offer a suggestion only when supported.
- Error code documentation and runtime definitions are synchronized
  automatically.
- Verify affected span, recovery and presentation boundaries with dedicated tests.
- Verify affected consumer output against its own contract, including failure
  and unavailable-context cases, rather than a fictional universal schema.
