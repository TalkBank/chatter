# Parser Backends

**Status:** Current
**Last updated:** {{git-dates:page}}

TalkBank has two CHAT parser implementations. Both implement the `ChatParser`
trait and produce the same `ChatFile` model type, not necessarily identical
values or recovery results.

The native lexer accepts a closed `lexer::StartCondition` for full-file and
fragment entry points. Its source, cursor, marker, tags and internal numeric DFA
state are private. Public `COND_*` constants carry the same enum; `%wor` uses the
main-content condition. Numeric states cannot be injected, and callers cannot
replace the source or coordinates during iteration. This protects the lexer
boundary; it does not prove that every generated transition is panic-free.
The pinned generator emits a hard fault if numeric dispatch receives an
invalid internal state. Only the generated DFA block has the panic lint
exception. Start-condition admission and the surrounding lexer keep the
workspace lint.

Native MOR/GRA fragment input helpers own control-character admission. Their
checked-fragment state must be obtained before lexing; trait adapters admit the
document range and translate the helper's diagnostics once. A forbidden control
rejects the fragment before grammar parsing, giving one E315 per character
without duplicate reports or a secondary grammar error caused by that control.
This input admission does not certify morphology or dependency-graph validity.

Native text-backed dependent tiers retain a `TextTierLabel` admitted once from
an observed prefix. Empty labels cannot reach lowering. Dependent-tier lowering
is total over admitted entries, including retained recovery variants, so file
conversion maps every entry rather than filtering failed conversions. Separator
recovery and rejected-body provenance remain distinct from label admission.

Text-tier syntax diagnosis keeps the lexer-owned token selection and its
source together. A standalone fragment reads that selection directly. When
a file AST needs to retain the selected tokens after the lexer owner ends,
it takes one owned copy together with the original source. Refused selections
have no token-buffer materialization step.

Native plain-text dependent-tier lowering admits its ten supported labels into
`PlainTextTierKind` once. An exhaustive match consumes that kind to construct the
shared tier; it has no second string dispatch or impossible panic arm. Empty
content keeps the shared explicit empty state and the tier's identity.

## Equal backends, one shared model

Tree-sitter and re2c are peers. The Tree-sitter implementation was prototyped
first; that history gives it no ownership of CHAT semantics or the shared AST.
`talkbank-model` serves both parsers and their consumers. Both implementations
may drive changes to its types, constructors and recovery representations.

Native word lowering constructs `Word` directly from its shared structured
content. Cleaned text has one owner in the model; no native cleaning copy or
raw-text fallback seeds a temporary lexical word. Construction alone still
does not certify CHAT validity.

Native lexical words have one producer, consuming the lexer's complete rich-word
token. Standalone zero actions use a separate production with no lexical suffix
fields. Marker-only subtokens cannot be assembled into lexical words.

Native word categories are shared `WordCategory` values from grammar admission
onward; there is no native category enum or conversion table. Unknown rich-token
prefixes are rejected instead of being treated as an absent prefix.

Native word language suffixes are admitted by the rich-word producer and
retained as shared `WordLanguageMarker` values. Lowering does not split or
reinterpret unchecked suffix strings. Empty language segments are refused;
missing source data must never be manufactured as the legitimate ISO code `und`.
An explicitly authored `und` remains ordinary model data.

Native replacement carriers retain the complete source lexeme when their
ordered delimiters are admitted against the parser source. Orphan recovery
uses those exact bytes; it never reconstructs spacing from replacement words
when a conversion caller supplies a different source. Source mismatch remains
explicitly unlocated at that low-level conversion boundary.

The native word producer also admits shared `WordText` values and whole
`WordShortening`s (parentheses and a nonempty body of text and linkage
items) before retaining them in the word body. Empty lexical
segments reject; lowering copies the admitted values without unchecked text
construction. Marker lexemes and whole-word source slices remain available for
location mapping. This admission is non-emptiness, not whole-word CHAT validity
or a guarantee about model values constructed through legacy JSON recovery.

Native word-internal overlap points use `WordOverlapPoint`, which admits a
complete overlap glyph with an optional ASCII digit 1-9 and retains the exact
borrowed spelling, shared kind and decoded index together. Lowering adds the
location from the word-owned source without reparsing the index. This lexical
admission preserves index 1 for the shared model's semantic diagnostic; valid
indexed overlap points still require 2-9. The native AST inspection JSON keeps
its existing kind/spelling pair, and shared-model serialization is unchanged.

The native word-body scanner refuses an underline prefix without its begin/end
control discriminator as `WordBodyError::MalformedUnderline`. It never converts
that failed structural marker into ordinary word text. Complete rich lexer
words already exclude this shape; the direct scanner API preserves rejection
as well. This boundary is distinct from full-file CHAT validation.

All rich-word lexer rules extract their body from the same `w_body` production,
including the malformed-suffix recovery rule. Its shortening atoms contain
nonempty text and a closing parenthesis; its underline atoms contain both
control characters. Word-text atoms exclude those structural characters, so
they cannot introduce partial shortenings or underline markers. The scanner's
fallible API remains necessary for independently supplied bodies. Admission
here does not certify suffixes, annotations or whole-word validity.

Both backends lower word pieces through the shared `WrittenWordBodyBuilder`,
which refuses two appends whose written form would read back as something
else: text beginning with an index digit right after an unindexed overlap
point (`⌈` then `2er` is written `⌈2er`, read as `⌈2` then `er`), and a
lengthening right after a lengthening (`::` is one run). Neither scanner
produces them: the native scanner's `OverlapSpelling::read` takes a following
`1` to `9` into the point and `LengtheningRun::take_prefix` takes the whole
run, and Tree-sitter's `overlap_point` and `lengthening` tokens are the same
maximal shapes. A refusal is therefore a backend defect, handled the same way
by both: reported (Tree-sitter's tree-fault diagnostic, the native
conversion's `InternalError`, threaded with the main tier's sink) and the
piece left out. Where the native parser lowers a word inside a combinator with
no sink (an `&*SPK:` word, a `%wor` word), the defect faults that token.

Native CA marker carriers retain shared `CAElementType` and `CADelimiterType`
alongside their source lexemes. Character scanning uses the shared generated
symbol registry; lowering only adds location to the retained kind. There is no
second native CA vocabulary or semantic conversion table.

Stress and overlap carriers likewise retain shared `WordStressMarkerType` and
`OverlapPointKind`. Word-internal, standalone and bracketed lowering use those
kinds directly; observed overlap indices and source lexemes remain separate
evidence and are not replaced by defaults.

