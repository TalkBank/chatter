# Memory and Ownership

**Status:** Current
**Last updated:** {{git-dates:page}}

This chapter describes ownership boundaries in Chatter. Storage choices support
those boundaries; neither a shared pointer nor an owned string proves CHAT
validity, source provenance or safe reuse after an edit.

## Strings and domain values

| Representation | Role | Boundary to preserve |
| --- | --- | --- |
| `SmolStr` | Owned text with small-string storage | Use the domain wrapper's constructor; storage does not validate syntax |
| `Arc<str>` | Shared immutable text, including interned symbols and editor source snapshots | Sharing is not proof of common origin or validated content |
| `String` | Mutable owned text for assembly, messages and serialization | A newly serialized string has its own coordinates |
| `&str` | A borrowed view into an owner | Do not let the view outlive its owner or pair it with an unrelated source span |

The `string_newtype!` macro supplies a private `SmolStr` field and shared
read/serialization behavior. Its general constructor preserves input text; it
does not normalize or validate it. Types with stronger requirements use their
own checked construction. `interned_newtype!` supplies an `Arc<str>` wrapper
whose `new` and `From` paths call the selected interner. Its public tuple
field and derived deserialization are not a guarantee that every value came
through that interner.

Inspect the actual type rather than assuming all string wrappers share one
validation or allocation policy. The macro definitions live in
`crates/talkbank-model/src/model/macros.rs`.

## Retaining completed validation

`ErrorFreeChatFile<Document>` owns its phase payload. The default `ChatFile` payload becomes `ValidChatFile` through successful
`validated` admission
and carries parse warnings beside the policy, name and validation findings.
That transition moves the existing AST. A read-only consumer borrows it through
`ErrorFreeDocument`, keeping the complete owning state alive.

`ParsedChatFile` stores the optional-validation phase as closed variants.
`ErrorFreeChatRef` stores one borrowed reference for retained reader
relationships such as donor selection. A separate `ChatFileEdit` owns mutable
access until consuming completion issues `ErrorFreeChatFile<EditedChatFile>`.

`edit_copy()` copies the model and original parse warnings. Validation findings
and the owned transcript name stay with the original validated owner. Consuming
`into_editable()` transfers ownership without an AST copy. Completion performs
one line pass for recovery admission and withdrawal of derived runtime evidence.
Utterance-level alignment evidence is invalidated. Coordinate indexes borrow
immutable source text, and completed language analysis borrows its model input. `PreparedConstruction` uses that completed phase when
preparing validation, avoiding a repeated unknown-state check and metadata clear.

Diagnostic readers retain `ErrorFreeChatFile<ValidationAttempt>` through model
validation. Its closed result owns either the accepted model or its rejection
record, with parse warnings in the enclosing owner. Three number-spelling
contracts use that observation to avoid cloning an entire AST for validation.
The main-tier and word-combination fixture owners retain `ValidChatFile`,
including its warning record, instead of capturing another diagnostic vector.

Default parse-owner raw release and validated-model raw release share the edit
withdrawal kernel. Read-only merge rendering borrows the reported owner and
avoids that withdrawal traversal. The async validation adapters consume opaque `ValidationInput` owners. An
immutable parse owner transfers its model directly into that phase, preserving
its metadata for validation without an AST copy or a raw mutable release. Raw
model callers also transfer ownership through `into()`. Independent synchronous
and asynchronous operations still need their own snapshots.

The shared source-based split fixture retains its immutable validation owner
for readers. Constructed timing or child hosts copy a candidate only when an
actual edit is required, then carry completed edit admission into split inputs.

### Shared validation outcomes

`SharedValidationRecord<State>` shares common read access across accepted and
rejected states. Its private constructors move the actual model, policy, name
and findings into the record. `AcceptedValidation` and `RejectedValidation`
select distinct capabilities, with the rejection state retaining its reason.
`SharedValidChatFile` and `SharedValidationFailure` name those two states.

The LSP keeps `SharedValidationFailure` in its source-revision analysis. Read-only
features receive the same shared model, preserving computed relationships even
when a semantic rule rejects another part of the transcript. Diagnostic
conversion borrows the record's findings. The source revision continues to own
its CST and coordinates. Current-session admission still governs editor edits.

```mermaid
flowchart TD
    revision[Owned source revision and lowered model] --> validation[Model validation]
    validation --> accepted[SharedValidChatFile]
    validation --> rejected[SharedValidationFailure]
    accepted --> readers[Read-only editor features]
    rejected --> readers
    accepted --> findings[Borrowed findings for protocol conversion]
    rejected --> findings
```

A rejected LSP analysis now retains one additional shared-record allocation
beside its model allocation. This stores the retained policy, name, reason and
findings. Model findings now remain alongside the converted protocol diagnostics
for rejected analyses, extending their heap lifetime. Clones share the retained
allocations and copy no AST or diagnostic payload. The common shared accessors use the state parameter, and the two states retain
distinct accepted-consumer types.

`ErrorSink::report_ref` allows a presentation observer to borrow a finding that
validation retains. Collecting observers copy through the default implementation.
`NullErrorSink` discards the borrowed observation, avoiding a diagnostic clone
for model-only validation. Reference adapters forward the borrowed operation.

### Owning a repair candidate through validation

The word-timing repair loop retains one `WordTimingCandidate<State>`. Its
context owns the source/CST association, tier maps, parser findings and a borrow
of the transcript name. The state payload owns native or repaired input, the
full validation failure, or the admitted model/timing obligation. Private
constructors and state-specific consuming methods keep these values associated.

```mermaid
flowchart TD
    input[Input candidate and context] --> validate[validate consumes owner]
    validate --> rejected[Rejected candidate and same context]
    validate --> admitted[Admitted candidate and same context]
    rejected --> reduce[reduce consumes owned rejection]
    reduce --> input
    admitted --> output[Source-bound output and receipts]
```

The tier maps stay private to the module and its candidate child module.
`lower_for_admission` returns a plan-owning record. Finalization takes a single
admitted candidate. This removes independently supplied model/failure/source
arguments at the repair and publication boundaries. Transcript names remain
borrowed through the loop. Model and plan transfers add no AST cloning.

`RemovalReceipts::record` is the single update edge for receipt storage and the
required validation phase. The native producer emits each concrete tier once,
and removal moves that tier out of the retained map before recording it.
The history therefore advances monotonically from complete validation to
regeneration when recorded timing is discarded. Each attempt reads the carried
phase directly. Attribution still classifies actual diagnostic positions and
warning-only groups, and source-span checks establish the native correspondence.

### Consuming pending-timing mutation

`PendingTimingChatFile` keeps immutable model observations, the concrete
linked-media requirement, validation warnings and an `OwnedTranscriptName`.
`into_editable` moves the model and name into `TimingRegenerationEdit` while
withdrawing the old snapshot's validation authority. The new draft reuses
`ChatFileEdit` for recovery checks and metadata withdrawal. Its consuming
`complete` performs construction-aware regeneration validation, retaining the
original name through every outcome. Recovery refusal owns the candidate and
name. Validation refusal owns its complete model record. Fresh pending
admission stores current findings and a current requirement.

