# Validation

**Status:** Current
**Last modified:** {{git-dates:page}}

Model checks and accepted-document evidence govern processing stages. For the
error-code infrastructure (codes, sinks, severities, layers) see
[chat-core-errors](chat-core-errors.md); for the diagnostic UX standard see
[error-diagnostics-ux](error-diagnostics-ux.md).

All validation logic is Rust. `talkbank-model::validation` owns CHAT-core
validation. `talkbank-transform` composes parsing and consuming admission.

`SharedValidationRecord<State>` retains accepted or rejected outcomes for shared
readers. The LSP borrows rejected-model findings and computed relationships from
`SharedValidationFailure`. Repair consumes rejection into a draft and completes
construction admission before another validation attempt. The
[ownership chapter](../memory-and-ownership.md#shared-validation-outcomes)
describes the state-specific capabilities and allocation tradeoff.

### Consuming input repair

`ValidationFailure::into_rejection` classifies whether the failure permits
input repair. `RejectedChatFile` retains the original model and complete
validation record for inspection. Planning consumes it before application can
borrow a mutable draft. The resulting plan stays attached to that draft.

```mermaid
flowchart TD
    failure[ValidationFailure] --> rejection[RejectedChatFile]
    rejection --> planned[PlannedChatRepair of Plan]
    planned --> edited[ErrorFreeChatFile of EditedChatFile]
    failure --> tool[Retained intrinsic tool failure]
```

`plan` receives an immutable model and owned findings. `apply` receives the
matching mutable draft and plan, then completes recovery admission. Callback
errors return their error and abort the local attempt. A recovery refusal
passes its retained draft through the caller's `From<RefusedChatEdit>` error
conversion. The word-timing adapter uses its lossless `ReplacementFailure::Edit`
variant. The [word-timing graph](../wor-timing.md#rejected-model-repair-ownership)
shows how a complete candidate carries its source and receipts across these
operations and subsequent validation.

## Header evidence for whole-file validation

The located header walk records the preamble boundary and supplies the
same headers to three observations. Participant admission relates IDs
and qualified metadata only when one declaration is authoritative.
The language observation resolves one ordered declaration. The options
observation retains the selected conversation mode. These completed facts
build the utterance validation context while the located header sequence
continues to supply source geometry for ordering and payload checks.

```mermaid
flowchart LR
    lines["Document lines"] --> walk["Observe located headers once"]
    walk --> located["Header order and preamble boundary"]
    located --> structure["Ordering and header payload checks"]
    walk --> participants["Participant declaration and references"]
    walk --> languages["Language declaration observation"]
    walk --> options["Conversation mode"]
    participants --> context["Utterance validation context"]
    languages --> context
    options --> context
```

## Choose the boundary by the evidence needed

Successful parsing, a diagnostic pass and an accepted document are different
results. A mutable `ChatFile` may contain recovered structure; a sink-based
check does not turn that model into an immutable validity certificate.

| Need | Entry point | Result and boundary |
|---|---|---|
| Inspect findings on a retained parser source | `SourceParseAttempt::parse(...).into_report()`, then `SourceChatFile::report(...)` if it built a model | Retains intrinsic findings and the original byte extent through source-aware diagnostics |
| Inspect findings on an existing model | `ChatFile::report(coverage, sink, name)` | Streams diagnostics; does not consume the model or issue accepted-document evidence; never a verdict |
| Parse with optional checks | `talkbank_transform::parse_and_validate` | `ParsedChatFile`, retaining parse admission and the validation record for the selected phase |
| Align an admitted parse | `ErrorFreeChatFile::align` | `ErrorFreeChatFile<AlignedChatFile>`: every utterance's alignments computed, mismatches recorded for validation; never refuses |
| Retain both parse and model acceptance | `file.align().validated(rules, ..)` or `parse_error_free_validated` | `ErrorFreeChatFile<ValidChatFile>` with immutable model, parse warnings and complete validation record |
| Parse and retain model acceptance under a rule selection | `talkbank_transform::parse_validated_with_parser` | `ValidChatFile`, or retained parse/validation failure evidence |
| Complete an edit | `ChatFileEdit::admit` | Recovery-free `ErrorFreeChatFile<EditedChatFile>`, or a retained refusal candidate |
| Admit typed programmatic construction | `ChatFile::validate_construction` | Refuses a line that did not parse, then aligns and validates; checked construction, not parser-backed source provenance |
| Preserve admitted original bytes | `parse_source_with_parser(...).admit(...)` | `AdmittedSourceChat`, binding those bytes to their immutable model proof |

The combined parse-and-validation owner exposes `validation()` for policy,
transcript name and model findings, plus `warnings()` for parser findings.
Admitted owners are immutable. `into_editable()` consumes admission into
`ChatFileEdit`, which completes through `admit()` into a recovery-free
`EditedChatFile` payload. Completion withdraws stale source and derived runtime
evidence before any new admitted read capability is issued.

`observe_validation` (on an aligned file) retains an immutable `ValidationAttempt` with either the
accepted model or the rejected model and its findings. Parsing warnings stay
with both outcomes. Inspect `validation_result()` or consume
`into_validation_result()` when the caller needs the specific owning phase.
Diagnostic inspection can retain source metadata through this transition.

Raw release through the default parse owner's `into_document()` and either
validation outcome's `into_unchecked()` withdraws source and derived runtime
evidence. Use borrowed inspection when those facts are still needed. A released mutable
candidate proceeds through construction validation, or through timing
regeneration admission, which prepares unknown provenance the same way. A
refusal awaiting only its timing is better consumed by
`InvalidModel::into_timing_regeneration` (an `InvalidModel` is the
invalidity arm of `ValidationFailure::classify`), which keeps the observed
provenance. Its default-rule path reuses the retained report if the original
check observed speaker timing and media contradictions. Only an observed
untimed linked declaration (E544) becomes a pending requirement. A different
rule selection or a merge-deferral refusal requires fresh regeneration
admission, since the required findings may differ. The raw-input and
fresh-check routes share construction preparation
(`PreparedConstruction::of_raw`).

```mermaid
flowchart LR
    I["InvalidModel owns the complete refusal"] --> R{"Default rules with timing findings reported?"}
    R -->|Yes| O["Reuse the report and carry the media obligation"]
    R -->|No| C["Check the model with regeneration rules"]
    O --> A{"Applicable errors remain?"}
    C --> A
    A -->|Yes| F["Retain the refusal"]
    A -->|No| P["Admit with pending timing or complete validity"]
```

`validated` on the completed edit uses construction preparation. Its typed
entry knows metadata was withdrawn, while the general raw-model construction
entry still examines existing per-utterance provenance. Both paths share the
same prepared-owner validation and failure-withdrawal kernel. The resulting
`ValidChatFile` retains the selected policy, name, findings and computed results.

The required parse boundary forwards the producer diagnostics, rejects internal
failure independently of severity, rejects error-bearing or unbuildable parses,
then attempts model admission. Model admission owns its diagnostic collector:
a caller's `NullErrorSink` cannot turn rejection into success. Unknown or
recovered utterance provenance also refuses complete model admission. Ordinary
warnings are retained in successful `ValidChatFile` evidence. Admission checks
intrinsic diagnostic kind and counts Error-severity findings in one pass.
The rejected model then owns either the intrinsic tool failure, completed
findings with incomplete provenance, or completed findings with a nonzero
error count. CLI verdicts read the retained count. Transform adapters move the
admitted findings into their failure result.

A JSON import or programmatic model has no original source bytes to inspect
for E315. Its normal CHAT writer streams to a control inspector. The
inspector carries an underline prefix across writes until another scalar
completes it, and the final transition rejects a dangling prefix. Successful
admission holds no rendered document. A refusal renders the complete text
to report every forbidden character with the exact written excerpt.

There is one report on a raw model, `ChatFile::report(coverage, sink, name)`,
and it returns nothing: diagnostics, never a verdict. (The former
`validate_chat_file_with_options`, whose `Ok(())` meant either "valid" or
"skipped", is gone, as are the separate `validate`, `validate_with_rules`,
`validate_with_alignment` and `validate_with_alignment_and_rules` entry points.)
A verdict comes only from a proof: `Ok(ValidChatFile)`, or a
`ValidationFailure` whose `verdict()` (`Invalid` or `Undetermined`) every surface
reads. The validation runner decides a file's status this way, then applies its
presentation policy (`--suppress`) to what is shown only. A diagnostic's
severity is derived from its code's kind and is never changed for display.

For named inputs, pass `TranscriptName::for_path` to a named entry point;
`TranscriptName::Anonymous` intentionally omits filename-dependent checks such
as E531. Model validity does not establish source completeness, transcript/audio
fidelity or byte-preserving output. Editing consumes accepted-model evidence;
revalidate after mutation. Original-byte preservation needs the separate
source-bound carrier, not just a model with spans.

See [Library Usage](../../chatter/integrating/library-usage.md#parsing-and-validating-a-chat-file)
for maintained examples and the separate replacement-admission workflow.

## Frozen file facts and local scopes

`FileValidation` borrows one document and keeps its located headers together
with their validation context. Raw reports, header-only checks and aligned
validation enter through this scope. The declared-language outcome established
there feeds both ID and utterance checks.

The source scan assembles `ObservedHeaders` from the document's interleaved
lines. The first utterance fixes the boundary between preamble and body.
The order pass reads that boundary from the same located headers used by
the declaration and payload checks. It advances the visible prefix until
completion or the first interruption. The prologue cursor carries the
immediate predecessor for adjacency rules. Eight fixed occurrence slots
record absence, first occurrence or first repeated location. Duplicate
singletons stay with cardinality, and a malformed declaration still
occupies its written position.

Header payload checks receive only their diagnostic location.
A document header supplies its own location.
A detached header has no header-line location, but its participant
entries, language codes and comment bullets can use the caller's field
anchor. A comment bullet's own span takes precedence. Both routes use
the same payload checks.

```mermaid
flowchart LR
    line["Header in document"] --> site["Header check site"]
    model["Detached header and caller's field anchor"] --> site
    site --> header["Header-line findings"]
    site --> field["Payload anchor"]
    field --> payload["Participants, languages and comment bullets"]
```

The order pass records repeated participant declarations and advances
`GemState` from each located header. The participant join supplies the
ordered ID observations for header validation. Each observation owns
the result of its speaker lookup and, for a declared speaker, whether
this is its first ID. Finishing the gem state consumes its open scopes
and reports stranded openings.
Each begin carries the prior same-label location, when present, and two
still-open locations when it exceeded the simultaneous-range limit. The
validator reports E529 and E555 from those observations without revisiting
earlier headers. A matched `@Eg` closes only its own label. Navigation
uses that same completed pair.

```mermaid
flowchart LR
    header["Located gem header"] --> live["Live openings by label"]
    live --> begin["Begin with prior opening evidence"]
    begin --> limits["Report duplicate label or excess ranges"]
    live --> pair["Consume matching opening on end"]
    pair --> nav["Source navigation"]
    live --> finish["Finish and report remaining openings"]
```

The report keeps its existing rule order while avoiding two extra full
header scans and a temporary list of ID references.

The same located participant declaration feeds the utterance roster and
the metadata join. The first matching ID occupies the speaker's metadata
slot. Its occupied state supplies the duplicate finding when a later ID
names the same speaker. Role consistency borrows that same declaration.
Only written IDs without a matching slot use a separate duplicate set.
The validator consumes the join findings, and explicit metadata readers
materialize the borrowed participant views in declaration order. The
reference case changes the order of written IDs to exercise that join.

The join returns the original declaration together with its metadata
index. This lets `declared_speakers()` assemble a roster in one document
scan with a keyed metadata read per declaration. Each declaration is
visible even when its ID is missing. `get_participant()` looks up the
exact written code, and `participant_count()` reads the index length.
Both consume the join without creating a vector of views.

During full validation the participant join supplies each observed `@ID`
with the declaration it actually matched. Role checks read that entry
from the same borrowed speaker index, and language checks use the selected
language declaration. In the absence of an admitted roster, the located
IDs still reach language membership checks. Header-only callers consume the
join's own findings. The full report retains only the cross-header findings
until their reporting phase, releasing the header list before checking turns.

```mermaid
flowchart TD
    ids[Located ID observations] --> declaration{Roster admitted?}
    declaration -->|Yes| lookup[Read first declaration from speaker index]
    declaration -->|No| raw[Retain ID and location]
    lookup --> role[Compare roles from the bound declaration]
    lookup --> membership[Check each declared ID language]
    raw --> membership
    role --> findings[Report the retained ID findings in source order]
    membership --> findings
```

Cross-utterance marker balance walks main content once. Each marker is
classified into its feature family and supplied to that family's balance
state. An end closes the most recent opening with the same label in its own
family. Consuming the balances reports the unresolved markers using their
original source locations.

```mermaid
flowchart TD
    turns[Document turns] --> walk[Recursive content walk]
    walk --> select[Classify a scoped marker]
    select -->|Long feature| feature[Long-feature balance]
    select -->|Nonvocal| sound[Nonvocal balance]
    feature --> report[Report unresolved markers and original locations]
    sound --> report
```

File-wide timing checks and utterance precode checks share one turn scan.
The admitted language declaration supplies the same membership lookup to
IDs and turns. An indexed declaration builds its index on the first
reference. A recorded word interval remains a fallback until the first
main-tier bullet settles the media requirement. The validation phase can
then report a missing interval or carry it as an outstanding obligation
while the precode and timing rules finish the same document.

```mermaid
flowchart TD
    headers[Header observations] --> declaration[Bind media and language requirements]
    declaration --> ids[Check ID languages]
    declaration --> turns[Observe each turn once]
    turns --> media[Main bullet or word timing fallback]
    turns --> precodes[Undeclared precodes]
    turns --> timeline[Terminal and speaker timing]
    media --> report[Consume document findings]
    precodes --> report
    timeline --> report
```

`ValidationContextBuilder` owns unshared file configuration. Its consuming
`build()` transition freezes a `SharedValidationData` payload behind the
context's private `Arc`. Context clones share those immutable facts. Scope-local
methods set actual tier, span and diagnostic overlays on the cloned context.

```mermaid
flowchart TD
    document[Borrowed document] --> observed[Observe located headers and first utterance]
    observed --> structure[One structural pass over preamble and body]
    observed --> participants[Located participant declaration and metadata]
    observed --> media[First media declaration and linkage obligations]
    structure --> headerFacts[Cardinality, order, declarations and gems]
    participants --> join[Resolve each written ID once]
    join --> ids[Use speaker evidence for ID findings and role checks]
    join --> metadata[Retain declaration and keyed metadata together]
    metadata --> views[Project roster, exact lookup or count]
    participants --> configure[Build shared validation context]
    fragment[Explicit fragment configuration] --> configure
    configure --> context[Freeze roster, language and rules]
    headerFacts --> reported[Reported headers and their context]
    ids --> reported
    media --> reported
    context --> reported
    reported --> checks[Complete document checks]
    context --> tier[Local tier and word language checks]
```

Read file facts through `context.shared()`. Its `language_declaration()` returns
the actual nonempty declaration or its retained error, and no second reader
derives a default language from it: the language in force comes only from
`UtteranceBaseline`. Conversation conventions use `ConversationMode`, and rule selection
uses `RuleSelection`. `ConversationMode::from_flags` derives the mode from the
`@Options` flags themselves, and validators never ask whether a file "is CA":
each asks for the one `CaOptionEffect` it depends on through
`ConversationMode::has_effect` (E305 asks for `TerminatorRequirementWaived`,
the omission rules for `ParentheticalIsCaOmission`), whose table is the `CA`
flag's own. Configuration methods belong to the builder. Frozen facts
have private fields and expose immutable readers.

Complete document validation captures its actual headers and admits the
language declaration from that set through the same observer as
`ChatFile::language_declaration()`. The resulting owned facts survive the
utterance-computation phase. Header payload rules and complete-model admission
still run at their existing boundaries. Explicit fragment configuration supplies
input for those checks.

```rust,ignore
use talkbank_model::{DeclaredLanguages, LanguageCode, RuleSelection};
use talkbank_model::validation::{ConversationMode, ValidationContext};

let context = ValidationContext::builder()
    .with_languages(DeclaredLanguages::new(vec![
        LanguageCode::new("eng").expect("literal language"),
        LanguageCode::new("spa").expect("literal language"),
    ]))
    .with_conversation_mode(ConversationMode::Standard)
    .with_rules(RuleSelection::new())
    .build();
// Built with the primary in force; a scope with no language at all says so.
let word_scope = context.clone().with_tier_language(None);
```

The context's `tier_language` is the language in force, from one decision,
`UtteranceBaseline::of(precode, declaration)`: building a context seeds it with
the baseline of an utterance without a precode (the declaration's primary), and
the main tier replaces it with its own baseline (its precode, else that
primary). Word validation reads that field and nothing else, so it cannot
disagree with W780 or language analysis about which language is in force.
Whole-utterance switch detection reads the same baseline. See the
[language-switch dependency graph](../memory-and-ownership.md#one-declaration-through-switch-detection).

## Source extent through validation

The validation runner collects one producer's model and intrinsic findings in
`SourceParseAttempt`. A source model carries the exact byte length from that
parse. This lets a missing header point at actual EOF even when the parser
could only retain a prefix and discarded the last physical line. The source
extent survives alignment and rule checking. Native editor and repair
adapters collect the same evidence in `BuiltSourceParse`, during the call that
also produces their CST or incremental revision. Releasing a mutable model
consumes the original extent. A detached model report uses the last located
model line when available.

```mermaid
flowchart LR
    input[Original bytes] --> parse[SourceParseAttempt]
    input --> native[Native editor revision or repair parse]
    native --> built[BuiltSourceParse and its native artifact]
    built --> report[Recovered model, EOF and findings]
    built -->|Admit actual findings| admitted[Source model and EOF]
    parse --> report
    report --> sourcecheck[Source-aware diagnostic report]
    parse -->|Admit parse findings and model| admitted
    admitted --> align[Aligned model and EOF]
    align --> checks[Model checks]
    checks --> valid[ValidChatFile]
    checks --> rejected[ValidationFailure]
    report -->|Release mutable model| raw[Detached ChatFile]
```

A roundtrip treats the first serialization as a new source. Its own parse
findings must pass parse admission before the second serialization is
allowed. Failed reparse findings refer to the written bytes.

## Rule selection and alignment computation

Every validity proof covers alignment. The phase graph is parse, admit,
align, validate:

```mermaid
flowchart LR
  P[ParseProduct] -->|ErrorFreeChatFile::admit| A[ErrorFreeChatFile]
  C[raw ChatFile] -->|validate_construction: refuse unparsed lines| L
  A -->|align: total| L[AlignedChatFile]
  L --> O[Run validation with retained parse coverage and Phon findings]
  O --> D[Admit diagnostic kind and count errors once]
  D -->|complete, no errors| V[ValidChatFile]
  D -->|tool failure| I[InternalFailure]
  D -->|provenance incomplete| P2[Completed findings and optional error count]
  D -->|complete, at least one error| R[Completed findings, error count and timing evidence]
  I --> F[ValidationFailure]
  P2 --> F
  R --> F
  V --> A[AlignedUtterance borrows its turn and computed alignments]
```

`AlignedChatFile` is made only by aligning an admitted model, and it is the
only thing that validates into a `ValidChatFile`, so a proof records only its
`RuleSelection`. The alignment walk observes parse coverage and retains the
positions and diagnostics of utterances that have Phon findings. Validation
consumes those results in source order from the same immutable aligned
document.
On rejection, the model and its retained observations share the existing
boxed payload. The outer error value stays small when wrapped by a parse
attempt. Mutable release still withdraws the model's runtime evidence.
`ValidChatFile::aligned_utterances()` yields each turn in file order. A
successful `AlignedUtterance` borrows the turn and its already computed
`AlignmentSet`, so subsequent reads need no lookup or recomputation. If the
internal invariant breaks at the view boundary, the iterator returns that
turn as an error in its original position.

`AlignmentValidation` is a report's coverage, never a proof's.
`ReportCoverage` combines `RuleSelection` with it for reports
(`ChatFile::report`, `SourceChatFile::report`, `chatter validate
--skip-alignment`). `Structure` runs model checks without precomputing tier
alignments; `IncludeTierAlignment` aligns first, then runs the same check
sequence. Completed word-language analysis is requested through its separate
immutable owner. `Structure` is not a command to suppress every
alignment-related diagnostic: utterance validation still reports any alignment
diagnostics already stored in the model and performs tier-local checks such as
MOR content and WOR intervals.

`ParseValidateOptions::with_alignment()` enables validation as well as alignment
computation. By contrast, `with_strict_linkers()` only selects rules: it does not
turn a parse-only option into validation. Required-policy APIs have no
parse-only state. Unchanged-source admission uses its fixed default-rule,
tier-alignment policy rather than accepting a caller-selected weaker policy.

## Timing presence is not admission

The header observation keeps the first written `@Media` header for filename
validation. It also keeps the first declaration imposing each timing obligation.
Duplicate headers still fail validation, and their independent timing findings
retain the declaration that supplied each obligation.

`ChatFile::timing_evidence()` and media validation use the same timing search.
One pass over utterances keeps the first `%wor` interval as a fallback while
looking for the first main-tier bullet, including a nested internal bullet.
Finding a main-tier bullet finishes the search immediately. At the end of the
document, the search returns the held word interval or the observed absence of
usable timing. The result borrows the document's actual bullet. Full validation
still checks interval and alignment rules and gates output admission.

```mermaid
flowchart TD
    document[Read next authored turn] --> main{Parsed main-tier interval?}
    main -->|Yes| recorded[Return first main interval]
    main -->|No| fallback[Retain first word interval]
    fallback --> eof{More turns?}
    eof -->|Yes| document
    eof -->|No| final[Return word interval or observed absence]
```

## Severity posture

Complete admission distinguishes error-severity findings, warnings and internal
failures under the selected policy. A warning is not an error, but a recovered
model or a caller that discarded diagnostics cannot thereby claim valid source.
Inspect the rule definition and selected validation policy; there is no blanket
exemption making legacy `%gra` valid while checking only newly generated tiers.

Lower-level serializers can write mutable models without admission. Consumers
that require valid output must explicitly use and preserve the accepted-model
or source-admission boundary; an unvalidated write is not prevented merely by
calling a serializer.

## Verification

The commands are in [Developer Verification Checks](../../contributing/dev-checks.md)
and [Testing and Quality Gates](../../contributing/quality-gates.md); this page
does not duplicate them. Labels like `G0-G14` come from a predecessor workspace
and name nothing here.

The reference corpus is a synthesized regression signal, **not** a validity
authority; treating it as one leads someone to weaken a validator so a fixture
stays green. When a reference file fails, adjudicate tool versus data against
the rule and recorded decisions before changing either.

## Strict linker chronology

The default rule selection keeps the quotation and completion policy
opt-in. With `--strict-linkers`, a reverse pass reads each turn's linker
marks and terminator once. Per-speaker evidence carries the next turn's
quotation status, the first mixed ending in its quoted run, and whether
an attribution occurs later. The snapshot is made before the current turn
becomes part of that speaker's future.

A forward pass consumes those snapshots in transcript order. It reads the
previous turn by that speaker for quotation context and the previous turn
in the transcript for other-completion. Self-completion consumes an
interruption before the current turn's ending can create the next one.
Self-completion findings retain their reporting phase after the other
linker findings.

```mermaid
flowchart LR
    File["Complete file in line order"] --> Reverse["Reverse pass: classify marks once"]
    Reverse --> Rows["Turn with later same-speaker evidence"]
    Rows --> Forward["Forward pass: check earlier and later context"]
    History["Nearest prior turns and pending interruptions"] --> Forward
    Forward --> Advance["Advance history after inspecting the turn"]
    Advance --> History
    Forward --> Findings["Quotation and other-completion findings"]
    Forward --> Own["Report self-completion findings after the pass"]
```

The strict reference conversation exercises both quotation orders and
both completion linkers. Both parser backends revalidate it after CHAT
serialization. The JSON import is revalidated under the same strict
selection because the serialized model carries transcript content.

The strict reference journey uses `ValidChatFile::from_json_with_rules`.
It carries the same rule selection to the imported model's only validation
pass. The authored E352 control can serialize under the default selection
and demonstrates refusal when the importer selects strict linker checks.


## Utterance markup

One walk of the utterance observes underline and CA boundaries, and a
surface word's repetition stem. A word with only a lexical or phonetic
leaf has no markup to inspect. A structured word carries the remaining
obligations from its role. Interposed speech can affect underline
boundaries. A replacement has its own CA pairings.

```mermaid
flowchart TD
    Content["Utterance structure in source order"] --> Visit["Visit words and standalone underlines"]
    Visit --> Whole["Complete lexical leaf skips markup inspection"]
    Visit --> Surface["Unprefixed surface word tracks stem and markers"]
    Visit -->|Replacement or prefixed word| Markers["Track delimiters and underlines"]
    Visit --> Interposed["Interposed word tracks underlines"]
    Surface -->|Pronounced material outside a segment| Markers
    Surface --> Finish["Finish the utterance"]
    Markers --> Finish
    Interposed --> Finish
    Finish --> Pending["Report remaining underlines, CA openings and stem refusals"]
```

A stem obligation belongs to its word. Once pronounced material outside a
segment satisfies it, later leaves only contribute underline and delimiter
observations. An unmatched CA delimiter can still remain pending at the
utterance boundary. Findings retain the native
word or marker location and follow the established reporting order.

## Main-tier punctuation and spacing

One leaf walk validates consecutive commas, semicolons, comma licensing,
and the spacing of commas, pauses, prefixed words and free-standing separators.
Each leaf replaces the previous boundary with a located word, comma,
free-standing item, or a break in adjacency. Comma permission persists after
the utterance produces a spoken word or a pause, even across a break. The
authored word category supplies a typed written prefix to both validation
and CHAT serialization.

```mermaid
flowchart TD
    Turn["Main-tier content in source order"] --> Leaves["Observe each leaf once"]
    Leaves --> Evidence["Previous boundary and comma permission"]
    Evidence --> Leaves
    Leaves --> Retained["Retain findings with their source utterance"]
    Retained --> First["Report punctuation, comma and pause findings"]
    First --> Codes["Check bracket codes within each sibling sequence"]
    Codes --> Last["Report prefix and separator findings, then check the terminator"]
```

Bracket codes require their own sibling boundaries because a group's wrapper
cannot touch its own first word. Terminator spacing reads the last root item.
An unlocated comma can still violate the licensing rule, and an unlocated pause
can still license a later comma. Both need real source positions for spacing
findings.

## Dependent-tier validation

The structure pass reads tier identities in source order. Parsed and
retained-unparsed forms occupy the same slot for duplicate checks.
The observed morphology state distinguishes an absent declaration from
one the parser could not establish. The grammar inventory retains every
parsed `%gra` tier, including duplicates, for vocabulary and graph checks.
A retained unparsed `%gra` still requires a morphology declaration.

```mermaid
flowchart TD
    Tiers["Dependent tiers belonging to one utterance"] --> Inventory["Observe identity, declarations and typed payloads"]
    Inventory --> Early["Report duplicates, vocabulary, GRA requirements and local MOR/WOR checks"]
    Early --> Phon["Report Phon and alignment findings"]
    Phon --> Content["Consume the same utterance's pending content checks"]
    Content --> Late["Report retained non-time text, then unsupported tier labels"]
```

The second walk checks general tier content. Unsupported `%tim` text
carries its constructor's classification and location into the warning
phase. A parsed time and a tier with no body follow their own rules.
The full tier sequence is walked twice, while targeted checks use the
payloads observed in those walks.

## Known limitations

- **`%wor` word counts are not validated against the main tier.** `%wor` is a
  timing-annotation sidecar, so legacy files may carry `xxx`, fragments or
  nonwords in `%wor` without producing alignment errors. Timing consumers can
  request a typed binding. `Drifted` fails closed without making the legacy
  file invalid. `CountMatched` permits a canonical display-token comparison
  but exposes no timing slots. Only the later `Corroborated` state exposes
  timing, so a detectable same-count lexical edit also fails closed.
- **Some error specs have no validator yet.** `just spec-status` is the
  authority on which, and on how many; it derives the answer from the specs
  rather than from a count written in prose.

## Consumers outside this repository

chatter contains no ML-pipeline code. Downstream consumers embed these crates
and add their own gates, bug reporting and cache invalidation; how a given
pipeline reports a validation failure, and where it writes it, is documented by
that pipeline, not here.