The shared model already represents some malformed and recovered input; a model
value is not a validity certificate. When either parser needs another meaningful
state, consider extending the shared model rather than treating its current
shape as fixed or creating a parallel semantic AST. Preserve the distinction
between recovered data, producer failure and validated data in those types.
The [no-defaults/no-sentinels principle](chat-model/chat-model.md#no-silent-defaults-or-sentinels)
is mandatory: neither parser may invent plausible model values to make
lowering total. Explicit recovery states retain uncertainty; failed lowering
must propagate failure instead of creating spurious diagnostic cascades or
silently corrupting output.

Backend-specific tokens, CST views and parser-progress carriers are appropriate
when they retain parsing mechanics or syntax evidence. A duplicate semantic tree
needs a concrete justification: which information cannot the shared model
represent, and why should the shared model not be extended to represent it?
Remove redundant intermediate types and conversions when the shared model fits.
Validation's `ParticipantRoster` reads current declaration headers independently
of the participant metadata join. Missing ID metadata does not erase a declared
speaker. It distinguishes absent, empty, repeated and unscoped declarations;
repeated or unscoped declarations cannot justify an undeclared-speaker finding.
The shared metadata join supplies diagnostics to model validation as well as
parsing, so JSON import does not erase missing-ID errors. Its borrowed plan
materializes owned metadata only when a producer requests that map. A birth
header's declared speaker remains known even when its ID metadata is missing.
Both parsers retain a role-less declaration as shared `ParticipantDetails::MissingRole {}`.
The observed code remains declared, while E513 survives model validation and JSON
round-tripping. Neither backend borrows a role from ID metadata. Single-entry
fragment APIs reject this incomplete syntax. Structural participant-header
recovery instead retains `UnparsedParticipants` source: recovered token fragments
cannot become speaker identities. Both backends use the same declaration admission,
which also rejects competing headers before roster access or metadata joins.
Tree-sitter also retains a document-level recovery region as `UnparsedMor` or
`UnparsedGra` when generated prefix and separator nodes identify it and its
source directly follows an utterance. Internal line breaks must belong to
observed typed continuation nodes. Immediate and header-dependent lowering both
carry that evidence. Recovery is not attached across a header or without an
owning utterance; regions spanning independent lines remain unclassified. No
tier identity is inferred by reparsing ERROR text. Alignment remains
conservatively tainted, and sanitization refuses the retained raw tier.

Native ID bodies produce the shared `IDHeader` directly. File and full-header
fragment parsing use that same construction path. An empty language field
remains observed absence for E510; empty elements within a nonempty list reject
instead of being filtered away. File recovery preserves the original rejected
ID header as `Header::UnparsedID`, while the ID fragment API rejects it.
Tree-sitter uses the same recovery state when its typed ID fields reject.
The state retains original source through JSON and remains invalid. An unreadable
ID cannot prove that a declared speaker lacks metadata, so the shared join withholds
missing-ID diagnostics while such evidence exists. Readable orphan-ID and birth
checks still apply. No speaker or demographic value is inferred from raw recovery.
Sanitization refuses unparsed IDs because their demographic fields are unavailable.
Speaker mapping, rediarization and merge share a `SpeakerRewriteInput` admission
boundary: one readable participant declaration and no recognized unparsed IDs.
They refuse before rewriting, including for models imported from JSON. The public
`SpeakerRewriteError` distinguishes declaration failure from unreadable ID metadata.
This admission is narrower than full CHAT validity and does not infer identities
from raw text.

Native media bodies also construct shared `MediaHeader` values directly. The
field grammar consumes the filename, modality and optional status once, trimming
whitespace before the first comma. Rejected
structure retains the original header as unknown; conversion does not rescan
fields or invent omitted values.

Every other native header family is lowered in the same line parser, from the
lexer's tokens and the original header slice, straight to the shared `Header`;
there is no native header AST. Rejected lowering uses that slice, including the
header name and separator but not the line terminator, in the shared
`Header::Unknown` recovery representation, with the shared
`MALFORMED_HEADER_CONTENT` reason when the body was unreadable. A content line
holding any token the lexer marked malformed is refused before a body reader
runs, structured kinds included, so structurally malformed headers cannot be
lowered as partial parsed metadata. This preserves rejected
source through CHAT rendering and JSON without creating another semantic AST.

Native text, MOR, GRA, PHO and SIN parsing now construct shared values directly.
Pauses are shared values at grammar admission. The lexer-issued payload and full
parenthesized extent supply their duration and location; main and bracketed
conversion retain that same value without a native pause-kind enum.
Main-tier separators are shared values at grammar admission, with required source
placement. WOR uses the same separator grammar and shared rendering; nested
conversion retains the admitted value without a second kind/spelling table or
an unlocated fallback.
Main-tier terminators are also shared values at the grammar boundary, using the
same source-located parser as MOR and WOR. The native tier body cannot store an
arbitrary token in that slot, and conversion cannot silently discard it. The
line-phase classifier and grammar construction share one lexical dispatch table
of shared-model constructors. No native terminator-kind enum or second conversion
table remains. Each constructor requires a real span; a token outside the supplied
source is rejected instead of becoming an unlocated terminator.
PHO compounds are assembled from their first admitted segment; PHO/SIN groups
require content before construction. Every PHO/MOD word is built through the
model's validating `PhoWord::new` in both backends, and a recovered group or
item in a Tree-sitter PHO/MOD tree refuses the whole tier
(`PhoTierFailure`): no word is invented from a damaged group's source text
and no tier is built from part of a body. Their fragment APIs return explicit
ParseOutcome rejection instead of substituting an empty tier. File-tier
locations are supplied by the admitted line, and fragment locations are rebased
only at the public API boundary. GRA's
numeric admission rejects unrepresentable fields instead of inventing indices
or ROOT heads. Both file parsers preserve rejected PHO/MOD/SIN tiers as
`UnparsedPho`, `UnparsedMod` and `UnparsedSin`, retaining original source rather
than dropping the tier or relabeling it unsupported. These shared recovery states
remain invalid after JSON import and withdraw only their own alignment trust.
Redaction and splitting drop them; the tier-replacement helper updates the matching slot.
Native WOR parsing also constructs shared items and tiers directly, using the
admitted file-line extent or fragment extent at construction. Word conversion
still consumes the native word representation. Unsupported word shapes reject
instead of producing empty words; language and terminator admission cannot
silently omit an observed field. Both file parsers retain rejected WOR as `UnparsedWor`, with exact original
source, tier identity and model-owned invalidity through JSON. Tree-sitter's
source admission retains separator and available body geometry before semantic
lowering; rejection returns that same source owner for raw recovery. A known
body span therefore survives rejection, while an unavailable newline boundary
remains unknown. Source geometry is not serialized as parser evidence. Raw WOR is not
parsed timing evidence. Replacement updates its slot; redaction and splitting
drop it. The native file path never reparses reconstructed text. Standalone word parsing leaves scoped annotations unconsumed, so annotated
WOR rejects without loss. Bare actions cannot become empty words. Unassociated
or duplicate timing bullets likewise retain the complete tier as raw recovery.
Top-level MOR/GRA recovery has a different source contract: surviving typed
prefix and separator nodes admit raw retention from an ERROR region, without a
complete dependent-tier envelope or selected newline. Its body geometry remains
unknown; the ERROR endpoint is not promoted to a body boundary.
Both file parsers preserve a rejected GRA tier as
`DependentTier::UnparsedGra`, with its original source and position. This
recovery variant survives JSON, remains invalid without source locations, and
cannot be consumed as a parsed dependency graph. Regeneration replaces its
original slot; redaction refuses it because unparsed text is not known to be
nonlexical.

GRA lowering starts with the first required relation's actual outcome.
`GraLowering::finish(location)` consumes that state into
`ParseOutcome<GraTier>`. An admitted tier carries a nonempty relation
sequence. A later successful relation cannot undo rejection.
There is no partial `GraTier`, completeness flag or intermediate receipt to
lose during JSON serialization. The source-bound Tree-sitter API distinguishes
`CstFailure` from `ParseOutcome::Rejected`; the re2c API returns the same shared
outcome. Ordinary builders and JSON still do not certify source origin or CHAT
validity. They admit the same nonempty relation sequence before the graph
enters validation.

`WriteChat` now uses destination-specific errors, with an `Infallible` sink for
owned-string helpers. GRA rejection still occurs before a serializable model
exists: output-sink failure is not a domain rejection mechanism. See the
[rendering boundary](chat-model/chat-model.md#serialization).

The current CLI default, incremental-editor integration and measured coverage
are implementation and qualification facts. They do not establish a hierarchy
between the parsers or make either implementation a specification oracle.

The `--parser` flag selects the backend at the CLI boundary; everything
downstream consumes the shared model API. Backend differences remain observable
in supported input, diagnostics and recovery:

```mermaid
flowchart TD
    cli["chatter validate --parser &lt;backend&gt;<br/>(ParserBackend enum,<br/>chatter cli_types.rs)"]
    sel{"which backend?<br/>(ParserKind,<br/>talkbank-transform<br/>validation_runner/config.rs)"}
    ts["TreeSitterParser<br/>(talkbank-parser:<br/>GLR, incremental)"]
    re2c["Re2cParser<br/>(talkbank-parser-re2c:<br/>re2c DFA + chumsky)"]
    trait["ChatParser trait<br/>(talkbank-model<br/>parser_api/chat_parser.rs)"]
    model["ChatFile<br/>(shared model type;<br/>backend-specific recovery)"]

    cli --> sel
    sel -->|"tree-sitter (default)"| ts
    sel -->|"re2c"| re2c
    ts -->|"implements ParserBackend"| trait
    re2c -->|"implements ParserBackend"| trait
    trait --> model
```

In the validation runner, `ParserDispatch::new(kind)` (in
`validation_runner/worker.rs`) constructs the selected backend. The private
enum does not itself implement `ChatParser`: its inherent streaming adapter
matches the variant for each file. Both variants call the shared trait file
method at offset zero and preserve
`ParseOutcome::Rejected`. Rejection never creates an empty replacement model:
the runner skips model validation, serialization and cache admission. Producer
faults remain internal failures; ordinary rejection remains invalid even when
presentation settings suppress its diagnostics. If a rejecting producer reports
no error, the runner reports the missing model explicitly. A rejected roundtrip
reparse is a distinct failure, with no fabricated second serialization or diff.
Other consumers can use the trait directly.

## The shared `ChatParser` trait

### Backend compatibility mandate

This section is the authoritative policy for re2c/tree-sitter compatibility.

**Non-goal: identical errors.** It is unimportant for the two backends to
report identical errors. Codes, messages, counts, order, places and recovered
content may differ, and no work, test or harness check should aim to make them
match. The requirements are model identity and verdict agreement. Critical:
for every valid CHAT file both backends produce an identical shared data model.
And every invalid file is reported as invalid by both.

Backend measurements and regression baselines record evidence; they do not
override this contract.

Both implementations must pursue the same independently justified CHAT syntax,
meaning and validity rules **idiomatically within their own architectures**.
Neither parser is an oracle for the other. For supported valid input, the two
backends must produce identical shared data models; their internal
representations (CST, AST, lexer tokens) need not match.

The re2c backend is important for **1.0**. Both backends must build identical
models for valid input and reach the same verdict on every input: when one
reports an error through a supported API and validation policy, the other must
report some error too. A warning alone does not satisfy this requirement. An internal tool failure is failed measurement, not proof
that a CHAT fault was detected. Diagnose concrete tree-sitter defects against the
specification; a difference does not authorize ignoring its error.

The verdict check runs in both directions. Neither backend has authority over
the shared model, and neither is exempt from independently justified syntax
and semantic rules.

For developers, these are mandatory constraints:

- Use re2c lexer states, rich tokens, parser-owned recovery and typed,
  source-bound evidence. Use typestate, ownership and validated constructors
  to preserve admission and recovery distinctions.
  The raw-token main-tier, dependent-tier and header grammars and their
  token-to-grammar classification helpers are internal. Terminator dispatch
  requires an actual token discriminant; absence belongs to its calling parser.
  Public `ChatParser` methods and input-based helpers lex the supplied string
  before invoking them. A caller cannot pair handcrafted token fields with an
  unrelated source through a second public grammar route. Public token
  inspection is separate from admission of source-bearing parse results.
  The lexical input owner distinguishes a byte from end-of-input; the generated
  DFA uses a checked EOF rule. Embedded or trailing NUL bytes become error
  tokens and do not truncate the token stream. Callers must not append NUL
  padding. Shared parser-level control validation remains a separate policy.
  Retired tier labels use the opaque text path, even when their payload resembles
  morphology. `%trn` cannot select the `%mor` grammar or acquire its label during
  lowering; E605 judges the preserved unsupported tier.
  Former x-prefixed Phon labels use the ordinary `UserDefined` path and retain
  their text without acquiring structured Phon payloads, validation or alignment.
  Raw content-item and terminator-token conversion helpers are internal too:
  membership of a lexeme in the source does not certify its token kind or
  independently supplied payload. Public conversion consumes parser-owned
  word, tier, header and file values; inspecting or constructing a raw item
  does not create a second lowering path.
  Interposed speech consumes the ordinary word producer after a located
  `&*SPK:` prefix. Prefix and word must be adjacent in their original source.
  The resulting shared `OtherSpokenEvent` owns a `Word`, so no raw payload
  bypasses word admission or model validation. The structural view keeps it
  an interposed leaf rather than a main-speaker alignment word.
  Long-event and nonvocal markers enter the shared model with distinct checked
  label types. Their common alphabet comes from the symbol registry, used by
  both grammars, the constructors and JSON schemas. Native conversion preserves
  these admitted, located values without reconstructing labels from raw text.
  Non-speech events also enter the shared model in the parser. `EventType`
  admits a nonempty descriptor using the registry-owned event character class;
  model builders and JSON import use the same boundary. Annotation chains carry
  the located shared `Event`, eliminating raw-description reconstruction during
  conversion. Open project-specific labels remain supported.
  The native line machine admits nonempty lexer regions before deriving
  diagnostic extents, header provenance or dependent-tier body geometry.
  Each region retains its original tokens, spans and source together;
  consumers do not accept an independent source or token-index range.
  Whitespace-item inspection uses the same admission; a valid empty region
  produces no items without inventing a source position.
  Invalid region selection is an internal producer fault, not invalid CHAT.
  Text-tier diagnosis and participant parsing consume `LocatedTokens`, selected
  once by that lexer owner. The selection retains token/span slices with their
  diagnostic source; a legitimate empty body remains distinct from an invalid
  range. Whole-stream inspection takes no caller-supplied indices. Nonempty
  region admission reuses the range-selection edge and the source partition
  established during collection.
  File and dependent-tier dispatch share an iterator-backed `TokenCursor` from
  that lexer owner. Observed tokens carry their original spans and source;
  callers cannot set the cursor position or index a token through it. Peeking
  preserves progress, newline consumption is conditional, and exhaustion is
  represented by absence. Fragment completion uses the same cursor state.
  Regions retain an admitted `SourceSlice`: byte bounds and UTF-8 boundaries
  are checked before the slice exists. Header recovery and dependent-tier
  lowering reuse its original bytes and coordinates without accepting a new
  source. Public raw range reads use fallible `SourceText::slice`; admitted
  slice accessors cannot panic on an independently supplied range.
  Located main tiers retain the admitted source slice alongside their syntax
  and locations. Main-tier and utterance conversion derive source from that
  owner; public callers cannot replace it with an unrelated buffer.
  Located headers likewise retain syntax, source and separator in one owner.
  Native file access is read-only, with a consuming line accessor for fragment
  admission; header lowering no longer accepts an independently supplied source.
  Native utterances expose `main_tier()` and `dependent_tiers()` as borrowed
  views. Their grouping is fixed by the line machine, so taking ownership of a
  parsed line does not permit replacing its main tier or editing the dependent
  sequence before lowering. This preserves observed grouping, not CHAT validity.
  Dependent-tier entries also seal payload, separator, body geometry and source;
  lowering accepts the entry as a unit. Rich words admit their original slice
  before construction. Word and annotation lowering derive that source, and
  the word span is always present rather than re-discovered through an optional
  foreign-buffer lookup. These owners do not certify arbitrary hand-built token
  streams or independently constructed non-word content.
  These boundaries do not establish whole-parser panic freedom or every span policy.
- Native lexical words consume rich tokens whose body has a grammar entry.
  Marker-only subtokens reject rather than becoming lexical words. A separate
  zero-action production consumes its source-bound marker and annotations;
  actions never own word suffix fields. Word-only consumers receive
  `WordWithAnnotations` directly, without filtering general content items.
  Shortening, stress and lengthening are decoded from rich word bodies. The
  lengthening-run type owns prefix scanning and returns its untouched remainder;
  a rejected run is never replaced with ordinary word text.
- Do not emulate tree-sitter's CST, MISSING nodes, recovery traversal or
  recovered model shape merely to satisfy an equality test. Do not add a
  parallel parser, reparse reconstructed text, or scan raw input after parsing
  to manufacture another backend's diagnostics.
- Report the fault the available evidence supports, at a truthful source
  location. Preserve useful content where sound, but never fabricate valid
  structure, discard faults silently, or treat a recovered result as valid.
  A broader honest diagnostic is preferable to invented specificity.
- Adjudicate differences as a semantic defect, an incomplete implementation,
  or an acceptable architectural difference. Missing required error detection
  remains a 1.0 blocker, including for features still under development.
  Retain valid controls and invalid-input rejection tests. Do not weaken a
  CHAT rule or exempt a missed error to make a comparison pass.
- Exact diagnostic codes, wording, counts, ordering, rejection stage and
  recovery output are **not cross-backend requirements**. Fix an inaccurate
  diagnostic for its user impact, not because the other backend differs.

For users switching `--parser`:

| Aspect | What to expect |
|---|---|
| Supported valid CHAT | The intended meaning and shared-model semantics should agree. A disagreement needs investigation. |
| Invalid input | Diagnostic detail, number, order and highlighted recovery region may differ; identical error reports are not promised. |
| Recovered content | Partial models and retained fragments may differ. Recovery is not validity and is not a portable data-repair contract. |
| Current limitations | Known missed errors are defects blocking the 1.0 detection contract, not experimental exemptions. Finite passing comparisons do not establish specification completeness. |

Tree-sitter is currently the CLI default and incremental LSP backend.
Consumers must not depend on cross-backend diagnostic identity or
interchangeable recovered output. Report concrete validity or semantic
disagreements with a minimal input and parser version; a diagnostic difference
alone does not establish a bug.

The same verdict on every input is a 1.0 acceptance condition; full diagnostic or
recovered-model equivalence is not. Tree-sitter remains the default and the
incremental LSP backend. The re2c requirement does not waive truthful diagnostics
or authorize architecture-distorting workarounds. Retain valid controls and
isolated invalid variants so an unrelated error cannot conceal a missed fault.

For an unannotated angle group, re2c retains its native `Group` and emits a
missing-required-element error over the containing main tier's lexer region.
It does not invent a retrace marker. The same dispatcher serves the sink-bearing
file, utterance and main-tier APIs, including nested groups. A retained bare
group is recovery content, not proof that its original source was valid.

### API shape

`talkbank_model::ChatParser` is the parser-agnostic API for every
granularity: whole files, headers, utterances, main tiers, `%mor`/`%gra`
and the other dependent tiers, down to single words and relations. Each
base parse method takes `(input, offset, errors)` and returns a `ParseOutcome`;
context-aware methods additionally take `FragmentSemanticContext`. Diagnostics
stream through the caller's `ErrorSink`.

Neither backend implements `ChatParser` itself. Each implements
`talkbank_model::ParserBackend`: the whole-file parse (`lower_chat_file`)
and one lowering per fragment construct (`lower_header`, `lower_main_tier`,
and so on). `ChatParser` has one implementation, a blanket one over every
`ParserBackend`, so no backend can supply its own entry point. Each fragment
entry point runs the backend's lowering through one shared admission,
`FragmentFindings::admit`:

- the lowering reports into a `FragmentFindings`, which forwards every
  diagnostic to the caller's sink and records whether any was an error. It
  has no public constructor, so a lowering never holds the caller's own sink;
- a value lowered past a reported error is refused (`ParseOutcome::Rejected`),
  its error already in the caller's sink;
- a warning never refuses, on either backend: a lowering forwards every
  diagnostic, warnings included, on success as on failure, and no lowering
  judges its own value. The admission is the one place that decides;
- a lowering refuses a value for its shape (no utterance, two tiers, text
  outside the header line) through `FragmentFindings::refuse`, which reports
  the reason only when the lowering reported no error: after one, the shape
  is that error's consequence, and a second diagnostic would be a cascade.
  Tree-sitter's wrappers that hold a plain sink keep the same rule with a
  local `TierFindings`;
- a header fragment is one line and at most one line ending on both
  backends (`FragmentLine`, shared): whitespace before the `@` or a blank
  line after the header refuses the fragment with E600. Trailing spaces or
  tabs after the content are read by each backend's grammar, alike in a
  fragment and a whole file: admitted on `@Languages`, `@Media` and
  `@Options` (the grammar's `header_trailing_space`) and as part of
  free-text content, and reported as E316 after a header with no content,
  a single value (`@Number`, `@Recording Quality`, `@Transcription`,
  `@L1 of`) or a structured body. The cross-backend test
  `fragment_backend_agreement` pins this for every header kind.

So a fragment entry point returns `Parsed` only for a fragment whose parse
reported no error, on either backend. A fragment has no enclosing model
that could record a recovery, which is why the recovered value is not
handed back; recovered content is inspected through the whole-file parse,
whose read-only `LenientChatFile` keeps the records. `Parsed` still proves
only that the parse reported no error, not that the fragment passes
validation run later. The two traits are generated from one list of entry
points (`fragment_entry_points!` in `parser_api/chat_parser.rs`), so an entry
point cannot exist on one and not the other.

```mermaid
flowchart LR
    caller["caller: parser.parse_main_tier(input, offset, errors)"] --> admit["FragmentFindings::admit<br/>(talkbank-model)"]
    admit --> lower["backend lowering<br/>ParserBackend::lower_main_tier"]
    lower -->|"diagnostics"| findings["FragmentFindings<br/>forwards and records errors"]
    findings --> sink["caller's ErrorSink"]
    lower -->|"ParseOutcome"| verdict{"any error reported?"}
    verdict -->|"no"| parsed["Parsed(value) or Rejected, as lowered"]
    verdict -->|"yes"| rejected["Rejected"]
```

`ChatParser` is the only public fragment API on both backends. Tree-sitter's
input-relative lowerings (word, main tier, utterance, header) and re2c's body
parsers (`%mor`, `%gra`, `%pho`, `%sin`, text tiers, relations, MOR words,
participant lists) are crate-private, so no public route reaches a lowering
without the admission. Tree-sitter has no public tier lowering over a CST
node (the former `api::tiers` functions, which took a `SourceBound` from the
public `parse_source_incremental`, are gone). re2c's native AST, its
conversion to the model (`dependent_tier_to_model`, `word_from_parsed`) and
its AST parse are crate-private: its public `parser` module keeps only
`parse_chat_file_to_model`, which runs the whole-file funnel, so no caller
gets model values from a parse whose diagnostics were dropped.

`DocumentLines` observes the options as it receives the actual emitted
headers. The parse funnel applies CA omission normalization once and
retains the completed work with the read-only file. `SingleUtterance`
takes the only turn and its document context through coordinate
projection. The last options header supplies the default fragment
interpretation. If an earlier CA header caused normalization, an
explicit caller CA context can reuse that work too.
The authored construct tests use the implicit entry point and the explicit
Standard and CA modes. Each peer comparison supplies the same admitted mode
to both parsers.

Tree-sitter probes standalone utterance input for a complete CHAT document.
A complete document carries that same source-bound tree into file lowering.
Lexical findings are read from the tree's original bytes and reported in the
caller's coordinates. When the input is a bare utterance, the second envelope
reuses the admitted caller range and gets a tree of its own. Both paths use
the ordinary file lowerer before extracting the single turn. The reference
corpus exercises complete-document input through both fragment APIs with a
CA omission, a language precode and a timed `%wor` tier.

```mermaid
flowchart TD
    input[Admit caller source] --> probe[Parse probe into a source-bound tree]
    probe --> shape{Complete CHAT document?}
    shape -->|Yes| observe[Record lexical findings from the bound source]
    shape -->|No| wrap[Reuse the caller range in a synthetic document]
    wrap --> parse[Observe and parse the synthetic document]
    observe --> lower[Lower the file from its own tree]
    parse --> lower
    lower --> turn[Extract a single turn and rebase to the caller]
```

```mermaid
flowchart TD
    lines[DocumentLines observes emitted options] --> finish[Parse funnel applies document omissions]
    finish --> file[Read-only file with completed omission context]
    file --> extract[SingleUtterance retains the context]
    caller[Caller conversation mode] --> effect
    extract --> effect{Does effective context select CA?}
    effect -->|Yes| done{Already normalized?}
    done -->|Yes| release[Release the turn]
    done -->|No| normalize[Interpret omissions under the caller mode]
    normalize --> release
    effect -->|No| standard[Check for context-dependent shorthand]
    standard -->|Ordinary shortening or no shorthand| release
    standard -->|Requires CA| refuse[Report the location requiring CA]
```

Do not confuse this trait file method with Tree-sitter's single-argument
inherent file method, which returns `ParseProduct`. That product is owned by
`talkbank-model` and re-exported by `talkbank-parser` for existing callers.
`ParseProduct::parse(&parser, source)` collects a whole-file product through
either backend's `ChatParser` implementation. The transform crate's
`parse_validated_with_parser` and `parse_source_with_parser` accept that shared
trait; their admission and refusal policies are identical for both backends.
The optional-validation `_with_parser` and `_named` APIs also accept the trait.
Their ordinary and streaming-recovery policies remain distinct, as described
in the [library guide](../chatter/integrating/library-usage.md). Shared
`ParseProduct::parse_streaming` forwards and retains diagnostics without
inventing a model for a rejected parse.

`ErrorFreeChatFile::admit` consumes that original batch. Its one pass checks
intrinsic failure and records the first error-severity finding and its count.
An internal refusal keeps the available model beside its one diagnostic
owner. A completed refusal retains the original findings in its parse
product. Only completed warnings together with a built model can advance
to structural recovery admission.

```mermaid
flowchart LR
    product[Parse product owns findings and any model] --> checked{Inspect the original findings}
    checked -->|Internal failure| failed[Retain the model and failed diagnostic batch]
    checked -->|Input error| refusal[Retain the refused parse product]
    checked -->|Warnings only| built{A model was built}
    built -->|No| refusal
    built -->|Yes| recovery[Check structural recovery before granting writer access]
```

Production callers match both `ParseProduct` variants. Fixture extraction that
panics on `Unbuildable` is an explicit `ParseProductTestExt` import from
`talkbank-parser-tests`, not an inherent method of the runtime model. It discards
diagnostics only for tests that deliberately retain a recovered model;
`strict_parse` in the same support module applies the separate strict diagnostic
policy. Neither helper certifies CHAT validity.

Downstream consumers should bind on the trait, not on a concrete backend:

```rust,ignore
fn analyze<P: ChatParser>(parser: &P, text: &str) { /* ... */ }
```

selects the backend with one generic bound, including cross-target setups
(tree-sitter natively, pure-Rust re2c on wasm, where compiling
tree-sitter's C runtime is undesirable). No facade or cfg-gated dispatch
module is required merely to express that generic bound. Target-specific
dependency selection still belongs to the consumer. The `wasm` job in
`ci.yml` is configured to run `just wasm-check` for `talkbank-model`,
`talkbank-lexer-re2c` and `talkbank-parser-re2c` on pushes and pull requests
targeting `main`.
That is a compilation check for `wasm32-unknown-unknown`, not execution in a
browser or a current successful CI receipt.

Two notes on the trait's shape:

- The trait has generic methods (`errors: &impl ErrorSink`), so it is not
  dyn-compatible; runtime backend selection uses a small enum such as
  `ParserDispatch` rather than `Box<dyn ChatParser>`.
- Both backends override the context-taking lowering for words, main tiers
  and utterances; other constructs inherit `ParserBackend`'s
  context-ignoring default. Do not infer that every fragment applies every
  context field. The trait conformance tests live in
  `crates/talkbank-parser/tests/integration/chat_parser_trait.rs`.

## Where values are placed

Both backends place every model value by one convention, and the cross-backend
deck (`equivalence_container_locations` in the re2c crate's equivalence tests)
holds them to it. The convention is the rule "a location is exactly the item":

- A **line** (header, main tier, dependent tier) includes its line ending when
  the source has one. **Main-tier content** starts after the separator's colon,
  so the tab is content; `MainTierLocations` documents this once.
- A **word** is its rich token's text as written, borrowed from its source.
- A **group** is its brackets, `<` through `>`; a **quotation** its two marks;
  an **event**, **freecode**, **marker** or **bullet** its own lexeme.
- A **retrace** runs from its content (the brackets it took from a bare group,
  or the one item it wraps) through its marker. `Retrace::marker_location` is
  the marker alone.
- A **replaced word** runs from the word through its last annotation, the
  replacement's `]` included.
- An **`Annotated<T>` wrapper** runs from its construct through its own last
  annotation. In a chain such as `a [?] [/] [!]` the inner annotated word
  ends at `[?]`, the retrace at `[/]`, and the outer wrapper at `[!]`; the
  outermost wrapper therefore ends at the chain's final `]`, which the
  glued-code rule (E757) relies on.
- A **hull** that cannot place one of its parts is `Unlocated`, never a span
  that stops short of the construct; `Unlocated` is otherwise reached only for
  a slice that is not from the source being converted, which is a programming
  error.

Two policies follow from this and are rulings, not conventions:

- **Diagnostics are owned by the model's rules, never mirrored by a parser.**
  A parser-side token scan that exists to emit a specific diagnostic (the re2c
  backend carried one for E757 while its wrappers were unlocated) fires beside
  the rule once the typed path reaches the construct, and encodes the message
  rather than the fact. When a diagnostic seems missing on one backend, place
  the construct so the rule reaches it; do not add text-level scanning to
  produce the code.
- **One flagged error is enough.** A line already reported malformed at a byte
  (an orphan `[/]` opening an utterance, E759) does not also get the glued-code
  error there to match CLAN's count; CHECK parity for a second message on the
  same bytes is not a goal.

## TreeSitterParser (default)

The Tree-sitter backend uses standalone TSGU views throughout lowering. Each
position keeps the native child's checked slice and source coordinates.
Canonical nodes and native ERROR document wrappers have distinct view types
and share document lowering. The outer source traversal retains siblings,
including recovery regions outside the document. See the
[grammar workflow and lowering diagram](../contributing/grammar-workflow.md#deterministic-rule-bodies).

### Structured metadata header boundaries

`@Languages` retains its ordered code list; list structure and ISO 639-3
membership are separate parsing and validation obligations. `@Types` carries
design, activity and group as alphanumeric atoms. Optional whitespace around
its commas is structure, not part of those values. Tree-sitter's generated field
kinds own the Types reader's diagnostic identity; re2c's lexer tags capture the
atoms without separator whitespace. `@Situation` remains free text, including
Unicode, rather than inheriting the restricted Types field grammar. The shared
`DesignType`, `ActivityType` and `GroupType` constructors and JSON readers admit
nonempty ASCII alphanumeric atoms without normalizing custom spellings.
Tree-sitter's field reader returns those distinct checked values. Native Types
parsing consumes exactly one complete triple before constructing the shared
header; additional continued fields retain source as rejected header content.

Header fragments and whole documents use the same lowering boundaries. Invalid
Types atoms must be detected without treating an internal failure as a CHAT
diagnostic. Parse diagnostics also remain distinct from model checks: validation
of a salvaged model does not certify the original source bytes. Keep the parse
product and its diagnostics when deciding whether the input was accepted; JSON
payload replay does not recreate parse-health evidence.

For isolated words, `parse_word_with_context` applies the enclosing document's effective
`@Options: CA` to the admitted typed word. A standalone parenthesized word then
has the same CA-omission interpretation as whole-document parsing; mixed lexical
shortenings remain shortenings. This transition preserves raw spelling and
source coordinates and does not retry rejected input. The context-free word API
does not infer file options: callers that know them should supply the context.

- **Crate:** `talkbank-parser`
- **Technology:** [tree-sitter](https://tree-sitter.github.io/) GLR parser
- **Grammar:** `grammar/grammar.js` → generated C parser
- **Strengths:** Incremental reparsing (LSP), robust error recovery (GLR),
  CST-level diagnostics
- **Concurrency:** Reuse one parser handle per worker; its mutable parser
  state is internally borrowed and is not shared concurrently.

Used by the LSP and the default CLI validation path.

## Re2cParser

- **Crates:** `talkbank-parser-re2c`, with its lexer in `talkbank-lexer-re2c`
- **Technology:** [re2c](https://re2c.org/) DFA lexer + [chumsky](https://docs.rs/chumsky/1.0.0-alpha.8) parser combinators
- **Grammar:** Independently maintained re2c conditions and chumsky combinators,
  reviewed against the shared syntax contracts; not generated from `grammar.js`
- **Design:** Stateless parser handle, DFA lexing and independent native
  parsing/recovery. Measure performance for the intended workload.
- **Limits:** No incremental reparsing. Full specification and backend
  completeness remain unproven; finite passing comparisons do not establish
  1.0 readiness. Exact diagnostic identity is not a requirement.

Used for parser parity testing and performance benchmarking.

### The lexer is a crate of its own

The DFA that `re2rust` generates from `lexer.re` is one function of tens of
thousands of lines, and type-checking it dominates the backend's compile
time. It lives, with `lexer.re`, its generated includes, the start
conditions and the `Token` types, in `talkbank-lexer-re2c`, so Cargo
compiles it once and apart from the parser: editing the parser, and building
the parser's unit tests, reuse the compiled lexer. The parser re-exports the
lexer's `lexer` and `token` modules and its `lex` and `lex_line` functions,
so their paths under `talkbank_parser_re2c` are unchanged.

```mermaid
flowchart LR
    re["lexer.re + generated includes"] -->|"re2rust (pinned), committed"| dfa["src/generated/lexer.rs"]
    subgraph lexer["talkbank-lexer-re2c"]
        dfa --> tokens["Lexer, StartCondition, Token"]
    end
    subgraph parser["talkbank-parser-re2c"]
        combinators["chumsky combinators"] --> convert["conversion to the model"]
    end
    tokens --> combinators
    convert --> model["talkbank-model"]
```

Every token payload's constructor is private to the lexer crate, so a token
the parser receives was produced by a lexer rule; the parser cannot fabricate
one.

The lexer depends on no workspace crate, the model included. A lexer
recognizes lexical facts; what they mean in the CHAT model is the parser's
decision. So the tokens carry the lexer's own vocabulary: a `ByteRange` for
a position inside a payload, `GemMarker` for the gem marker written (`@Bg`,
`@Eg`, `@G`), `ColonTab` for the colon and tab a rule matched, `LabelGap`
for what lay between a qualified header's label and its speaker code, and
`WordPrefix` for a word's category prefix. The parser maps each to the
model once, in `src/lexical.rs`, by an exhaustive match with no catch-all,
so a variant added on either side fails to compile until it is placed. The
written separator maps totally: the lexer's `sep` definition carries a
`colon` tag, every rule that matches `sep` hands its token constructor that
position, and only those constructors make a `ColonTab`, which therefore
carries no text and needs no admission; the parser maps it to the model's
`WrittenSeparator::lexed`. `sep` matches a colon, a tab and then only spaces
and tabs, exactly the set the model's `WrittenSeparator::admit` accepts. The parser also keeps the other readings of tokens against the model:
how a lexed header routes to a model header kind (`HeaderRoute::of`), and
how a postcode is lowered. Because the lexer does not wait for the model to
compile, Cargo starts the long DFA build as soon as its few external
dependencies are ready.

The lexer's build script passes the digest of its source tree to the
parser's build script through Cargo `links` metadata, and the parser folds
it into its own `SOURCE_FINGERPRINT`. A change to the lexer therefore still
invalidates the validation caches keyed on the re2c parser, without either
build script reading a sibling directory.

### Native linker admission

The native main-tier grammar resolves linker membership and meaning together,
then constructs located shared-model `Linker` values. `TierBody` carries those
values through conversion without reclassifying tokens or filtering an
unmatched token away. The line scanner uses the same kind classifier when
reporting a misplaced linker; that diagnostic scan does not construct the
admitted linker list. The shared AST and CHAT spelling remain unchanged.

### Token text and source spelling

The native token reader classifies each token kind in one exhaustive match.
A plain token contributes one borrowed slice to both readers. A token with
an extracted payload retains its distinct text and full lexeme, as with a
language precode or a freecode. A structured field token contributes its
leading field to the content reader. The full source range still belongs to
the lexical result whenever a consumer needs to locate that token.

```mermaid
flowchart TD
    token[Native token with borrowed source] --> projection[Classify its text view]
    projection --> plain[Plain slice]
    projection --> payload[Extracted content and full lexeme]
    projection --> fields[Leading field of structured token]
    plain --> text[Content reader]
    plain --> lexeme[Lexeme reader]
    payload --> text
    payload --> lexeme
    fields --> text
```

### Whole-file lexical findings

One walk of the admitted token stream observes timestamp spelling, numeric
overflow and spacing. Leading-zero findings stream in source order. Numeric
overflow and spacing findings move through separate buffers so the published
order remains leading zeroes, overflow, then spacing. A clean input does not
allocate either buffer. The standalone WOR entry point shares numeric
overflow reporting.

### Local main-tier recovery

The re2c line scan borrows the admitted lexer tokens. Curly quotation marks
and misplaced linkers retain their own findings. A duplicated interposed-word
delimiter can also be recognized locally when its prefix, extra delimiter
and word form one contiguous occurrence and the next token cannot attach to
it. The delimiter keeps its original source slice. The rejected occurrence
contributes no word or speaker event.

The first recognized rejection starts one filtered token buffer. The scan
reports the finding and copies only the retained token runs. Clean lines
continue on their borrowed slice. Tree-sitter reports the same extra colon
from the interposed subtree and retains the surrounding host words. Its
punctuation fields need lexical presence, while the speaker and word supply
the actual text.

```mermaid
flowchart LR
    region[Admitted main-tier tokens and source] --> scan[Classify local occurrences]
    scan -->|No rejection| borrow[Borrow the whole token slice]
    scan -->|Located rejection| retain[Report finding and keep the other token runs]
    borrow --> parse[Parse the retained line]
    retain --> parse
```

The parsed body has one nested recovery walk for unattached annotations and
bare angle groups. It retains which cases occurred, stops once both are
known, and reports the existing E759 and E342 syntax findings in order.

### Every reported error is recorded

The model is the only thing that crosses JSON, so an error a parser reports
and the model does not record is one JSON import cannot see: the file would
import as valid CHAT. Each backend records its own recoveries where it makes
them (a tainted tier, a recorded header, an unreadable line). The class of
"an arm reported and forgot to record" is closed once, in the model, for
both backends:

- `ParseFindings` is an `ErrorSink` that forwards every diagnostic to the
  caller's sink and keeps where each error-severity one stands. It has no
  public constructor: `ParseFindings::parse::<B, _>(key, errors, |findings| ...)`
  is the only route to one, and it takes backend `B`'s `FunnelKey`, a type
  of that backend's crate with no public constructor, so no caller of a
  backend opens its parse. (Not a seal: a crate that implements a whole
  `ParserBackend` of its own picks its own key; Rust has no friend crates,
  so that deliberate misuse is an accepted residual.) It runs the whole parse against the recorder and
  records on the product (a `ChatFile`, a `ParseOutcome<ChatFile>`, or a file
  beside the parser's residue, which must be `ParseResidue`: never a model
  type directly, by the orphan rule, though a backend's own residue type or
  a closure capture could still carry one, which is backend discipline) before returning it, so a backend cannot
  report into the caller's sink first and record later, or never. Both
  whole-file entry points (Tree-sitter's `parse_chat_file_bound_with_removal`,
  which every file parse, incremental or with a tier plan, goes through, and
  re2c's `parse_chat_file_to_model`) run inside it, and Tree-sitter builds it
  before its lexical scan, so even the control-character findings (E315) of
  the source scan are recorded.
- `ReportedParseErrors` is what the recorder hands the model: one entry per
  error, made only inside `parse`. Its placement:
  - a diagnostic of kind `InternalFailure` is a file-level record of a tool
    failure (`FileRecovery::ToolFailure`), never damage in whatever line its
    position names;
  - an invalidity with no position, or in a file with no located line (an
    empty file), is a file-level record of an unplaced error
    (`FileRecovery::UnplacedError`);
  - a located one is recorded on every line it overlaps (half-open; a
    zero-width error is a point, which lies in a line or tier from its start
    through its end, and belongs to the ending one when it is also the next
    one's start), and one between lines or after `@End` on the line before
    it. Within an utterance it taints the tier it lies in: the main tier's
    domain, a dependent tier's own domain, or an undomained recovery for a
    free-text or custom tier.
  A line that already records a recovery keeps its own, more precise record.
- The sweep inserts the file-level record into the model's lines as one
  `Line::Record` (before the line a located tool failure lies in, else
  first), and the funnel hands the model out as a read-only
  `LenientChatFile`; the raw model exists only
  inside the closure. Neither backend's public API returns an editable
  `ChatFile` from a whole-file parse: editing needs parse admission, or
  `LenientChatFile::into_editable`, which refuses any record (see the
  data-model chapter, "A parse's model is read-only").
- JSON admission first reads the closed document envelope, then refuses a
  recovered model line, including a file record within the line sequence.

Some fragment entry points parse a wrapped file and so run the funnel (re2c's
utterance fragment, Tree-sitter's utterance fragment). They take the one
utterance through `FragmentFindings::single_utterance`, which decides only
cardinality (`UtteranceCardinalityError::{Missing, Multiple}`), not recovery:
the parse reported the error behind every recovery into the fragment
admission (`FragmentFindings::admit`, see "API shape"), which therefore
refuses whatever the lowering returns. Should a parse hold a recovery it
reported nowhere, `single_utterance` reports a tool failure itself, so the
admission refuses it all the same. A recovered fragment returned through a
`ChatParser` entry point (an utterance, one tier, one header, one word) is
refused on both backends, never handed back as parsed, and no backend checks
for recovery a second time.

### Unreadable main-tier content

A stretch of a main tier that neither parser can read is kept in the shared
model as an explicit item, `UtteranceContent::Unreadable` (and
`BracketedItem::Unreadable` inside a group), holding its source text. Its
one diagnostic is the item's own `UnreadableContent::diagnostic` (E316): the
item is the proof that the span and the text belong together. That method
builds it through `UnreadableStretch`, the one E316 for any stretch no
production read, in or out of a main tier, which both parsers also use where
no item is kept (the E316 that Tree-sitter's whole-tree recovery walk
reports, re2c's refused line and its interposed-delimiter recovery); where
no item is kept, the report still reaches a model record through the
parse's `ParseFindings` (see
[every reported error is recorded](#every-reported-error-is-recorded)). Every
consumer matches it with no catch-all: the CHAT writer writes its bytes back
unchanged; JSON carries it as `{"text": ...}`; alignment and the word walks
treat it as notation; `ContentStructure` exposes it as
`LeafContent::Unreadable`, so a rule about what an item holds (a retrace
with no words, E378) cannot decide over it; redaction refuses it
(`RedactError::UnreadableContent`); the pseudonymizer only accepts valid
files, which a file holding one is not.

Tree-sitter keeps each main-tier ERROR stretch as this item, without the
padding around it, and reports it as its recovery classifier names it. That
holds wherever recovery leaves the stretch: in a content position, beside
the tier body's contents (`@ three` in `two@ three`, kept after them),
between the tab and the body (kept before the content), or beside a group's
contents. A generated carrier holding content is a `ContentCarrier`, whose
displaced ERRORs only `keep_main_tier_sink` reads, so it cannot report a
stretch and drop it; the others (the ending, postcodes, the precode,
`contents` and a content item) are `ReportingCarrier`s, which have no known
place to keep one: a stretch after the terminator has no content after it in
the model. Those, and an ERROR inside the `*SPK:` head, are reported only.

re2c finds the stretches inside its grammar, in one parse: `contents_parser`
recovers a position no content production reads with
`recover_with(via_parser(unreadable_stretch))`
(`parser/main_tier/unreadable.rs`). A stretch is the item there, to the next
whitespace outside the brackets it opened; a closing bracket it did not open
ends it, so `<a b@> [/]` keeps the group with `b@` inside; it never takes a
terminator, so an unclosed `<a b .` keeps its `.`; the annotations after it
go with it. Each stretch is reported once, when the parsed body is walked
(`file/body_recovery.rs`).

E321 is decided from one observed fact, the same on both parsers: the
input's last line, with no `@End` observed before it. The last line is a
CHAT line: a main tier continued over several physical lines is one line.
Such a line holding a stretch the grammar could not read (an ERROR node in
Tree-sitter's tree; a refusal, or a kept unreadable stretch, in re2c's
grammar) is refused whole, through the model's one constructor,
`UnreadableLastLine::of_input`. It is the one owner of lastness: given the
whole input and the tier's start, it decides that the tier opens a line with
`*` and that nothing follows it but its continuations and one line ending,
and its span runs from the `*` to just before that ending on both parsers.
Neither parser decides lastness itself (re2c no longer asks whether its
cursor is finished). re2c tracks
which side of `@End` it is on (`Boundary`); Tree-sitter's grammar admits no
line after `@End`, and its EOF recovery paths require the `@End` anchor to
be absent. A MISSING node is a missing element, named by its own code, not
an unreadable stretch. Anywhere else, including after an `@End`, a line
whose `*SPK:` head does not read is E316 over the line.

The two parsers can name different extents of one fault: Tree-sitter's
ERROR can be part of a word (`@ c` of `b@ c`) where re2c's stretch is the
item (`b@`). Faults Tree-sitter's recovery classifier names by a specific
code (a form-marker suffix as E203, an unpaired quotation delimiter as
E242, a MISSING node as E342, E375 or E376) are E316 on re2c. The example
harness judges re2c by verdict only: some error anywhere in a file claimed
invalid, none on a valid example.

### Recognized freecode recovery

A recognized `[^  ]` has no nonblank freecode payload. Both backends retain its
complete spelling and report E316; an utterance containing other content is
not empty merely because a freecode is malformed. The shared model validates
this recovery at every content depth and after JSON import. Sanitization
refuses it instead of replacing it with a valid redacted annotation.

Freecodes and postcodes share private payload admission and wire handling, but
remain distinct model types with separate syntax and diagnostics. Valid `text`
objects keep their wire shape; missing structured text remains invalid, and
raw recovery uses `unparsed`. The primary freecode adapter consumes its original
source-bound typed node. Neither backend reconstructs a freecode from arbitrary
ERROR text.

### Recognized postcode recovery

A recognized `[+  ]` token has no admitted code payload. Both parsers retain
its complete spelling in `Postcode` recovery and report E363. The shared model
owns payload admission: `text()` exposes only nonblank code text, while
`unparsed_source()` exposes retained source. Blank structured constructor or
JSON input remains missing-content recovery. Main-tier validation reports E363
for either recovery form even without locations, so JSON cannot turn it valid.
Valid postcode JSON retains its `text` field; raw recovery uses `unparsed`.
Sanitization refuses recovery with no admitted payload. Grammar-unmatched input
such as `[+ ]` follows each backend's ordinary error recovery; this contract
does not reconstruct a postcode from arbitrary ERROR text.

A rich word's optional language suffix carries `WordLanguagePayload::Shortcut`
for bare `@s` or `Codes(text)` for an explicit payload. Absence is the outer
`None`. The rich-word producer admits explicit code components through
`WordLanguageMarker::from_explicit_payload` before building
`WordWithAnnotations`. Mixed and ambiguous markers carry the same admitted
list used by resolution and metadata. Debugging token JSON records the
lexer's payload kind.

Retrace annotations retain a `RetraceMarker` admitted against the parser's
source. Marker folding preserves that evidence; conversion reads its span
instead of trying to locate the text again. A foreign-source marker token is
refused at annotation admission. Explicit inspection against another source
still checks ownership. Marker JSON and equality retain their spelling-based
contract; enclosing content has its own source-admission requirements.

Group and quotation delimiters enter an `Enclosure` only after source ownership,
nonempty spelling and nonoverlapping order have been checked. Delimiter kinds
and enclosed content still belong to the grammar. The enclosure retains the
complete source slice; replacement admission reuses this boundary and retains
its own slice. Conversion reads stored spans instead of repeating delimiter
lookups. Inspection against a supplied source remains fallible, while native
JSON and the existing spelling/content equality contracts are preserved.

Marker-chain event and action leaves retain their admitted source in
`ParsedEvent` and `ZeroAction`. The event descriptor remains the shared checked
`EventType`; converting it produces a located model event without exposing a
mutable location inside the native chain. Zero admission refuses a token whose
text is not exactly `0`. With word, enclosure and marker evidence retained too,
chain and retrace extent calculation is total and takes no replacement source.
This establishes geometry for the admitted chain, not validity of its CHAT
semantics or one owner for arbitrary independently assembled native values.

### Source ownership and participant recovery

The native intermediate AST borrows caller source. Conversion produces the
owned shared model; do not confuse an intermediate AST's lifetime with the
public `ChatFile` lifetime. Source borrowing and scoped token storage are
ownership choices, not a general proof of leak freedom or a memory bound.

File parsing receives a `LexedSource` that privately owns tokens and an
immutable `SourcePartition` alongside the borrowed source. During the existing
lexer collection pass, admission checks ordered, contiguous UTF-8 ranges and
complete source coverage. Tokens and spans enter their parallel storage in
that same pass. A failed emission produces an internal diagnostic and a
rejected parse outcome before file or fragment lowering can run.

Selected ranges retain their partition owner in `SourceSpanSlice`. Region
selection checks caller token indices and emptiness. Its byte endpoints
already belong to the admitted source, so it needs no source-range error
variant or repeat UTF-8 admission. Whole-stream selection returns ordinary
absence for an empty source. Header fragments reuse complete source coverage
from the partition while separately checking logical-header cardinality.
Participant lists consume those located tokens through one parser shared
with the fragment entry point.

```mermaid
flowchart TD
    source["Source text and<br/>raw lexer emissions"] --> admission["One collection and<br/>source-partition admission"]
    admission --> failure["Internal diagnostic and<br/>rejected outcome"]
    admission --> lexed["LexedSource with<br/>immutable SourcePartition"]
    lexed --> selected["SourceSpanSlice with<br/>retained source proof"]
    selected --> region["NonEmptyRegion after token selection"]
    lexed --> parser["Participant list state machine"]
    region --> file["File and fragment lowering"]
    parser --> entries["Shared ParticipantEntries"]
    parser --> errors["ErrorSink: located diagnostics"]
    entries --> model["Header::Participants"]
```

The partition retains two offsets per token, matching the former span table.
It borrows the source without copying its bytes. Admission adds no second
token traversal or per-token heap allocation. Performance changes
require measurements of complete parsing through `ChatParser`, including
diagnostic collection, as provided by the existing `parse_comparison` benchmark.

The list distinguishes its initial state, a nonempty entry, and a consumed
comma awaiting another entry. A trailing comma therefore reports E550 while
preserving the preceding participants. The parser builds shared entries directly;
the native `LocatedHeader` carries the resulting model header without a
duplicate native participant AST or conversion. Every re2c header line is
lowered once, in the line parser: the lexer's prefix token carries its rule
family (`HeaderPrefixFamily`: a known header with its required colon and
tab, a gem marker whose colon and tab are optional, or the catch-all), a
known header maps to the model's kind (the parser's `HeaderRoute::of`), the
colon and tab map to the model's written separator, malformed
content is refused, the content's exact source slice goes through the
model's one emptiness decision, and the kind's own constructor builds the
header. Because only a gem can lack its separator, no branch has to
invent an outcome for a separator-less text header. Header fragments forward the same diagnostics
with the caller's offset. A code without a role retains explicit `MissingRole`
details in full-file recovery; the single-entry fragment rejects it.

The re2c newline token represents one LF, CRLF or lone CR, matching the
canonical grammar. It does not fuse consecutive breaks, so blank-line
structure is kept. Source-aware file dispatch reports an unconsumed blank newline at
its lexer span. Generated error fixtures preserve their exact line-ending
bytes in Git; published Markdown normalizes display line breaks and labels
that presentation.

### Shared age admission

`AgeValue` admits typed age parts and their original spelling in one
constructor. An age's parts are `AgeComponents`: `u16` years and an
`AgePrecision`, which is `Years`, `Months(AgeMonthPart)` or
`MonthsAndDays(AgeMonthPart, AgeDayPart)`, so days without months cannot be
represented. `AgeMonthPart` (0 to 11) and `AgeDayPart` (0 to 30) are
`deranged` ranged integers; the ranges are a maintainer ruling ("Months
0-11, days 0-30"), stricter than CLAN CHECK, which accepts months up to 12
and days up to 39. The text reader and the parts builder
(`AgeValue::from_parts`) make the same representation, so the range rule
lives in one place: `from_text` sorts text into readable parts, out of
range (months or days beyond the ruled ranges) or unreadable (no
semicolon, a letter, days without months, a part too large for `u8`/`u16`),
keeping the text byte for byte in the last two. Spelling evidence (the
widths written) is kept at admission, so validation does not parse the
text again: `AgeValue::problem()` answers `Unreadable`, `OutOfRange` or
`Spelling` (not one of the depfile patterns `Y;`, `Y;MM.`, `Y;MM.DD`), and
the validator reports each as E517 from one exhaustive match. JSON uses
the original string and passes through the same reader.

```mermaid
flowchart LR
    text["@ID age text / JSON"] --> read["AgeValue::from_text"]
    parts["years + AgePrecision"] --> build["AgeValue::from_parts"]
    read -->|"parts in range"| valid["Valid: AgeComponents + spelling"]
    build --> valid
    read -->|"month > 11 or day > 30"| oor["OutOfRange(text)"]
    read -->|"not digits, too large, days without months"| unr["Unsupported(text)"]
    valid -->|"spelling not a depfile pattern"| e517["E517"]
    oor --> e517
    unr --> e517
```

### Full-file language declaration admission

Both backends retain rejected language-list syntax with recognized header identity as the shared
`Header::UnparsedLanguages(UnparsedLanguageHeader)`. Its original source remains raw
through CHAT rendering and JSON import. The variant still names `Languages`
for required/duplicate-header checks; it never supplies an admitted code list.
The value retains whether the header envelope or its language list failed.
Model validation rejects its presence even when JSON has no source locations.

`ChatFile::language_declaration()` reads the current headers and admits exactly
one nonempty structured list. Absence, empty structured lists, rejected syntax
and repeated declarations have distinct errors. There is no separately writable
or serialized language cache, and repeated headers never pick a winner by order.
Language-code registry validation remains separate from structural admission.

Successful admission returns `DeclaredLanguagesRef`, with a required `primary()`
code and ordered `additional()` codes. Validation contexts own the corresponding
`DeclaredLanguages` state. Raw-list constructors reject emptiness as `Empty`;
they cannot manufacture successful empty evidence. Declaration-aware resolution
consumes the admitted view, including through extraction and language rewrites.

Validation carries declaration failure explicitly. Default-language and
membership checks cannot consume a partial recovered list; explicit word codes
remain independently checkable. Language rewrites require an admitted declaration
before changing the file. These are shared contracts, not a requirement that
backend diagnostics or recovery trees be identical.

### Low-level native fragment control admission

The native word, main-tier, ID-header body, phonology-tier and sign-tier helpers
consume the shared `ControlAdmittedText` proof before lexing. That proof
preserves the exact source and ensures an embedded NUL cannot turn a fragment
into a successful prefix. The `ChatParser` routes for a word, PHO tier, PHO
word and SIN tier report control findings through the caller's origin adapter
and pass the same proof to their lowerers. Their established rejection report
uses that origin as well. Direct helpers return their own `None` or `Rejected`
outcomes. MOR fragment grammar failures stream their diagnostic directly.

```mermaid
flowchart LR
    input[Caller input and origin] --> origin[Admit the fragment range]
    origin --> controls{Inspect CHAT controls once}
    controls -->|Allowed| admitted[Control-admitted source]
    admitted --> lex[Lex and lower the fragment]
    lex -->|Parsed| model[Rebase the model to the caller origin]
    lex -->|Rejected| refused[Report fragment rejection]
    controls -->|Forbidden| finding[Report the exact control bytes]
    finding --> refused
```

### Language-list fragment admission

The low-level native `parse_languages_header` returns the shared
`LanguageCodes` inside an explicit `ParseOutcome`. Its diagnostic variant,
`parse_languages_header_with_errors`, reports failures in fragment coordinates.
Empty or malformed lists reject; they never become successful empty lists.
The combinator constructs checked shared codes directly, removing a second
string-list representation and a later infallible conversion.

File parsing consumes the combinator's admitted shared codes or retains an
explicit rejected header, as described above. The fragment API's rejection and
the file API's retained recovery are distinct outcomes; neither admits a partial
list as a successful declaration.

### Annotation categories survive conversion

Token classification constructs shared `ContentAnnotation` values directly.
`ParsedAnnotation::Scoped` retains that shared payload alongside its original
lexeme as a checked `SourceSlice`; it has no second semantic annotation enum.
Classification rejects scoped lexemes borrowed from a different source buffer.
Lowering widens wrapper hulls with the retained spans without repeating source
lookup or introducing an annotation-placement failure. The native serialized
`lexeme` remains a string, and equality still compares payload and spelling.
Retraces, replacements, language codes and postcodes remain distinct parser
constructs because they affect surrounding structure. Conversion copies the
already-admitted shared annotation; it cannot reclassify it or silently discard
it through an optional result. Replacement lookup likewise returns its payload
rather than an index requiring a second match or an unreachable branch.

The file-level E757 spacing check uses the same classified categories for
closing annotations and retraces. It reads adjacent tokens from `LexedSource`
and reports the following word's complete lexer span when the code is glued to
that word. The specification includes both glued examples and a spaced control;
the cross-backend gate checks those generated cases. The same located-token pass
rejects replacements glued to rich or reconstructed words with E375/E316, matching
CHECK 161. The bracket-location boundary
test compares both backends against the violation and its spaced legal control.
Canonical closing-bracket recovery excludes absorbed trailing whitespace from
its highlight and builds its context from the original source. The internal AST snapshot
changes to show the category. Reference-corpus equivalence checks shared-model
semantics; byte-exact CHAT serialization needs its own roundtrip controls.

### Participant word admission

Both backends feed each `@Participants` entry's name and role tokens to the
shared `ParticipantWords` transition. Each admitted word already carries the
model's single-word guarantee. One word becomes a role, two become a name
and role, and a third establishes the overflow state. Only that state
collects the admitted words into a list for validation. Tree-sitter keeps the
first two borrowed spellings inline while reading the entry.

### Numeric bullet admission

The native lexer retains each bullet's original spelling together with checked
numeric admission. Main-tier terminal slots, inline/nested content, header and
text-tier segments, and WOR words consume that result; conversion never turns
overflow into zero timing. Rejected timing is distinct from an absent source
slot, so dropping it cannot promote an earlier inline bullet into terminal
timing. Surrounding content remains available as recovery, not valid source.

Both backends retain rejected numeric main-tier bullets using the shared
`BulletState`: `Parsed(Bullet)` or `Unparsed { unparsed: UnparsedBullet }`.
The terminal field is `Option<BulletState>`, so absence, numeric timing and
rejected source are distinct. Inline and nested bullets carry the same state.
A rejected terminal slot remains occupied and cannot promote an earlier inline
bullet. Native content conversion is total; no content item is filtered out
because its numeric bullet failed admission.

CHAT output preserves rejected spelling. JSON retains the explicit `unparsed`
payload and validation reports E360 by presence even after source locations
are omitted. Parsed timing retains its existing JSON shape. No numeric accessor
or default timing is available on rejected source. Source recovery remains
invalid and does not certify that arbitrary malformed syntax is represented.

Timing consumers project numeric values explicitly. Split/join and merge
placement refuse rejected main-tier timing; rediarization retains a rejected
terminal utterance and reports `UnparsedBullet`. Sidecars and overlap timing
views withhold rejected numeric values. Redaction preserves the raw payload,
and dependent-tier replacement cannot admit invalid main timing. A failed
numeric decode does not create a missing-timing E544 cascade.

Native text-tier fragments still reject unrepresentable timing, and rejected
WOR tiers retain their complete source as described above.

Numeric representability does not establish leading-zero spelling, inline
all-zero policy, chronological ordering or alignment validity. Those checks
retain their own owners. Both backends report WOR numeric overflow through
whole-file and fragment APIs; native fragment diagnostics retain caller offsets.

### Borrowed text-tier projections

After text-token diagnosis, immutable `TextTierContent` retains the tokens and
lazily computes one semantic text projection when a text consumer requests it.
Bullet-only lowering does not request that projection. When token payloads are adjacent in the original
source, the projection borrows the admitted source slice. Extracted payloads
such as inline pictures can leave gaps; those retain owned concatenated text.
This distinction preserves the existing token spelling rather than substituting
whole lexemes for payloads. Empty content remains empty.

```mermaid
flowchart TD
    diagnosed["Diagnosed text tokens"] --> body["Immutable TextTierContent"]
    body --> bullets["Structured bullet lowering<br/>Read retained tokens"]
    body -->|"First text request"| projection{"Payloads contiguous<br/>in their source?"}
    projection -->|"Yes"| borrowed["Retain borrowed slice"]
    projection -->|"No"| owned["Retain owned projection"]
    borrowed --> text["Plain, custom and Phon lowering<br/>Read retained text"]
    owned --> text
```

The source-range and adjacency checks belong to projection construction;
consumers do not concatenate tokens again. The AST still owns its token vector
because lexer storage ends before a returned native AST. This change removes
the temporary text allocation for contiguous bodies, not every token clone or
the owned shared model. Reference controls include continuations, pictures,
bullets and all four Phon companions under LF, CRLF and CR, checking the old
semantic token projection, original-source borrowing and debugging token JSON.

### Tree-sitter inspection of custom tier text

A `%x` tier stores the source body as custom text. Its Tree-sitter carrier
still exposes embedded media bullets, so the parser checks those leaves
before storing the body. Structured tiers such as `%act` instead store the
segments themselves. Both paths use the same source-bound visitor. It admits
plain text as a borrowed slice and checks numeric bullets before either
output policy runs.

```mermaid
flowchart TD
    body["Source-bound bullet text"] --> walk["Visit typed leaves in source order"]
    walk --> check["Admit leaf and report findings"]
    check --> custom["Custom tier: inspect only"]
    check --> structured["Structured tier: materialize segments"]
    custom --> source["Store the custom tier's source body"]
    structured --> model["Store BulletContent"]
```

The inspection policy holds no segment buffer. The structured policy
materializes admitted leaves while its assembly is active. A rejected
assembly still visits subsequent leaves for findings.

### Rejected bullets in structured text

Both backends retain a rejected media bullet in `@Comment` and structured
text-dependent bodies as `BulletContentSegment::UnparsedBullet`. Its shared
`UnparsedBullet` payload holds the observed spelling and source location;
it has no numeric timing accessors. CHAT serialization preserves the spelling,
and JSON preserves the recovery variant even though locations are omitted.
Model validation rejects the variant by presence, including after JSON import.
Standalone header/text-fragment APIs may reject the whole fragment when
diagnostics prevent admission.


### Postcode admission and diagnostic offsets

A `PostcodeToken` owns its lexer's full span and a private payload state:
nonempty content after trimming trailing whitespace, or recoverable missing
content. The lexer preserves leading payload whitespace. `MainTierEnding::Terminated`
holds only these tokens (a postcode is never read without a terminator), so lowering cannot accidentally treat another token
kind as a postcode. Missing content emits E363 and contributes no model postcode;
valid content retains its source span. Main-tier and utterance lowering require
an error sink explicitly.

Native entry points use the shared `ErrorSink`, `ParseError` and `ParseOutcome`
contracts. The obsolete native diagnostic/result types have no producer and are
removed; they are not a second recovery or severity policy. The native crate is
a library, without a standalone command.

The re2c trait implementation streams diagnostics through one offset adapter.
File diagnostics, utterance fragments, main-tier lowering and header/participant
fragments therefore use the same rebasing operation as their models. This
removes temporary diagnostic collection in header fragments and the discarded
utterance diagnostics. The dated parity report distinguishes the finite fragment detection checks
from broader completeness obligations. The postcode boundary test loads
the authored E363 examples and checks actual token spans, nonzero offsets,
recovered tier content and canonical-parser normalization.

### Morphology admission and recovery

The morphology lexer distinguishes the stricter first lemma character from its
continuation characters and requires content after each feature separator.
The parser splits an admitted token without inventing an empty lemma fallback.
On failed `%mor` parsing, `RejectedMorTier` retains raw tokens and reports E600
at construction, alongside the primary syntax diagnostic. It cannot convert to
a model tier or masquerade as an unsupported dependent tier. Utterance lowering
retains morphology taint so alignment does not treat the dropped tier as clean.
The authored E316 examples and a legal lemma/feature control exercise this path.
This does not change the grammar's allowance for angle brackets inside a lemma;
it rejects the forbidden leading angle bracket shown by the source examples.

### MOR and GRA separator admission

The native parser admits a nonempty separator as part of each MOR item before
the next item or the terminator. A terminator-only body can enter directly at
the terminator. A GRA body permits leading spaces on the same line. Once the
first relation is present, a separator can include a continuation and must
lead to another relation. These transitions keep a glued MOR terminator, a
dangling GRA separator and a continuation before the first GRA relation out
of the clean tier model.

```mermaid
flowchart TD
    mor["MOR body"] --> item["Parse morphology item"]
    mor --> term["Parse terminator"]
    item --> sep["Require separator after each MOR item"]
    sep --> item
    sep --> term
    term --> morModel["Construct MOR tier"]

    gra["GRA tier or standalone relation"] --> relation["Parse first relation after optional spaces"]
    relation -->|"Standalone relation"| leafEnd["Require fragment end"]
    relation -->|"Tier"| lowering["Start GraLowering with first relation outcome"]
    lowering --> next["Parse separator and following relation"]
    next --> lowering
    lowering --> endGra["Reach body end"]
    endGra --> graModel["Issue nonempty GRA tier or retain rejection"]
```

The file and tier-body APIs share the GRA tier parser. It records relation
outcomes as it parses and constructs a tier only if all relations were
admitted. The standalone re2c API shares the lexical relation production and
returns that relation directly. Tree-sitter projects its single result from
the existing tier wrapper before rebasing the selected payload.

The isolated-fault regression checks these APIs with LF, CRLF and CR at zero
and nonzero byte origins. Its valid controls include a GRA continuation between
relations and a standalone relation with spaces before it and a line ending
after it.

### Dependent-tier prefix admission

The lexer distinguishes a complete `TierPrefix`, including its required colon
and tab, from an `IncompleteTierPrefix` recovered from a label. File dispatch
recognizes both forms. Dependent-tier recovery consumes this classification
rather than inferring malformed syntax from an empty body and a suffix check.
It reports E602 over the original complete line and retains the recovered
content for inspection. A complete prefix with no body remains a separate
content-validation question (E756). The E602 boundary test loads both malformed
specification examples and the valid colon-tab control and checks source spans.

The lexer has an exact rule, and a body grammar, for each of the six
structured tiers (`%mor`, `%gra`, `%pho`, `%mod`, `%sin`, `%wor`) and one
text rule for every other label. For those the label's text is the only
evidence of which tier a line is, so it is classified once, at prefix
admission, by the model (`DependentTierLabelKind::of`), and the answer
travels with the label: `TextTierLabel::into_text_body` selects a
`TextTierRoute` (plain text, bullet text, `%tim`, a Phon companion,
user-defined or unsupported) and conversion matches on that route. No code
after prefix admission compares label text. A structured label under a text
body would mean the lexer and the model disagree; it is reported as an
internal fault and the line is kept as rejected source. The Tree-sitter
backend has no such step, because its grammar gives each tier its own node
type; it states which node type is which kind in one table
(`StandardTierNode` in `tier_parsers/standard_tier.rs`), and every site reads
the kind from the node it holds. From the kind on, both backends ask the
model: which variant a plain-text tier is stored as
(`PlainTextTierKind::lower`), which
alignment domain a tier's damage belongs to
(`StandardDependentTierKind::health_tier`) and how an unreadable structured
body is worded (`unreadable_body_message`).

### Extra separator whitespace belongs to lexical admission

`PrefixToken` owns the matched payload. Prefix lexer rules consume spaces and
tabs after the required tab, so that extra whitespace never becomes header or
tier content: CHAT trims it, and it is never an error. The same carrier covers
ordinary headers, embedded speaker headers, dependent prefixes, and main-tier
separators. Neither backend retains the span of the trimmed whitespace, and
CHAT serialization writes the canonical tab in both CA and non-CA files.

### Registry-owned native character classes

The native lexer includes `generated_symbol_sets.re`, generated from the same
symbol registry as the grammar and shared model. Word-start, word-rest and
event-description classes remain distinct. A backslash may start a text segment
but cannot extend one; event descriptions admit some characters excluded from
word text. Rich word rules consume every admitted word segment, so there is no
broader fallback text token that can bypass these exclusions. The native body
scanner uses the generated shared-model continuation predicate too, preserving
adjacent segment boundaries when constructing word contents.

Run `just symbols-gen` after changing the registry, then regenerate the native
lexer under the version pinned in `re2c-version.toml`. The symbol-generator
currency test checks the include; `just verify-vendored-lexer` checks the
vendored Rust output. Neither check alone establishes parser behavior.

### Lengthening counts preserve their source

The grammar admits a nonempty run of colons with no 255-character limit.
`WordLengthening::count` and the re2c AST carry `NonZeroUsize`, measured at the
parser boundary. Neither backend narrows source length to `u8`; the count is
bounded by addressable input length rather than 255. This does not promise
unbounded memory or parser capacity. A zero count cannot be constructed or decoded
from JSON, and both the default constructor and omitted JSON count mean one
colon. Serialization does not repair zero counts with `max(1)`.

The Rust count field and `with_count` argument are `NonZeroUsize`. JSON retains the integer `count` field, omitted for one colon,
but accepts longer runs and rejects zero. The schema describes that boundary.
The public-parser regression checks both source roundtrip and semantic equality
at the former `u8` boundary (255 colons); equality alone would allow both
backends to lose the same information.

### Remaining parity limits

The [dated re2c measurements](https://github.com/TalkBank/chatter/blob/main/crates/talkbank-parser-re2c/docs/parity-report.md)
include historical silent invalid cases and subsequent finite repairs. Do not
treat either old failures as a current defect list or passing results as
completeness guarantees. A clean `--parser re2c` run is not a general validity
guarantee. Differences in diagnostic specificity, additional diagnostics,
source locations and recovery remain permissible. Missed errors do not.
Run the same-verdict comparison for the complete authored-example inventory;
a historical diagnostic-set baseline cannot waive the requirement.

Both backends feed the shared model validator, but source information discarded
before lowering cannot be checked there. Rejected morphology preserves taint;
other recovery paths and remaining dummy diagnostic locations still need review.

Re2c's file dispatcher reports lexical faults at the original token region:
leading-zero bullet spelling, angle-edge whitespace, illegal curly quotes and
misplaced linkers retain their lexer locations through caller-offset rebasing.
Structural failures use the source owner's enclosing region: a missing group
annotation highlights its main tier, and an orphan dependent tier its own line.
These are truthful native locations, not a promise to match tree-sitter's
recovery point or diagnostic extent.

### Native token admission and marker ownership

The native line scan classifies a lexical token once for terminator or
linker policy. Both grammar productions use the same table. A terminator
constructor still needs a span bound to the original source. The
separator grammar selects a separator token before requesting its
span, so other tokens do no separator coordinate work.

A word's parsed replacement and ordered markers stay together until
the caller selects its result. Main-tier content consumes the marker
run through the shared chain fold. The single-word route attaches
scoped markers and refuses a retrace before it would allocate a
wrapper. Scoped annotation admission excludes unsupported model
payloads at construction. The spacing scan asks about annotation
syntax only when the preceding token could require a separator.

```mermaid
flowchart TD
    Source[Lexed word and following markers] --> Run[Word with an ordered marker run]
    Run --> Chain[Fold main-tier chains and retraces]
    Run --> Word[Attach scoped markers for a word fragment]
    Word --> Return[Return the admitted word]
    Word --> Reject[Refuse a retrace in a word fragment]
```

Participant-list transitions operate on the admitted word, comma,
separator and line-end roles. Unexpected input has a separate recovery
case. Bullet text uses one plain-text route alongside continuation,
picture and timing payloads. The lexer error report borrows its tokens
and ranges and writes directly into the report string.

## CLI Usage

```bash
# Default: tree-sitter
chatter validate corpus/

# Select the independent re2c backend
chatter validate --parser re2c corpus/

# Roundtrip with re2c
chatter validate --parser re2c --roundtrip corpus/
```

The `--parser` flag accepts `tree-sitter` (default) or `re2c`. Cache entries
are parser-specific, switching parsers does not invalidate the other's cache.

## Parity Status

`equivalence_tests::equivalence_reference_corpus` checks each reference file
as authored and with CRLF and lone-CR transport newlines. Each backend's own
parse observation must produce a model without error-severity or internal
diagnostics; the two models must then be identical: `SemanticEq` agreement and
structural equality, source positions and written spellings included.
`equivalence_legal_specification_examples` requires the same of every
specification example that is valid CHAT (claimed `nothing` or warnings only).
Ordinary warnings need not agree.
The batch retains failures and rejects an empty comparison population.
This does not run complete shared-model validation, compare serialized bytes,
or compare each transport's model against that backend's authored-input model.

The `spec-runtime-tools` crate's `example_fragments` integration test reads every
committed example its page claims `nothing` for (notation, gallery and each
rule's valid files) and cuts each into the fragments the public APIs take:
each header line, each utterance, each main tier and each dependent tier,
besides the whole file. It compares both parsers on each with authored, CRLF
and lone-CR input, at zero and nonzero offsets, and under every invocation
fitting the file's conversation mode (implicit and explicit standard for an
ordinary file, explicit CA for one declaring `@Options: CA`). Whole-file calls
have no contextual overload. An empty deck, rejected models and error-bearing
or internally failed observations refuse acceptance.

This test runs in `just test`, the gate and CI, since `spec-runtime-tools` is a
workspace member, and in the scoped `just test-spec` loop.
For focused feedback:

```bash
cargo test -p spec-runtime-tools --test example_fragments --locked -- --nocapture
```

It does not compare authored CSTs, run whole-file validation, prove location
correctness or require identical models across transports or between ordinary
and CA interpretation.
Each peer comparison uses the same invocation policy. Separate within-backend
comparisons check that adding NoAlign preserves interpretation, both with and
without CA. No ordinary-versus-CA invariance is asserted: CA can reinterpret
standalone parentheticals. A reference-owned parenthetical supplies independent
category/content expectations and planted reversed-policy controls, so two
agreeing parsers or two dropped contexts cannot establish that policy by
themselves. These are finite parse-only expectations; the existing omission
refusal controls remain separate, and typed-subcomponent populations still
require their own coverage.

Legal-example comparison admits each parser's original source-bound product.
It compares the raw models, then moves each into alignment and complete
validation under the example's declared name and rule profile. The
independent JSON outputs come from those same validated models. The comparison
checks the compact bytes directly and retains no intermediate JSON value trees.

```mermaid
flowchart LR
    source["Authored source, name and rules"] --> parser["Each backend parses"]
    parser --> admitted["Admit each original model, extent and findings"]
    admitted --> raw["Compare before alignment"]
    raw --> validated["Align and validate these models"]
    validated --> result["Compare computed models and JSON"]
```

The authored claim selects one whole-file peer qualification. Valid
examples enter model and JSON comparison. Invalid examples enter
`backends_reject_each_invalid_authored_example`, which requires an error
from each parser and retains the parse and validation observations. This
shares the canonical example population without sending valid sources
through a second verdict campaign.

```mermaid
flowchart LR
    source["Authored bytes, name, rules and claim"] --> claim{"What verdict does the claim require?"}
    claim -->|Valid| models["Both completed models and JSON must agree"]
    claim -->|Invalid| errors["Both invocations must establish input rejection"]
    errors --> faults["A tool failure or missing rejection fails the run"]
```

The file-level comparison covers every authored invalid file. Isolated
invalid controls remain useful when several distinct faults could produce
the rejection. Fragment qualification exercises its own entry points.
Unbuilt measurements retain the parser findings and cannot invent a
validation result. The rejection run finishes each transport's full
inventory before reporting failures.

Run the current report with:

```bash
cargo test -p talkbank-parser-re2c --test integration error_parity::backends_reject_each_invalid_authored_example --locked -- --exact --nocapture
```

No wild-corpus percentage or performance figure is recorded here; measure
the current build rather than relying on a stored number.

### Performance

Run benchmarks: `cargo bench -p talkbank-parser-re2c --bench parse_comparison`

Inspect the selected operation before comparing numbers. The suite separates
Tree-sitter construction from reuse, fixed reference-file batches, fragments
and lexing. File cases use the shared `ChatParser` result boundary, including
diagnostic collection. Tree-sitter construction and reuse have separate cases.
Lex-only and fragment cases measure their own selected operations. The benchmark is not a validity/equivalence test or a
measurement of complete CLI validation, cache use, I/O or diagnostics rendering.

## When to Use Which

| Use Case | Recommended Parser | Why |
|----------|-------------------|-----|
| LSP / editor integration | tree-sitter | Incremental reparsing |
| Batch validation | tree-sitter by default | Production default; measure workload performance separately |
| CI validation | tree-sitter by default | Default validation policy; compare both backends when changing shared language support |
| Error diagnostics (user-facing) | tree-sitter by default | Default user workflow; specificity and recovery may differ by backend |
| Parser comparison testing | Both | Disagreements require adjudication against the specs; neither backend is an oracle |
| Profiling / benchmarking | Both | Measure the selected operation, input set and build; neither supplies a universal performance bound |

## Shared Model Infrastructure

Both parsers convert to the same `talkbank_model::ChatFile` type and use shared
model validation and alignment. Backend-specific token/CST lowering remains
separate; a Tree-sitter node helper is not a shared re2c parsing primitive.

CA intonation arrows are not promoted to terminators at the
parser/model boundary; both parsers leave them as `Separator` items.
See [CA Terminator Resolution](parser-and-grammar/ca-terminator-resolution.md).

## Detailed Parity Report

See [`crates/talkbank-parser-re2c/docs/parity-report.md`](https://github.com/TalkBank/chatter/blob/main/crates/talkbank-parser-re2c/docs/parity-report.md)
for retained measurements, divergence categories and their stated limits.
Its historical entries are not an authoritative current defect queue.

### Recovered-model survey

The `corpus_model_survey` example reads each named source once and uses
both parsers on those bytes. A completed pair can carry native rejection
or two models. When semantic equality finds a mismatch, the independent
structural comparison retains its first location. The survey publishes
only after all selected inputs complete. Use the parity report above to
run a bounded survey and interpret its report fields.

```mermaid
flowchart TD
    Source[Selected CHAT sources] --> Pair[Read each source and parse once per backend]
    Pair --> Complete{Both diagnostic batches complete?}
    Complete -->|No| Failure[Refuse publication]
    Complete -->|Yes| Compare[Classify native rejection or compare models]
    Compare --> Records[Retain typed first differences]
    Records --> Survey[Complete nonempty survey]
    Survey --> Report[Serialize and atomically publish the report]
```

### Unreadable free-text bodies, judged once for both backends

Before either backend reads a free-text tier's body (`%com`, `%eng`, the
other standard text tiers, `%x` tiers), the shared model judges it:
`UnreadableTextTier::judge_line` reads the label and body from the tier
line the backend delimited, and a U+0015 that opens no media bullet (or, on
`%com`, no `%pic` reference) makes the body unreadable. It then reports the
one E316, at that U+0015, and returns `DependentTier::UnreadableText`: the
label and the line's location, no text. The re2c backend does not admit the
body's tokens (so its lexer's error token at each stray U+0015 is not
reported); the Tree-sitter backend does not run the per-tier reader (whose
recovery once kept the words before the bad U+0015 as a parsed `%com`, or
reported E316 and E330 and dropped the tier). Same line, same model, same
diagnostic.

```mermaid
flowchart LR
    line["free-text tier line<br/>delimited by either backend"] --> judge["UnreadableTextTier::judge_line<br/>(talkbank-model)"]
    judge -->|"every U+0015 opens a bullet<br/>(or %pic on %com)"| read["backend reads the body<br/>as text"]
    judge -->|"a stray U+0015"| marker["one E316 at that U+0015<br/>+ UnreadableText marker<br/>(label, location, no text)"]
    judge -->|"not a free-text label,<br/>or no separator"| own["backend's own grammar"]
```

### Native text-tier lexical rejection

The native whole-file parser admits text-body tokens as a complete sequence.
A lexical error the shared judgment above does not cover rejects that
sequence, and the tier becomes the same `UnreadableText` marker; it cannot
construct successful text from a filtered subsequence. Numeric bullets already represented explicitly as
`UnparsedBullet` keep that narrower recovery. Alignment-bearing Phon tiers keep
their existing dedicated unparsed variants and alignment taint.

An incomplete dependent prefix also enters rejected-text recovery before any
body grammar can run. Only a complete lexer-owned prefix selects the body
parser. The line becomes the `UnreadableText` marker under its label;
serialization cannot silently insert the missing colon/tab delimiters or turn
the content into an ordinary text tier. File and dependent-fragment APIs
share this admission boundary.

The marker is never valid: an utterance holding one is not parse-clean, so
construction validation (`validate_construction`) refuses it as a line that
did not parse, and no writer
receives it, because a document holding one is not an `ErrorFreeChatFile`
(from a parse or from JSON). It keeps its label for duplicate detection and
replacement. The native text-fragment API continues to reject diagnosed
malformed content.

### Native unattached annotations

An annotation without preceding content is retained as `OrphanAnnotation` in
both main-tier and bracketed content. Its complete observed spelling is raw
recovery, not a `Freecode` payload: rendering never adds `[^ ...]` around it.
The shared validator reports E759 for this variant at any nesting depth,
including unlocated JSON readback. Ordinary freecodes and annotations with a
host keep their admitted representations. Content walkers expose the rejected
variant explicitly; it contributes no words or timing scope. Sanitization
refuses it because its raw payload has not been admitted for lexical rewriting.

### Required angle-group annotations after recovery

A bare angle group remains a `Group` in the model so its written brackets and
contents can be preserved. Its structural view carries `AngleAnnotations::Missing`;
an annotated group carries `Present` borrowing the admitted nonempty wrapper.
Group identity stays separate from annotation presence. The existing recursive
content validator reports E342 for every missing angle-group annotation,
including nested groups and unlocated JSON imports. Quotations, phonological
groups and sign groups need no annotation of their own, but their enclosed
angle groups retain that requirement. This does not reconstruct a group from a
backend's discarded ERROR text or require identical backend recovery.

## Native final assembly and recovery observation

Tree-sitter can surface a dependent recovery line after its main utterance has
already been lowered. The native line sink temporarily owns that final line,
attaches the source-adjacent recovery, then consumes the recorded health through
final observation. Both success and refusal restore the actual owned line.
Late recovery therefore retains its original parse origin and newly observed
damage. Reading parse health subsequently uses the completed observation.

Adaptive `%wor` lowering keeps raw utterance tiers and deferred word tiers in
one `UtteranceUnderConstruction<D>`. Its private deferral operation derives each
source slot from that owner's current prefix and earlier deferrals. When the
plan finishes the utterance (`TierRouting::finish_utterance`), still inside the
parse, `DeferredWordTiming` consumes each deferred tier's intrinsic diagnostic
admission and places every tier that lowered cleanly at its source slot, then
the funnel finishes the utterance with all of them in place. A tier is never
held past its parse to be inserted into a finished utterance, so no route can
add unparsed content to an utterance a parse already vouched for.

```mermaid
flowchart TD
    native[Source-bound native utterance] --> raw[Raw tiers and deferred words share one owner]
    raw --> admission[Consume each deferred tier's intrinsic diagnostic admission]
    admission --> place[Place clean word tiers at their source slots; record the rest as removed]
    place --> observed[Finish health on the complete utterance, inside the parse]
    observed --> file[Document model]
    file --> recovery[Source-adjacent late recovery appended to the owned final line]
    recovery --> sweep[The funnel's sweep records every reported error]
```

Placement inserts each retained tier once at its source slot; a slot past the
utterance's end is a tool failure that refuses the plan, never a clamped
position. Rejected word tiers retain their individual removal receipts. Later
validation may remove additional source-bound word tiers through the existing
candidate owner.
Header-dependent lowering separates `PlanDecision`, `TierRouting` and
`LoweredPlan`. `PlanDecision` consumes the complete header selection before
choosing a routing owner. `WordTimingPlan` has an uninhabited direct-entry type
and implements the decision interface. Its selected preserve route uses
`RetainAll`, whose deferred type is `Infallible`. Its selected deferred route uses
`DeferredWordTiming`, whose private fields hold the tiers it placed and
removed, or the tool failure that refused it. Only those concrete routes
implement per-tier routing.

```mermaid
flowchart TD
    source[One source-bound document walk] --> headers[Retain lines until complete header selection]
    headers --> decision[Consume WordTimingPlan decision once]
    decision --> preserve[RetainAll with Infallible deferred type]
    decision --> deferred[DeferredWordTiming places word tiers as utterances finish]
    preserve --> complete[SelectedWordTimingPlan Preserved]
    deferred --> raw[SelectedWordTimingPlan Deferred]
    raw --> admitted[Consume the placed and removed tier maps, or the tool failure]
    complete --> validation[Complete model admission]
    admitted --> validation
```

`SelectedWordTimingPlan` retains the selected completion payload. It implements
`LoweredPlan` for source identity and diagnostic admission. It supplies no tier
routing interface. Each concrete route therefore omits the repeated policy
branch on every dependent tier, and the preserve path has no pending-line
catch-all. Source recovery and deferred diagnostic order stay with their existing
owners.