This removes mutable access to the pending snapshot and the timing-only
`discharge` operation. Completion establishes the current verdict in the full
validation attempt. The old discharge path allocated a boxed unchanged pending
owner on refusal and collected header observations for its separate timing
check. Those operations disappear from the regeneration API. The complete
validator still owns the real timing observation and changed-model validation.

`ValidationRecord` retains the name already converted during model validation.
Success moves that value into complete or pending admission. This removes a
second owned-name conversion on successful complete and ready-regeneration
paths. Named stems previously copied twice at that boundary. Anonymous identity
has no stem allocation. Models move through regeneration without an AST copy.
The new pending and draft owners retain the name inline, so their layout costs
must be included in a size assessment.

A Rust 1.100.0 probe on `aarch64-apple-darwin` measures these inline layouts.

| Type | Bytes |
| --- | --- |
| `PendingTimingChatFile` | 120 |
| `TimingRegenerationEdit` | 96 |
| `TimingRegenerationFailure` | 80 |
| `TimingRegenerationAdmission` | 120 |
| `ValidChatFile` | 104 |
| `OwnedTranscriptName` | 24 |

These measurements cover inline storage. Heap payload totals and elapsed-time
changes require their own measurements.

### Uncomputed fixture inputs

The shared `from_source` harness parses each method fixture once. `ModelReview`
owns the original raw producer input, exact policy, transcript name and
`CompletedDiagnostics`. Its constructor classifies intrinsic tool failure and
retains a failed model in `ValidationFailure`. Input errors and recovered
structure can remain in a completed review.

```mermaid
flowchart TD
    native[One native parse and parser findings] --> parse[Admit parser findings]
    parse --> review[ModelReview with computed artifacts]
    review --> diagnostics[Consume findings and drop the model]
    review --> verdict[Check the fixture's expected code set]
    verdict --> input[Withdraw validation computations]
    input --> methods[Original raw method input]
```

`into_uncomputed` withdraws alignment and alignment findings in one line pass.
Source health, locations and semantic structure remain those of the original
input. Language observations belong to separate immutable analysis owners. Findings-only callers
consume `into_diagnostics` and avoid the withdrawal pass. Appending two
`CompletedDiagnostics` batches moves their findings without reclassifying them.

The raw method input keeps the producer API's existing mutation obligations.
This review issues no parse admission or writer capability. Immutable admitted
consumers continue to use `observe_validation` and its retained phase owner.

### Async validation ownership

```mermaid
flowchart TD
    parsed[Immutable parse owner] --> input[Consume into ValidationInput]
    raw[Owned raw model] --> input
    input --> task[Blocking validation task owns the model]
    task --> findings[Model findings and operation-specific result]
    task --> fault[Join failure]
```

The opaque input exposes neither model access nor a mutable-release operation.
The blocking task receives the existing model by ownership transfer. Complete
validation returns `ValidChatFile` or a semantic refusal. Selected-rule
validation reports findings through its owned sink and returns task completion.
Both operations report a failed task join separately. Input parse warnings
belong to the caller's separate source record before model-only transfer.

A Darwin ARM64 debug-library probe with Rust 1.100.0 measured 72 inline bytes
for the parse owner, 128 for the validated owner and optional-phase enum, and
8 for a borrowed reader view. The mutable edit owner and completed edited owner
each occupy 72 inline bytes, matching the default parse owner. The private
edited payload occupies 48. These observations concern inline representation.
The validation observation owner occupies 128 inline bytes, its rejected owning
branch 88, and opaque `ValidationInput` 48. The input's transfer moves the model
without a new AST allocation. Heap payloads require separate accounting below.

The CLI's private prepared publication payload retains completed output text
and its source snapshot. Rendering happens once for a changed transform. The
model can be released before filesystem staging begins. JSON Schema checking
and staged publication establish their own representation and effect facts.

## Inline layout and performance guardrails

Field count concerns cohesion, not storage cost. Measure inline bytes,
allocation count, peak live heap and retention separately. `size_of` includes
inline capacity and padding but excludes pointed-to data, allocator overhead
and collection spare capacity. An enum's largest payload sets every element's
stride in a vector of that enum.

A local debug-library measurement with Rust 1.99.1 on
`aarch64-apple-darwin` gives this source snapshot. These are observations,
not ABI promises or automated regression limits.

| Type or field | Inline bytes |
| --- | ---: |
| `Utterance` | 2160 |
| `Utterance.preceding_headers` | 568 |
| `Utterance.dependent_tiers` | 440 |
| `Utterance.alignments` | 744 |
| `Word` | 288 |
| `Header` | 280 |
| `UtteranceContent` / `BracketedItem` | 120 |
| `DependentTier` | 96 |
| `Line` | 56 |

Inline collections reserve storage even when empty; `None` does not remove
the storage for `Option<AlignmentSet>`. Review header and dependent-tier inline
capacities against measured occupancy. An empty `Vec<Header>` uses 24 bytes
on this target, compared with 568 for `SmallVec<[Header; 2]>`, but populated
vectors allocate. Boxing alignment metadata shrinks the containing utterance
while adding an allocation and pointer when present; it does not establish a
total-memory saving. Preserve distinct uncomputed, unavailable and computed
states in any redesign. Large word variants are already boxed in content enums;
further boxing needs allocation and traversal evidence.

Automated coverage is partial. `just clippy`, in `just check` and candidate
CI, runs strict Clippy, including default disproportionate-enum warnings. It
does not enforce an absolute byte ceiling on every struct or enum. Scoped large-enum allowances retain transient carriers
without per-value allocations. Selected parser controls report carrier sizes
and work counts; parser benchmarks separate construction/reuse scenarios.
Neither provides general model layout, heap-retention or end-to-end validation
budgets. The [wide-struct audit](chat-model/wide-structs.md) remains a separate
manual design review.

Missing checks are explicit inline-byte budgets for frequently stored model
types and representative parse-plus-validation allocation/retention baselines.
Record source, target, toolchain, profile and workload. A regenerated observation
table must not silently approve budget growth.

## Borrowing across phases

Borrow from one immutable source or analysis owner when consumers need its
already-computed facts. The Phon companion tiers are the worked example in
this section because four consumers read the same two source tiers, which is
where copying is most tempting. The companions borrow admitted source
words within one admission. Judgment also borrows the companion slice
from capture. Up to four occurrences fit inline through both phases.
The alignment computation and the validation that
follows it share that admission across the phase edge. The aligned document
carries only nonempty finding buffers with their producing utterance
positions. A file with no Phon findings makes no heap allocation for the
findings table. See [One admission per validation](alignment.md#one-admission-per-validation).

Pause recognition uses a private borrowed `PhonPauseRef` admitted by the complete
Phon pause grammar. Source-word pause variants and cached group findings carry
that evidence, tied to the immutable source lifetime. There is no owned pause
type: every consumer reads the pause where it stands in the source.

```mermaid
flowchart TB
    text["Immutable source slice"] -->|"Complete pause grammar"| pause["Borrowed pause evidence"]
    pause --> recognition["Recognition and source projections"]
```

A tier body is tokenized without being copied. `phon_tokens` returns slices
of the body, each a `PhonToken` proved nonempty and free of separators, and a
CHAT continuation is consumed as a separator in place. The owned model values
(`SylWordText`, `PhointText`) are built once from those tokens.

Fixture adapters retain the returned `NonEmptyVec` into tier construction.
Required-first-part group builders likewise supply `PhoGroupWords` with its
already-established collection proof. Total first-element access preserves
that proof through assertions and JSON observations.

Time parsing admits one, two or three numeric components into a private
`TimeComponents` enum. Consuming conversion assigns the owning field's units
and carries the optional millisecond projection. Fixed arity eliminates the
temporary split vector and its six indexed reads. The public time owners retain
their existing source and parsed-component association.

Alignment-segment schema generation traverses the immutable Unicode registry
once per process and publishes the completed pattern through `OnceLock`.
Subsequent schema requests borrow that pattern. Its allocation lives for the
process lifetime, and schema JSON construction still owns its emitted strings.

The D8 scanner walks a source part once and hands each unit to a sink. A
source word collects the units, because its phones, timed elements and
comparison text are read repeatedly; the D4 timed elements are derived from
the units when asked for and are not stored. A `%phoaln` side only needs to
be exactly one phone, so its check counts the units and allocates nothing.
A refused word borrows the failing part for its diagnostic.

Syllable grammar has one lexer and one tokenized form. `SylWordRef` retains a
complete source-borrowing parse; its private payload prevents a consumer from
constructing an empty token vector and calling it admitted. Lexical phone
slices carry their own admission.

Content validation compares these retained tokens with D2 source characters.
Only the failure variant carries a displayable mismatch view; successful
comparisons cannot request an owned reconstruction through that result. The
view streams its spelling into the final diagnostic, so even failure does not
need a separate reconstruction buffer. Per-word token vectors and source D8
projections still allocate, the joined D2 source text of a multi-part group
is owned, and the metadata and content phases each build their own analysis.
See [Typed representation](alignment.md#typed-representation) for the
admission and comparison diagram.

Re2c text-tier intermediates retain a semantic text projection once on
demand; bullet-only consumers do not request it. Adjacent
payloads borrow their original source slice; extracted or discontinuous payloads
own their concatenation. Lowering reads this projection rather than rebuilding
it in each plain/custom/Phon branch. The token vector remains for structured
bullet lowering and survives temporary lexer storage. See
[borrowed text-tier projections](parser-backends.md#borrowed-text-tier-projections).

Parser intermediates and read-only consumers are the first places to examine
source slices and borrowed projections. The owned public model supports edits,
JSON import and use after parser/source destruction. A borrowed model would be
a separate architectural decision, with lifetime, mutation and recovery
contracts for both backends. `Cow` still needs the source lifetime; shared
source plus ranges needs source identity and checked slicing. Neither is an
automatic replacement for the current domain types.

Measure what borrowing keeps alive as well as what it avoids copying: a small
projection can retain an entire source buffer or CST. Range admission and
source association remain prerequisites; ordinary lifetimes alone cannot prove
that separately supplied text and a node came from the same revision.

## Process-local interning

`StringInterner` in `talkbank-model/src/model/intern.rs` owns a
`DashMap<Arc<str>, Arc<str>>`. Five `OnceLock` accessors initialize the
speaker, language, POS, stem and participant families, seed common symbols and
reuse their maps for the process lifetime.

The implementation first looks up a value and clones the stored `Arc` on a
hit. On a miss it allocates and inserts a string. These are separate operations:
concurrent first misses can return equal strings in distinct allocations.
Pointer identity is therefore not the domain's equality or provenance contract.

Initialization-once does not make map reads lock-free. The map still coordinates
concurrent access internally; avoid retaining its guards across unrelated work.
Entries have no eviction path in this implementation. Dropping a `ChatFile`
does not clear the process-global maps, so memory use depends on distinct
symbols encountered as well as concurrently live files.

Interning can avoid repeated string allocations, while cloning an existing
`Arc` shares its allocation. Neither fact supplies a corpus-wide memory-saving
percentage, contention bound or throughput guarantee. Measure the relevant
workload and dependency versions before making such claims.

## Parser and model ownership

The Tree-sitter backend's `TreeSitterParser` stores a tree-sitter `Parser` in a
`RefCell`. Its methods can take a shared receiver while borrowing that parser
mutably during an operation. A shared receiver is not permission to parse
concurrently through the same instance. Reuse the established per-worker or
thread-local services instead of placing it behind an arbitrary shared
application lock.

A tree-sitter node borrows its tree; extracting text also needs the matching
source bytes. The owned `ChatFile` does not borrow the input string, but its
source spans still refer to the input revision. Ownership of model storage
does not make those spans meaningful against edited or regenerated text.

A model-only caller need not retain a CST. A `ParsedRevision`, as used by
editor analysis, owns the revision's text and tree together and is consumed
by the parse of the next revision. Do not assume every tree is dropped immediately after lowering.

Validation borrows the model and reports through an `ErrorSink`. The sink
may collect diagnostics or stream them; the interface does not promise
allocation-free validation. A recovered model and a completely validated model
remain different states. See [Parser/Model Contracts](parser-model-contracts.md)
and [Parsing](parsing.md) for admission and recovery.

## Editor snapshots

The LSP retains two connected owners.

- `OpenDocument` privately owns URI, immutable `Arc<str>` source, client version
  and a `OnceLock<Arc<DocumentAnalysis>>`. Every edit creates a new owner.
- `DocumentAnalysis` owns its `ParsedRevision` (until the next revision's
  parse takes it as its baseline), diagnostics and a closed model outcome. Accepted and rejected variants retain complete shared validation
  records. Recovery retains the partial model for healthy-region features.

A captured `DocumentRevision` shares the open-document Arc.
Its first analysis uses the prior published CST as an incremental baseline, or
shares an identical-source completed analysis. Concurrent callers initialize
one cell. Parser initialization failure leaves it empty. Subsequent feature,
pull-diagnostic and downstream-snapshot requests reuse the same completion.
Read-only requests keep the publication baseline intact during debounce.

```mermaid
flowchart TD
    D["Immutable URI, source and version"] --> R["OpenDocument analysis cell"]
    P["Previous published analysis"] -->|"reuse or incremental baseline"| R
    R -->|"parse once"| Q["ParsedAnalysis PendingParse"]
    Q -->|"ParseWarnings and structural admission"| N{"Error-free parse?"}
    N -->|"refused"| G["Retained findings or UnreportedParse"]
    N -->|"admitted"| H["ErrorFreeChatFile"]
    H -->|"observe validation and share"| S["SharedParsedValidation"]
    S --> A["Source-bound analysis"]
    G --> A
    A -->|"parse-admitted projection"| WS["WriterSource owns parsed file and prepared geometry"]
    WS --> W["ErrorFreeRevision retains actual editor identity"]
    D -->|"current session identity"| W
    W --> F
    A --> V["AnalyzedRevision ModelView"]
    V -->|"with_syntax consumes"| T["SyntaxView with admitted CST"]
    V --> F["Current-session projection"]
    T --> F
    A --> C{"Current document<br/>instance?"}
    C -->|"yes"| I["Publish analysis<br/>and diagnostics"]
    C -->|"superseded"| X["Withhold stale<br/>completion"]
    F -->|"current-session admission"| O["Owned response"]
```

Source, URI, version and cell cannot be replaced independently. No document-map
read guard crosses parsing or an asynchronous notification. Writers project
immutable evidence before current-session admission. Analyzed
readers use the existing current-session guarded projection, so analysis prepares
source geometry before issuing that capability. Equal text after reopening can
share completed source facts while the new allocation still invalidates prior
response capabilities.

The cell retains one analysis until its revision is released. During debounce,
the prior publication baseline may also remain live. Capturing a revision shares
its URI and source through the owner. `AnalyzedRevision<ModelView>` shares URI,
source and model access. Consuming
`with_syntax()` admits the retained CST into `SyntaxView`; its `tree()` method
requires that state. `project()` consumes current-session response admission.
Diagnostic snapshots retain the analysis Arc and borrow findings; rename uses
their source-bound CST capability. Shared-model `ParseWarnings` admits intrinsic
kind and severity once. Structural admission consumes it into `ErrorFreeChatFile`
or an `UnreportedParse` that retains the refused model, warnings and recovery
path. Only the admitted file enters model validation.

`SharedParsedValidation` retains that parse proof through either model outcome.
A semantically rejected model can still supply an error-free writer capability.
`DocumentAnalysis::writer()` issues `WriterSource`, retaining that parsed model
with the producing analysis's `SourceCoordinates`. Formatting and filtering
borrow the model, source and prepared line index through this capability.
`ErrorFreeRevision` adds the actual editor revision identity and consumes it at
response admission. An equal-text replacement can reuse analysis geometry while
withholding an older session's response. The current revision's newly allocated
coordinate owner stays uninitialized when the writer reuses completed analysis.
Writer projection completes before its current-session admission guard.
Parser refusal keeps
its original findings and the first input error/count established at admission.

Empty warning batches allocate no shared payload. Nonempty batches retain their
original vector behind an Arc. A boxed parse-refusal state keeps its larger
payload out of every analysis and adds one allocation on that failure path.
A cold writer now initializes full analysis. Later readers, writers and snapshots
reuse its completed work. A Rust 1.100.0 debug probe on `aarch64-apple-darwin`
measures the inline owners separately from their shared heap payloads.
`ErrorFreeRevision` grows from 32 to 40 bytes to retain one extra shared-coordinate
handle. `DocumentAnalysis` remains 96 bytes. Pointed-to AST storage and allocator
overhead require separate measurement. Owners are
`backend/chat_file_cache.rs`, `backend/documents/analysis.rs`,
`backend/documents/revision.rs`, `backend/diagnostics/analysis.rs` and
`backend/diagnostics/validation_orchestrator.rs` in `talkbank-lsp`.

### Writer geometry qualification

A native comparison restores the parent writer producer and adapter while
holding the current model and other editor code fixed. It exercises 20
separately allocated equal-source replacements for each of 2, 32 and 256
utterances. Source construction and initial analysis finish before tracking.
Every response retains identical complete model JSON and final LSP position.

Each population reduces line-layout construction from 20 executions to zero.
At 256 utterances, the tracked Rust allocation/reallocation events fall from
200 to 20 and requested bytes from 654,440 to 360. The remaining requests include
URI insertion. Both runs consume actual editor-session response admission.
This isolates the writer ownership change. Process peak memory, direct native C
allocations and end-to-end latency require separate measurement.

## Cache and batch lifetimes

The validation cache is a separate persisted result store, not the owner of
live document models or CST nodes. Its identity, validation and roundtrip
lookups have distinct admission rules. Use
[Validation Cache](parser-and-grammar/validation-cache.md) for configuration,
expiry, forcing and reuse; do not copy connection settings into another guide.

Batch file models can be released after their consumers finish, but parser
services, caches and global interners can outlive an individual file. Therefore
"one file at a time" is not a bound on the process's total retained memory.
Output buffers, queued results and concurrent workers also have their own
owners and lifetimes.

## Review checklist

- Identify the lifetime and source revision of each borrowed or shared value.
- Use validated domain constructors where an invariant is required. Do not
  substitute `Arc`, a private field or a storage macro for semantic admission.
- Use content equality for interned domain values; reserve pointer identity
  for an explicitly owned snapshot identity contract.
- Keep map/lock guards out of parser callbacks and asynchronous waits unless
  the owning API explicitly requires and supports that lifetime.
- Follow the subsystem's existing collection and synchronization owners.
  Collection names alone do not establish ordering, fairness or determinism.
- Review retention as well as allocation: global caches and interners do not
  disappear when the last per-file model is dropped.
- Verify each resource's actual cleanup behavior before promising flush,
  cancellation or process termination on drop.
- Retain measured inputs and tool versions for performance claims. This
  chapter makes no global allocation census or universal prohibition on
  particular Rust collection types.

For aggregate shape and typestate review, see
[Wide Struct Audit](chat-model/wide-structs.md). Broader span representation
changes require their own design; this guide describes current ownership.

## Document coordinates and language analysis

`ChatFile` stores the authored line sequence and runtime alignment/health in its
utterances. Source coordinate lookup uses `SourceIndex`, whose immutable text
borrow owns the relationship between bytes and its line boundaries. Both
Tree-sitter file routes construct the model directly. A model clone carries its
actual model payload. A source-index copy or invalidation path is unnecessary.

```mermaid
flowchart TD
    text[Immutable source text] --> index[SourceIndex binds text and line boundaries]
    text --> parse[Parser produces ChatFile]
    index --> display[Repeated coordinate and diagnostic queries]
    parse --> model[Immutable model readers]
    model --> release[Consume edit authority]
    release --> draft[Mutable authored model]
```

Language results live in `DocumentLanguages`. Its private producer selects the
actual language declaration once and resolves every utterance once. Each
`ResolvedUtteranceLanguages` retains the actual utterance and declaration,
completed baseline and per-word metadata. Repeated readers borrow those retained
values. Holding the owner prevents changing its headers or utterances.

```mermaid
flowchart TD
    document[Borrow immutable ChatFile] --> declaration[Observe actual language declaration once]
    declaration --> resolve[Resolve actual utterances and canonical word order]
    resolve --> analysis[DocumentLanguages retains completed observations]
    analysis --> baseline[Baseline language with provenance]
    analysis --> words[Per-word language assignments]
    analysis --> reread[Repeated readers reuse results]
    analysis --> drop[Drop analysis borrow]
    drop --> edit[Model may enter an edit transition]
    edit --> fresh[Analyze changed document]
```

Fragment consumers use `Utterance::resolve_languages(declaration)` with explicit
context. The default always comes from that same nonempty declaration. Refused,
missing and repeated declarations retain their distinct reasons and supply no
invented default. An explicit tier precode still establishes its own baseline.
`into_parts()` consumes the observation to detach owned result values for a
report. Those values describe the completed snapshot.

Complete model validation applies its existing language rules through validation
context. It has no language-analysis cache to fill. Word-language assignments are
computed when a consumer requests the separate analysis. An analysis result is
always completed, including unresolved outcomes. The old pending-state wrapper,
mutable result accessor and two independent AST caches are retired.

Valid model JSON borrows the accepted document and selects its actual language
declaration once. Each serialized utterance includes a derived
`language_analysis` field with its baseline and the ordered word assignments.
The writer releases that observation before advancing to the next utterance.
The JSON reader uses the authored headers and markers. A supplied
`language_analysis` value cannot affect the model or its next export.

An utterance's word walk borrows its baseline and declaration in one
language resolution scope. The first bare word or span shortcut computes
the alternate or refusal. Later shortcuts in the same walk reuse that
decision. Each word keeps the provenance of its governing marker and its
own diagnostic location. The next utterance starts with its own baseline,
including any precode.

```mermaid
flowchart TD
    valid[Borrow accepted document] --> declaration[Select actual language declaration]
    declaration --> lines{Read the next authored line}
    lines -->|Header| header[Emit the header]
    header --> lines
    lines -->|Utterance| utterance[Borrow the utterance baseline]
    utterance --> words[Resolve each word under its governing marker]
    words -->|Bare shortcut| alternate[Compute or reuse this tier's alternate]
    alternate --> row[Emit assignment and marker provenance]
    words -->|Explicit or unmarked| row
    row --> wire[Emit language_analysis with the utterance]
    wire --> lines
    lines -->|End of file| done[Finish the JSON document]
```

Alignment computation also reads its actual utterance directly. Its public
`compute_alignments()` and `AlignmentUnits::from_utterance(utterance)` take no
validation context. Complete validation builds one header/rule context and
consumes carried alignment findings through that context. The former second
header list, declaration/roster copies and shared-context allocation are gone.

### Measured language work

A Rust 1.100.0 `aarch64-apple-darwin` comparison against exact parent
`d6f8039e192bd3c2f9933e9b68b4237bbfce9f4f` measures native allocation events.
Both model revisions decode identical authored JSON derived from the
language-switching reference. The larger inputs repeat its actual utterance
values. Input preparation and diagnostic comparison are outside tracking.
The complete diagnostic arrays compare equal.

| Utterances | Validation events before | Validation events after | Requested bytes before | Requested bytes after |
| ---: | ---: | ---: | ---: | ---: |
| 7 | 328 | 305 | 17,752 | 14,644 |
| 56 | 2,259 | 2,117 | 111,160 | 89,460 |
| 448 | 17,665 | 16,571 | 858,424 | 687,988 |

Explicit analysis then allocates its own completed result collection. For the
448-utterance input with 1,728 resolved-word records, that request makes 1,096
allocation events totaling 267,904 requested bytes. One hundred passes reading
its retained baselines and word-record lengths make zero allocations. Consumers
retain the analysis owner while using those facts.

These are cumulative allocator requests, including vector growth. Peak live
heap and latency were unmeasured. The persistent inline savings are 24 bytes per
`ChatFile` and 64 bytes per `Utterance` on the measured target. Language analysis
has a separate lifetime and allocation cost. Complete validation removes one
language-resolution traversal per utterance and one redundant context build per
file. Parser file routes also omit the former unused line-index scan.

## Frozen validation configuration

`ValidationContextBuilder` configures owned file facts before `build()` places
them behind the context's private shared pointer. `SharedValidationData` has
private fields and immutable accessors. Its declaration is the only stored
language authority. The default getter borrows the admitted primary. Missing,
rejected, repeated and empty declarations preserve their actual error.

Context clones share frozen data and carry local overlays. Configuration uses
the unshared builder, so the former four `Arc::make_mut` paths and their
copy-on-write ownership checks are retired. Standard/CA selection is a
`ConversationMode`, and quotation policy comes from `RuleSelection`. Complete
validation admits declaration facts from its already captured header set.

### One declaration through switch detection

`whole_utterance_language_switch_target(declaration)` derives the default from
its actual declaration. A main-tier precode supplies the narrower tier baseline.
The detector admits the marker of each word outside code-switch spans and
compares borrowed targets. It observes the shared shortcut context at most once
per utterance and checks registry membership once for the final common target.
Word validation uses the same shortcut observation and renders its refusal at
the word's location. E255 and fix-s consume the same whole-tier decision, which
requires a target different from the active language.

The baseline itself is one decision, `UtteranceBaseline::of(precode,
declaration)`: no precode and an admitted declaration is `Default(primary)`,
no precode and no admitted declaration is `Unresolved`, and a precode is
`Switched` or `Redundant` by `PrecodeEffect::of`. Language analysis, word
validation and switch detection read its code; main-tier validation warns with
W780 on `Redundant` without comparing codes again. A code's role in a
declaration is decided once, by `DeclaredLanguagesRef::member(code)`, whose
`DeclaredLanguage` proof knows whether the code is the primary, the secondary
or a further language; `PrecodeEffect` and the bare-`@s` alternate are both
read from that role. Transforms write an utterance language only through
`TierContent::set_utterance_language(DeclaredLanguage)`, which writes
`[- code]` for a switch or removes the precode for the language in force, and
cannot name an undeclared code. fix-s (`language-runs`) uses it when every
word under `[- spa]` is marked back to the primary language, and
retag-language and primary-language reach it through
`TierContent::reexpress_utterance_language(DeclaredLanguagesRef)`, which
decides an existing precode again under a changed declaration (kept, removed
as naming the language in force, or left alone as undeclared): retag-language
for each scope naming the retagged or target code, primary-language for every
scope. None of them can write a precode E755 refuses or W780 warns about. All three
write the header through one owner, `ChatFile::replace_language_declaration`.

`RelabelPlan` retains the original declaration and holds a replacement only
when that declaration names the source code. The shortcut check and precode
rewrite read the effective declaration from the plan. Header writeback
uses the same replacement to decide whether to write `@Languages` and count
it. An absent source keeps the original declaration, including any repeated
target. The ordinary `@ID` language list applies the same merge decisions
in place. Each code is kept, renamed, or dropped as a duplicate of the
retained target. A list without the source keeps its original positions.

```mermaid
flowchart LR
    Before["Admitted declaration"] --> HasSource{"Declares source code?"}
    HasSource -->|Yes| Replacement["Retain original and merged declaration"]
    HasSource -->|No| Original["Retain original declaration"]
    Replacement --> Meaning["Check shortcut meaning"]
    Original --> Meaning
    Meaning --> Approved["Approved retag writes replacement when present"]
    Approved --> ID["Relabel each separated ID language list in place"]
    Approved --> Rewrite["Re-express affected precodes under the effective declaration"]
```

primary-language reorders rather than relabels. `DeclaredLanguage::promote`
takes the role proof, so an undeclared code never reaches it: the primary
answers `AlreadyPrimary`, and any other role gives `PromotedLanguages`, the
new declaration with the former primary second (its secondary is never
absent, so `former_primary()` is total). A bare `@s` may then resolve
differently. It counts those words with the model's own resolver,
`Utterance::resolve_languages`, run under the declaration before and after,
instead of refusing as retag-language does.

For W257, the borrowed governing marker retains the enclosing span with the
word. The existing word-validation pass first resolves and checks the word's
explicit code. It then compares that code with the language the same word
would inherit from its nearest span or utterance. The equality finding uses
the original word location. The comparison needs no extra word traversal or
resolution of the rest of the utterance.

Language-code admission classifies the spelling and registry lookup once. A
successful classification permits `RegisteredLanguageCode` construction.
A refusal borrows the actual code, and validation renders the result at
its existing source location. A code can have both a width and an alphabet
violation, so both findings survive that single classification.

```mermaid
flowchart TD
    headers[Actual language header observation] --> declaration[DeclaredLanguagesRef or retained declaration error]
    declaration --> baseline[Default borrowed from admitted primary]
    declaration --> shortcut[Observe shortcut once per utterance]
    baseline --> shortcut
    precode[Actual main-tier precode] --> shortcut
    source[Actual words and their lexical scope] --> marked[Admit unspanned explicit and shortcut markers]
    shortcut --> marked
    marked --> common[Compare borrowed single targets]
    common --> outcome[Admit a different shared target in the registry]
    outcome --> diagnostic[E255 reports the actual language decision]
    outcome --> loan[Exclusive utterance and declaration loan]
    loan --> rewrite[Consume admitted fix-s rewrite]
    source --> markedWord[Own explicit word marker and inherited scope]
    baseline --> inherited[Resolve the language inherited at this word]
    precode --> inherited
    markedWord --> inherited
    inherited -->|Equal registered language| repeated[W257 warns about the repeated marker]
```

Source fixtures keep the parsed document while borrowing the main tier and
language declaration. The old separate default/list setup is removed.
`DeclaredLanguages` still owns cardinality admission for external lists, and
JSON declaration contracts still exercise empty and absent headers. Language
code validity and complete-model admission have their own existing checks.

### Stream language assignments to JSON

`UtteranceLanguageInput` binds an utterance, the available declaration and
its effective baseline. One scoped word walk computes each language and
its provenance. A library analysis retains completed assignments for
repeated queries. JSON serializes each assignment as the walker produces
it, so the writer needs no utterance-sized language vector. A serialization
error stops the walk at the failed row. Both routes use one wire layout.

`WordLanguages::languages()` borrows its stored codes as a slice. Counting
assignments allocates one map and clones a code only when inserting its
first entry.

```mermaid
flowchart TD
    source[Utterance and document declaration] --> input[Bind effective baseline]
    input --> visit[Walk scoped word assignments]
    visit --> analysis[Retain rows for repeated analysis]
    visit --> writer[Stream a JSON row]
    analysis --> wire[Shared language metadata fields]
    writer --> wire
    writer -->|Write error| halt[Stop visiting words]
```

### Frozen-context measurements

On `aarch64-apple-darwin` with Rust 1.100.0, the same compiler and dependency
metadata compared this graph with parent `fb2206e3`. `SharedValidationData`
shrinks from 120 to 104 inline bytes. `ValidationContext` remains 120 bytes,
and its unshared builder is 104 bytes. Removing the independent baseline also
removes its construction-time copy. Tier scopes store only actual precodes.

A counted native comparison decodes identical authored JSON into both model
revisions and validates with alignment. The input repeats the canonical
language-switching reference's actual utterances. Input preparation and full
JSON diagnostic comparison run outside the allocator counters.

| Utterances | Allocation/reallocation events in both revisions | Requested bytes before | Requested bytes after |
| --- | --- | --- | --- |
| 7 | 305 | 14,644 | 14,628 |
| 56 | 2,117 | 89,460 | 89,444 |
| 448 | 16,571 | 687,988 | 687,972 |

The complete diagnostic JSON values are equal at every size. The 16-byte
reduction belongs to the shared context payload. These ordinary short language
codes do not allocate when copied, so event counts are equal. Latency and peak
heap remain unmeasured. Compiler controls separately establish builder
consumption, private shared ownership, checked declaration input and the retired
independent-default API. A scratch-only additional conversation variant fails
the exhaustive mode accessor at compilation. Positive and relaxed-privacy controls qualify those
refusals.

## Exclusive whole-tier language rewrites

`UnspannedSwitchTarget` reports the completed whole-tier language observation.
`Utterance::language_switch_rewrite(declared)` borrows the actual utterance
exclusively and retains the declaration loan in `LanguageSwitchRewrite`.
Admission uses the canonical scoped word descent and stops at the first refusal.
It allocates no temporary word list. Every uttered word, including replacements,
must have an unspanned marker resolving to the same registered language.

A one-word switch qualifies because whole-utterance precodes route downstream
morphotagging. A governing span refuses this rewrite. Removing its word suffixes
could transfer control to the span and change the words' language. General CHAT
language validation continues to handle those spans.

```mermaid
flowchart TD
    source[Utterance and declaration loan] --> observe[Scoped language observation]
    observe --> refused[Refusal preserves tiers and runtime metadata]
    observe --> plan[Exclusive LanguageSwitchRewrite]
    plan --> dropped[Drop preserves tiers and runtime metadata]
    plan --> apply[Consume apply]
    apply --> withdraw[Withdraw derived runtime evidence]
    withdraw --> edit[Clear admitted suffixes and install precode]
```

Only consuming `apply()` grants mutable tier access and withdraws derived
runtime evidence. The plan cannot be reused, applied to another utterance or
held across mutation of its source or declaration. The transform no longer
re-resolves each word or compares it with a detached target during application.
Refused rewrites preserve completed alignment metadata. An independent authored
source contract checks that property alongside unchanged text.

## Retained editor-coordinate geometry

An immutable `SourceCoordinates` owner retains shared source bytes and lazily
initializes its line extents. Both the open revision and its completed analysis
share that owner. Analysis retains no back-reference to the open revision,
avoiding a cycle through the revision's analysis cell.

```mermaid
flowchart TD
    open[OpenDocument revision] --> source[Shared immutable SourceCoordinates]
    open --> cell[Once-completed analysis]
    cell --> analysis[DocumentAnalysis]
    analysis --> source
    analysis --> parsed[Parsed model or retained refusal]
    source --> geometry[Once-completed line extents]
    geometry --> views[Borrowing LineIndex views]
    parsed --> features[Syntax and model readers]
    views --> features
    features --> response[Prepared response retains revision]
    response --> current{Producing session is current?}
    current -->|yes| publish[Admit protocol response]
    current -->|no| stale[Withhold or report ContentModified]
```

`LineIndex` views derive source and geometry from that owner. Standalone raw
inputs can explicitly construct an owned index. Incoming UTF-16 positions and
outgoing byte offsets share the existing physical-line and column rules for
LF, CRLF, CR, surrogate interiors and out-of-range coordinates. Mutation
constructs a new immutable source owner. Coordinates alone confer no CHAT
validity or native syntax admission.

The table stays alive with its source owner, trading retained heap memory and
one shared-owner allocation per revision for repeated table construction.
Each extent stores two byte offsets. No extra source-text copy is required.
Feature readers, search scopes and hint scopes borrow the retained table.
Single-query raw conversion remains available for independently admitted input.

Semantic-token requests retain the revision through response admission and
avoid copying the entire document into a temporary string. Prepared quick fixes
and renames derive current-session admission from their own retained revision.
An independently supplied current token can no longer be paired with those
outputs. Current-session observation remains necessary because editor
notifications can replace a session while immutable analysis is held.

### Streaming semantic-token geometry

`tree-sitter-highlight` accepts the exact snapshot bytes and performs its own
parse before yielding events. The event walk admits each captured byte range
as a borrowed source slice. Full and range requests consume this walk and
build the wire tokens directly. Range selection tests overlap against the
whole capture before splitting captures at protocol line endings.

```mermaid
flowchart TD
    revision[Immutable editor revision] --> native[Native parse yields UTF-8 captures]
    revision --> index[Borrow the revision's LineIndex]
    native --> parts[Select overlapping captures and split lines]
    index --> cursor[Retain the previous token line cursor]
    parts --> cursor
    cursor -->|Same line| gap[Count UTF-16 units between starts]
    cursor -->|New line| seek[Admit the position from the line index]
    gap --> output[Append wire delta]
    seek --> output
    output --> response[Admit completed stream against current session]
```

The cursor carries the previous selected start, its actual line and its
computed UTF-16 position. Each subsequent start on that line advances through
only the intervening source. Empty line parts are filtered before encoding.
Widths and positions that cannot be represented on the wire refuse the
response. Standalone highlight callers can still collect byte-offset tokens
from the same native walk.

For an ASCII main tier with 2,048 words, the coordinate conversion receives
10,246 bytes of line prefixes and intervening gaps in total. The previous
per-token prefix conversion received 10,503,180 bytes on the same emitted
tokens. A local dev-profile provider benchmark, with the line index and query
configuration warmed, measured a median of 20.5 ms per full response, down
from 52.8 ms. The timed calls include native highlighting and encoding. They
exclude LSP transport and editor rendering.

### Measured coordinate and switch costs

A native aarch64-apple-darwin build with Rust 1.100.0 compared the preceding
source with this ownership graph under the same dependency population. After
one initial coordinate projection, 100 further projections changed from 400
allocation/reallocation events requesting 144,000 bytes to zero events and
zero requested bytes. Input preparation and initial table construction were
outside that repeated-read measurement.

| Native layout | Before | After |
| --- | ---: | ---: |
| `LineIndex` view | 64 bytes | 56 bytes |
| Line row | 24 bytes | 16 bytes |
| `SourceCursor` | 40 bytes | 16 bytes |
| `OpenDocument` | 128 bytes | 120 bytes |
| `DocumentAnalysis` | 88 bytes | 96 bytes |

The additional `SourceCoordinates` payload is 64 bytes, plus its shared-pointer
allocation bookkeeping and the retained row allocation. These sizes describe
this target's layout. They establish neither a process peak-memory reduction
nor end-to-end latency.

At 7, 56 and 448 utterances constructed from the language-switching reference,
complete validation requested 960, 7,680 and 61,440 fewer bytes and performed
11, 88 and 704 fewer allocation/reallocation events. Full diagnostic JSON
remained equal for each population. Independent whole-tier target observations
also remained equal. The measurement includes the ordinary retained findings
and model work, so its totals cover more than switch detection alone.

## Diagnostic projection retains its completed producer

`ParsedAnalysis<'uri, Phase>` borrows the original URI and owns the native
revision, source coordinates and phase payload. Parse admission consumes
`PendingParse`. Its admitted model undergoes validation, while its actual
refusal is retained. Both transitions issue the closed `AnalysisModel` payload.
Only that completed phase exposes consuming `into_analysis()`.

```mermaid
flowchart TD
    input[Original URI loan and retained source] --> pending[ParsedAnalysis with PendingParse]
    pending --> admit[Consume parse admission]
    admit --> parsed[ErrorFreeChatFile payload]
    admit --> refused[ParseRejection payload]
    parsed --> validate[Consume model validation]
    validate --> complete[Completed AnalysisModel payload]
    refused --> reject[Consume refusal completion]
    reject --> complete
    complete --> projection[Borrow actual producer for diagnostic projection]
    projection --> findings[Stream retained findings into primary diagnostics]
    projection --> headers[Cache first location per requested header kind]
    headers --> links[Project actual location or suggestion]
    findings --> projected[ProjectedDiagnostic retains completed protocol facts]
    links --> projected
    projected --> wire[Pure wire formatting]
    wire --> output[Consume completed owner into DocumentAnalysis]
```

Protocol projection lives beneath that producer's private module boundary.
Its source, model and URI come from the same owner. The former free conversion
functions accepted independent optional URI and model arguments and temporary
vectors of finding references. Projection now streams the retained findings.
Analysis completion prepares coordinate geometry before issuing `DocumentAnalysis`,
so current-session projection scopes receive its completed table. A private
`ProjectedDiagnostic` carries completed range and related-location values into
pure wire formatting, whose tests require value-only fixtures.

Related information caches each requested Participants, Media or Languages
observation once for that batch. Each cell retains `Option<Location>`, so an
absent header and an observed unlocated first header remain distinct. Later
headers cannot replace the selected first header. Observation is lazy per kind,
avoiding a scan for unrelated header kinds. A missing related location leaves
the primary diagnostic available and preserves the existing suggestion policy.
Parse refusals retain their context-free primary projection policy.

The URI loan ends when the completed producer is consumed. Wire related-location
URLs own their actual values. `DocumentAnalysis` gains no retained URI clone or
additional shared allocation. Inlay hints also take the actual analysis owner,
which supplies both the model's completed alignment and its source geometry.

## Admitting source-line completion

Selecting an actual row yields a narrower `ResolvedColumn`. It carries the
computed byte offset and normalized UTF-16 column beside a closed `ColumnKind`.
The classification distinguishes a byte boundary from a split-character boundary. Missing rows belong to
`ResolvedPosition` and cannot be manufactured by column resolution.

```mermaid
flowchart TD
    wire[UTF-16 wire position and retained line geometry] --> row{Actual row exists?}
    row -->|no| absent[Refuse source-line cursor]
    row -->|yes| column[Resolve column on actual line]
    column --> boundary[Boundary or rounded character start]
    boundary --> cursor[LineCursor retains actual row and source prefix]
    cursor --> endpoint{Cursor is at actual line end?}
    endpoint -->|yes| whole[CompleteLine capability]
    endpoint -->|no| token[Recognized-token completion context]
    whole --> draft[Whole-line draft text and exact range]
```

`LineCursor` carries the selected actual line, clamped byte boundary and
already computed UTF-16 column.
`complete(self)` admits `CompleteLine` only at that line's end. Draft consumers
receive its text and already completed range together. They avoid rescanning
UTF-16 prefixes or source lines,
resplitting line text or reconstructing end-of-line arithmetic. Both values
retain an immutable source borrow, while their fields and constructors stay
private. Read-only cursors may share their retained facts.

Completion uses one indexed row selection for incoming coordinates and prefix
selection. Strict editor changes continue to refuse surrogate splits and absent
rows. Completion retains its existing clamping behavior for an existing row.
The shared raw-input coordinate matrix checks those distinct policies across
LF, CRLF, CR, CJK, emoji, empty text and out-of-range wire values.

### Measured projection work

An exact-parent comparison compiled both LSP sources against the same native
Rust dependencies on aarch64-apple-darwin with Rust 1.100.0. Eleven input
populations preserved model JSON and diagnostic JSON, including native parse
refusal, undefined speakers, invalid language codes and media-filename mismatch.
Three completion populations preserved the actual wire responses.

For 100 completion requests over 4, 32 and 256 utterances, protocol-line splits
changed from 1,100, 3,900 and 26,300 to zero. Completion allocation requests
remained equal. In the 256-utterance undefined-speaker population, related-header
lookup inspected four model lines once for the requested kind, compared with
512 visits across repeated lookup. Its 384 diagnostics required one fewer Rust
allocation/reallocation event and 3,072 fewer requested bytes after removing the
temporary finding-reference vector.

`DocumentAnalysis` remains 96 bytes on this target. The transient `LineCursor`
is 40 bytes, `CompleteLine` 32 bytes and `ResolvedColumn` 16 bytes. These source
borrow and completed-column payloads introduce no additional retained analysis
fields. The measurements cover Rust allocation requests and instrumented LSP
line/header traversal. They establish no end-to-end latency or process
peak-memory result.


## Positional shape and consumer ownership

MOR, PHO, MOD and SIN share immutable correspondence storage. Native producers
retain two domain-branded populations and generate rows on demand. Explicit wire
admission moves its row vector into a boxed observation carrying completed counts.
Blocked computation retains its finding and zero rows. Cloning a read-only result
carries its already-observed counts through the clone.

Phonology's state payload narrows after count admission. `MainSlots` retains the
source and observations. `CountMatchedPhonology` retains source, target, rows and
pause positions. A misplaced-pause owner moves the same context into diagnostic
completion. Its ordinal conversion consumes the existing pause vector, preserving
in-place collection opportunities on that error path.

`UtteranceDisplay` retains source and selected relationship payloads. Main-domain
rendering has one generic implementation with domain-specific associated types.
Native reference fixtures share their completed immutable analysis through
`OnceLock`. Mutable/session-changing work retains independent owners.

The [alignment diagrams](alignment.md#shared-positional-admission) show producer,
wire, pause and display transitions. Qualification reports distinguish retained
layout, allocation requests, relationship-row visits and actual native admissions.

### Positional ownership measurements

A source-bound comparison compiles the preceding model and parser with the
selected dependency set, then executes both versions over 17 native populations.
Those populations cover MOR, phonology and SIN references at 1, 16 and 128 copies,
plus eight authored count/pause diagnostic fixtures. Complete parsed model JSON,
alignment rows, findings and directional-query results agree in every comparison.

The largest reference populations produce these allocator observations during
alignment construction. An event is a Rust allocation or reallocation request,
and bytes are cumulative requested bytes.

| Population | Relationships | Allocation events before → after | Requested bytes before → after |
| --- | --- | --- | --- |
| MOR, 128 copies | 256 | 1,543 → 1,543 | 36,672 → 36,672 |
| Phonology, 128 copies | 1,024 | 1,680 → 656 | 144,000 → 103,040 |
| SIN, 128 copies | 128 | 262 → 134 | 29,504 → 13,120 |

For 100 bidirectional lookups at each relationship's last row, those populations
previously inspected 204,800, 256,000 and 102,400 rows respectively. The computed
lookup probe now inspects zero correspondence rows. Canonical source-content
selection and imported-row identity lookup retain their own traversals.

Each MOR, PHO, MOD and SIN alignment occupies 48 inline bytes. `AlignmentSet`
occupies 696 bytes on the measured 64-bit target. Imported PHO, MOD and SIN
relationships allocate one additional 40-byte observed-row owner during JSON
admission. That boxed payload retains supplied rows and observed populations
while keeping the shared inline representation bounded.

These observations cover Rust allocator requests in the named operations.
Direct C allocation, process peak memory and end-to-end latency have separate
measurement scopes.

### Markdown and GRA observations

A source-bound comparison loads all 322 authored error specs with the selected
Comrak dependency. Descriptions, CHAT rules and complete per-spec rendered pages
agree with the preceding implementation.

| Prose observation | Before | After |
| --- | --- | --- |
| Source-line inventories | 610 | 322 |
| Top-level node visits | 3,674 | 2,430 |
| Rust allocation/reallocation requests | 47,267 | 44,467 |
| Cumulative requested bytes | 17,838,617 | 17,188,923 |

GRA comparisons cover ten native populations and nine supplied sparse-wire
sizes. Complete native model JSON, row/finding wire data and populated-side
counts agree. For the 128-copy clitic population, instrumented source-level count decisions fall
2,560 to 512. One hundred cardinality queries per decoded relationship formerly
visited 256,000 rows and now visit zero. Import observes those populations once
at decoding.

`GraAlignment` occupies 56 inline bytes and `AlignmentSet` occupies 696 on the
measured 64-bit target. The selected boxed observation retains that bound.
An inline slice/count prototype occupied 64 bytes per GRA alignment. Imported
GRA now allocates a 32-byte observation owner. Tightening its decoded vector into
a boxed slice can also reallocate once. A supplied three-row array uses three
allocation requests and 256 cumulative requested bytes, compared with one and
128 previously. A four-row array uses two requests and 160 bytes, compared with
one and 128. These decode costs establish the retained constant-time queries.

Allocation counters observe Rust requests in the named operations. Native parser
C allocation, process peak memory and end-to-end latency have distinct scopes.

The shared cursor comparison also observes direct iterator operations on 1,024
imported rows for MOR, PHO, MOD and SIN, including a final row with two absent
endpoints. Previously `count()` and `last()` each made 1,025 pair lookups,
including exhaustion, and `nth(1023)` made 1,024. The source-bound range cursor
performs zero, one and one respectively. Maximal-index exhaustion performs zero
pair lookups. Returned row values and counts agree across all four domains.

The native five-row GRA clitic control also preserves its final `(4, 4)` pair.
Direct `count`, `last`, `nth(4)` and maximal-index exhaustion previously made
five row constructions each. The shared cursor performs zero, one, one and zero.
These are instrumented row operations with matching output values.
