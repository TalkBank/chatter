# Parsing

**Status:** Current
**Last updated:** {{git-dates:page}}

The parsing pipeline converts CHAT text into a typed `ChatFile` AST.
Retaining a model does not establish that its input is valid: recovery may
produce both a model and diagnostics, and some inputs cannot be lowered.
Validation is a separate stage; see
[Validation](errors-and-validation/validation.md).

For a first reading, start with the [CST → AST pipeline](#cst--ast-pipeline),
then [error recovery](#error-recovery) and the
[public API](#treesitterparser-api). For runnable integration examples, use
[the library recipes](../chatter/integrating/library-usage.md#parsing-and-validating-a-chat-file).
[Backend compatibility](parser-backends.md#backend-compatibility-mandate)
defines the independent parser comparison contract;
[editor source revisions](#editor-source-revisions) explains incremental reuse.
The detailed contracts below document individual ownership and recovery
boundaries, not additional entry points a caller must assemble.

## Detailed admission contracts

`ParseError::internal` constructs E001 producer-failure evidence; it must not
classify a tool fault as invalid CHAT. Its severity, like every diagnostic's,
is derived from its code (E001 is always an error).
Diagnostic display maps own their text and keep the zero-byte origin implicit.
Only post-origin breakpoints are stored; an empty table is an identity map,
so no caller can omit a required origin sentinel. Display events consume source
bytes monotonically, preserving UTF-8 byte-coordinate mapping.
Display-span normalization bounds incoming source coordinates before offset
arithmetic, so even extreme out-of-source spans clamp safely to display EOF.
That low-level map policy is not diagnostic source admission:
`SourceDiagnostic` rejects unreadable primary or label ranges and retains the
original evidence, instead of repairing those ranges into display coordinates.
Source-span overlap uses half-open byte ranges: an empty insertion span never
overlaps another span, even when its point is inside it. Containment of an
insertion point is a separate operation. Recovery deduplication retains its
explicit same-point/same-code rule rather than treating a point as covered bytes.
Line-end lookup also checks index arithmetic before accessing its line table:
even an extreme out-of-range line request uses the documented source-EOF clamp.
Header lowering rejects an unreadable comment body or participant name/role
word after reporting the internal source-binding failure. It does not invent
an unknown comment or reinterpret a shortened word sequence as a participant.
This is distinct from structural CHAT recovery, whose diagnostics remain intact.
Unsupported-tier lowering likewise reports E001 if a generated anonymous body
span cannot be read from its source. It does not report E330 or substitute empty
content: an unreadable span is a tool failure, whereas authored empty content
remains represented in the model for validation.
The shared transitional raw-node text reader also reports unreadable ranges as
E001 through `SourceBindingError::InvalidRange`. Freecode, event and
grammatical-relation fields use that one boundary rather than attributing a
failed source read to malformed CHAT. This reader proves readable coordinates,
not tree/source identity; generated source-bound admission remains the stronger
contract. Structural recovery and lexical validation retain their own findings.
Postcode decoding requires `SourceBound<PostcodeNode>`: final-code groups
project their generated source fields and admit the selected token range before
decoding. The decoder takes no independent source string and retains the token's
exact span. First and repeated groups share one leaf-slot decoder; displaced
diagnostics retain their existing per-group order. Error/Absent recovery still
contributes no postcode, while source-field failures propagate as `CstFailure`
rather than silently dropping a code. The ownership test rejects a node from an
independent equal-text parse; shared source admission owns range refusal.
User-tier parse-health classification consumes a source-bound tier and admits
its prefix before comparison; a failed read cannot become successful “no domain”
classification. Childless separator recovery rejects unreadable text through
the source-bound entry boundary, then reads admitted text without a second
decode. Its internal structural extraction still retains all recovery states.
Fragment admission and recovery likewise distinguish
binding/range failures (E001) from missing or malformed CHAT, retaining fragment
coordinates in the reported context.
Main-tier word/replacement wrappers, annotated angle groups, quotations and
phonology/sign groups consume the same compiled canonical-grammar admission.
Their composite word, replacement, annotation, quotation and contents slots
cannot themselves be Missing. The shared contents walker still handles lexical
and mixed-choice recovery; delimiters, absent required content, ERROR nodes,
source failures and empty-group refusal retain their established policies.
Carrier-owned recovery reporting accepts the corresponding admitted group
carriers, preserving body-region diagnostics for displaced children. This is
not a clean-tree proof and does not permit dropping recovery inside a composite.

Standalone-word and word-body extraction also carry canonical grammar admission
through prefix, form-marker and segment/overlap-initial piece choices. The required
composite word-body slot cannot itself be Missing. Its contents remain a mixed
choice, so Missing, Error and Absent handling still applies there and to lexical
pieces. Prefix, form, repeated-form and POS projections select the producer's
source-bound choice and retain it through conversion. No token adapter takes
an independently chosen source. Form-registry policy, opaque POS labels and
source-read failures remain separate; admission does not certify a recovered
word as valid. Repeated and undeclared form payloads remain verbatim with E203,
not rewritten into a declared marker.
The standalone-word view selects the root's body, prefixes and suffixes from
the same placed walk. Each selected token owns its checked spelling. Word
admission then applies the model's lexical policy to those observed values.

Tree-sitter retains the original word spelling as a borrowed nonempty
slice. Lowering admits the existing word pieces by observing a nonempty
text or shortening leaf. It no longer concatenates cleaned text and
constructs a temporary word before replacing its contents. A recovered
body with no pieces remains incomplete, while pieces with no qualifying
text report E245. An admitted body is consumed into a word, folding its
authored spelling only for a phonetic `@u` form.

```mermaid
flowchart TD
    Pieces[Source-bound word pieces] --> Empty{Any pieces?}
    Empty -->|No| Incomplete[Incomplete recovery]
    Empty -->|Yes| Text{Nonempty text or shortening?}
    Text -->|No| Rejected[E245 and rejected word]
    Text -->|Yes| Admitted[Admitted word body]
    Admitted --> Word[Consume pieces into Word]
```

The word/replacement, nonword and quotation annotation hosts, angle/phonology/
sign groups, scoped lists, code-switch wrappers and tier bodies likewise admit
their selected ranges at the producer. Kind and required-presence proofs survive;
the range phase does not certify nested payload validity. The four bracketed
cores' required-presence proof excludes delimiter ERROR/absence, so their dead
delimiter reporters and the angle-group extent fallback are removed. Lexical
MISSING delimiters still supply their actual zero-width positions. The precode
decoder needs only its syntax outcome after its enclosing tier-body admission;
source refusal cannot be mistaken for an absent or malformed precode.
These are selected-carrier transitions, not a whole-tree prepass or a claim of
faster parsing; transient carrier layout and counted admission work are separate
from throughput measurements.
The language suffix is deliberately one immediate token, not a structured
code-list CST. Its adapter takes only the source-bound `WordLangSuffixNode`.
Bare `@s` takes the shortcut route. Both parsers send the text after `@s:` to
the model's explicit payload constructor. It admits the entire ordered list or
refuses it. Tree-sitter anchors such a refusal to the producing token.
Registry validation reads the admitted codes.
The governing marker borrows the suffix or its enclosing span. The shortcut
rule consumes the same utterance context for either spelling. An explicit
marker checks all candidate codes into one collection of findings.
Replacement extraction uses the same proof for its first and repeated word
slots. No word-position counter is needed to describe an impossible
composite Missing state. Zero-width words, unreadable source, delimiter recovery,
Error/Absent slots and refusal of an empty replacement remain separate checks.

Main-tier linkers, endings, final-code groups and bullet timestamp fields also
consume selected-range admission at their producers. Linker decoding accepts
only its source-owned node, not a node plus independently chosen text; its
failure prevents tier-body construction after sibling recovery is reported.
Ending decoding uses one readable carrier rather than zipping raw and associated
iterations or reprojecting the bullet group. Linker source order and lexical
placeholders are retained. Bullet recovery refusal, numeric overflow precedence
and start-before-end leading-zero reports stay separate from source readability.
The existing postcode token decoder and shared terminator mapping remain the
policy owners; this migration adds no grammar, validity or wire-format rule.

MOR item collection has a private one-way admission state. Items and failure
health cannot be supplied independently to finalization. Any item, separator or
terminator failure rejects the collection; subsequent traversal still reports
diagnostics but cannot revive it. Finalization handles that rejection before
checking for an absent terminator, preserving diagnostic precedence. Source
failures and lexical/structural recovery remain explicit.

Within each MOR word, the generated selected-range transition retains the
compiled kind proof before POS, lemma and repeated features are decoded.
Each feature separately admits its hyphen/value positions. Lexical decoding
therefore receives checked slices rather than performing fallible source reads.
Displaced children are reported before each consuming transition, preserving
their diagnostic order without cloning recovery. Range failure still propagates
as internal failure to the item boundary. A Missing POS/lemma slot, the pipe's
local missing report, the hyphen's recovery-backstop policy and the feature
value's shared Present/Missing refusal remain separate. The POS and lemma
texts are then admitted by the model (`PosCategory::new`, `MorStem::new`),
which own emptiness and the registry's character classes, so the parser keeps
no empty-text check of its own. This is not a whole-tree prepass. Delimiter checks and larger
transient carriers are additional costs, not a parsing-speed claim.

The low-level `@ID` header entrypoint likewise takes a
`SourceBound<IdHeaderNode>` rather than an independently supplied node and text.
Header, contents and required/optional field projections retain that source
association. The contents consume generated selected-range admission once,
including structural positions, before required or optional payload decoding.
Those readers accept only readable slots and no longer return a source-read
failure: text comes from their checked fields. Admission failure flows as an
internal producer error rather than an empty field or invalid CHAT.
Required-field rejection, omitted optional values, displaced-node reporting and
the whole-tree recovery backstop retain their policies. Required field policy
has one speaker/role owner; optional reading returns only `Option<String>`.
Language components retain their own source-bound lowering. This is not a new grammar, a whole-tree
range prepass, or a change to the public `ChatParser` trait's ID-fragment API.
Checking the wider selected carrier is not a parsing-speed claim.

All six dedicated structured-header dispatch paths (`Languages`, `Participants`,
`ID`, `Media`, `Situation`, `Types`) retain source-bound nodes through one
shared diagnostic-forwarding wrapper. No path in this family accepts a separate
source argument. Situation text and the three Types fields are read through
source-bound projections; unreadable ranges are internal failures, not missing
authored text. Missing-field recovery, Types field order and its first-missing-
field short-circuit are unchanged. This does not assert readable child ranges
before their checked reads or certify recovered headers as valid.

The low-level `%mor` tier entrypoint takes
`SourceBound<MorDependentTierNode>` from the existing parse owner, with no
independent source argument. Dependent-tier dispatch retains this capability
through tier/contents extraction, choice and repeat projection, and item
admission. Each tier, contents, item and post-clitic carrier consumes generated
range admission before lowering. Present leaves retain checked source slices;
there is no parallel selected-field read path or private read-admission wrapper.
Displaced nodes still use the shared recovery collector in their existing order.
Word, post-clitic and feature decoding also retain source-bound nodes, and
POS/lemma/feature text comes from admitted fields rather than a second UTF-8
decode. Source-binding and grammar/kind-admission faults propagate as `CstFailure` to the
owning item boundary, without becoming missing POS/lemma diagnostics.
String-based fragment APIs are unchanged. Tier-body, main morphology-word,
post-clitic, contents-item and repeated feature boundaries consume canonical-grammar admission: their
composite-node Missing state is uninhabited in the generated slot type. This
does not by itself prove required presence or nonempty lexical payloads.
The ordinary tier envelope separately consumes required-presence admission;
nested positions retain the recovery states allowed by their own types.
Selected nested sequences of fixed terminal positions now retain an
arity-indexed decision array through construction. Their members cannot be
absent, so GEM labels, replacement annotations, language-code groups and
bracketed phonology/sign content no longer carry an absent-member fallback.
Shared list helpers retain the generated absence axis for both root positions
and selected separator/item pairs. Lexical MISSING, ERROR, outer absence,
empty repeats and absent optionals retain their existing handling.
Displaced-node and lexical missing-placeholder recovery remain. Structural
delimiter recovery uses the retained slot evidence with
the owner's source. POS, lemma and feature-value tokens still permit Missing;
the enclosing composite feature does not. Source ownership alone would not
justify this narrowing.
The contents alternative remains a mixed choice with its own Missing/Error/Absent
handling. Both admitted terminator choices use the shared exhaustive terminator
conversion; admission does not invent a new terminator or whitespace policy.
One exhaustive variant table supports the actual raw main/WOR and ranged MOR
terminator carriers, deriving spans from their concrete leaves. Checked source
projection is emitted only for the ranged lexical MOR choice's missing slot;
unused carrier phases and speculative projection implementations are absent.
Admitting prefix, separator, newline and clitic-tilde ranges adds checks and enlarges transient
carriers; it does not add lexical policy or establish a speed improvement.

The low-level `%gra` entry likewise requires a source-bound node. Dispatch,
tier/contents extraction, repeated pairs, relations and field text retain the
same source owner. A single root reading derives separator provenance before
consuming selected range admission; its private range phase retains both until
the tier/separator result is consumed into document attachment. The contents
transition also admits its inline repeat pairs; relation roles project only
their matching field and diagnostic parent from the whole admitted relation.
There is no separately pairable field/context input. Index, head and label
admission retains its existing order and numeric/empty checks; source faults
propagate as `CstFailure` to dispatch
instead of dropping a relation and misclassifying a producer failure as CHAT
invalidity. `GraLowering` records each declared relation's actual outcome and
consumes collection with `finish(location) -> ParseOutcome<GraTier>`. Any
rejection irreversibly rejects the graph. Root syntax recovery also rejects,
including text outside declared relation slots. Diagnostics continue to be
collected; neither parser constructs a partial graph or a completeness flag.
File parsing retains the original tier as UnparsedGra, including through JSON;
fragment parsing returns rejection. Builders and JSON import do not certify
source origin or CHAT validity. Tier
admission is total (`tier_parsers::admission::TierAdmission`, since
2026-10-19): a source-bound tier is either a consumed `TierRecovery`, which
only the whole-tier reporter accepts, or a `HealthyTier`, the proof that no
descendant is ERROR or MISSING. The typed `%mor` parser takes the proof, so a
`Missing` or `Error` slot inside it is a producer fault
(`CstFailure::RecoveryInsideHealthyTier`), never a CHAT diagnostic; the other
tier parsers still take the bare node the proof wraps.
The whole-tier reporter takes the recovered tier's typed source. The node type
supplies the diagnostic label, and reporting returns the same source for
retention. The walk follows ERROR/MISSING summaries and skips clean sibling
subtrees. Concrete findings take precedence. When the native summary yields
no reportable child, E316 describes the actual tier range. A zero-width
recovered GRA index therefore remains recovery at the fragment boundary. Root/body
displacement order and lexical recovery remain explicit. Range failure refuses
the owner as `CstFailure`/E001, not empty CHAT. Native APIs and document
attachment consume the same lowered tier.

```mermaid
flowchart LR
    tier[Source-bound tier node] --> summary[Read the native recovery summary]
    summary -->|Clean| healthy[Admit HealthyTier]
    summary -->|Recovery| recovering[Retain the typed node in TierRecovery]
    recovering --> walk[Report recovery using the node type's tier label]
    walk --> retention[Retain the same tier bytes in their original slot]
    healthy --> parse[Run the tier body parser]
```

String-based grammar-tier and relation fragment APIs are unchanged.
Compiled-grammar admission narrows the tier-body and repeated relation
carriers: composite `gra_contents` and `gra_relation` cannot be Missing.
The ordinary tier envelope separately proves required body presence; its body
cannot be Error or Absent. Nested recovery retains its own policy; lexical
whitespace, index, head and label recovery remain. Declared-versus-lowered
relation accounting still comes from the same traversal and is not inferred
from this composite-node proof.

The low-level `%sin` entry carries source ownership through group choices,
repeats, tokens and whole-group fallback. Its root reading consumes selected
range admission before lowering, and document attachment consumes the same
lowered tier. Groups, the flat/bracketed choice with
its inline sequence, and grouped contents with token repeats admit their whole
selected carriers before decoding. Whole-group fallback receives that admitted
group, whose retained parent supplies text; no unrelated group/context can be
paired with a choice. The explicit `EmptyText` constructor verdict retains
empty-token omission without discarding an unrelated error.
Internal source failures propagate to
dispatch as `CstFailure`; they cannot become an empty token list or trigger
recovery fallback. Existing empty-token and whole-group recovery policies remain.
Document `has_error` still reports and drops Sin; it does not attach a recovery
placeholder. The native tier envelope consumes required-presence admission,
so a missing required body is not an empty-tier recovery branch.
These source/range facts do not prove CHAT
validity, universal recovery reachability or a speed improvement.
This does not alter `%phoaln`/`%phoint` or the string fragment APIs.

The shared `%pho`/`%mod` decoder also retains source ownership through tier
selection, repeated groups, compound words and whole-group fallback. Its typed
tier variant determines both the extractor and model tag. Low-level entry points
accept `SourceBound` and return `CstFailure`; internal faults propagate to dispatch,
never into empty-content or recovery branches. Compound spelling, empty-content
omission and string fragment APIs retain their policies; recovery handling is
bounded by each generated position's admission, as described next.

Both families consume compiled canonical-grammar admission at their tier,
group-list, group-choice and grouped-content boundaries. Generated `KindSlot`
carriers exclude Missing for the admitted composite bodies, groups,
grouped content, `pho_words` and `sin_word`. The ordinary tier envelope
separately excludes Error/Absent at required positions. Mixed choices and
nested positions retain the recovery states their types permit, including
whole-group fallback; displaced nodes and lexical whitespace Missing remain
explicit. Empty-token omission and string fragment APIs are unchanged.
Grammar/source admission failures propagate as internal
failures rather than taking any CHAT recovery branch.

`%wor` marker construction retains its already-admitted source-bound comma,
tag and vocative nodes, so it has no second fallible byte decode that could
silently drop a separator. Its source-bound language-token and
dependent-tier body readers use checked range admission and report internal
failure before lexical or empty-content policy is applied.
The tier, body and word-item extractors also consume compiled canonical-grammar
admission: body, language-code and standalone-word composite slots exclude
Missing. Required-presence admission separately narrows the ordinary envelope.
Mixed word/bullet/marker choices, lexical whitespace and
terminators still retain their recovery states; Error, Absent and displaced
children remain explicit. The admitted terminator choice uses the same exhaustive
mapping as other tiers. No clean-tier assumption substitutes for those types,
and source admission does not prove timing completeness or CHAT validity.
The free-text dependent tiers (the nine bullet-payload tiers, the fifteen
simple text-like tiers and `%x` user-defined tiers) also extract under compiled
canonical-grammar admission. Each optional-present body uses
`SelectedNonMissingKindSlot`: selection excludes absence and the exact-kind
proof excludes composite Missing. An ERROR body remains recovery, not text.
The separator reader consumes only a present `tier_sep`, keeping its recovery
payload producer-owned. Error, an absent optional body and displaced children keep
their diagnostics. Header and field readers whose callers hold both narrowed
and plain kind slots stay generic over their recovery payloads
(`AnyKindSlot`); a placeholder there only refuses, so one body serves every
reading.

Dependent-tier dispatch matches the source-bound tier once. Each route uses
one selected envelope for its body range and content. The `%mor`, `%gra`,
`%pho`, `%mod` and `%sin` paths carry a clean native recovery decision into
lowering. A recovered subtree is reported and its original line retained.
The direct GRA CST entry point also accepts recovery-bearing input and
observes its own root. `%wor` locates its nested body and carries the parent
span through lowering or raw retention.

The text paths keep the generated body kind, including picture references
in `%com` and uninterpreted content in `%x` and unsupported tiers. The
unsupported rule uses its broad carrier for boundary positions and anonymous
body fragments. A present simple body yields a borrowed `NonEmptyStr`.
Plain text and timing retain that body in the model. The Phon companion
model borrows the exact line through section parsing and copies it if
recovery retains the source. Each route constructs one entry with its
optional original range before the utterance builder attaches it.

```mermaid
flowchart LR
    native[Source-bound dependent tier] --> choice[Project the concrete tier once]
    choice --> shared[Selected structured envelope]
    shared --> health{Native recovery summary}
    health -->|Clean| body[Lower the admitted body]
    health -->|Recovered| raw[Report and retain the original tier]
    body -->|Parsed body| entry[Produce a single located entry]
    body -->|Rejected body| raw
    raw --> entry
    choice --> text[Selected text or Phon envelope]
    text --> borrowed[Read bullet content or observe borrowed text]
    borrowed --> entry
    choice --> custom[Selected custom or unsupported envelope]
    custom --> literal[Keep the original label and uninterpreted body]
    literal --> entry
    entry --> attach[Utterance builder attaches the entry]
```

The ordinary grammar supplies the separator and newline positions. Displaced
recovery keeps its bound source and is reported first. Optional absence, empty-content
validation, recovery-body diagnostic order and the existing timing/Phon content
parsers keep their separate policies. These root transitions do not certify
every parser field or prove CHAT validity.

Dependent-tier entries also retain optional, producer-owned content-range
provenance. Tree-sitter selects the interval between the source-bound separator
end and newline start (nested inside the `%wor` body); re2c retains the same
boundaries from its lexer/token/span owner. The range includes original body
whitespace and continuations, excludes the actual line ending, and can be known
empty. It is never inferred from label length, rendered text or newline width.
Unknown boundaries, programmatic construction and JSON imports return `None`
from `content_span()`. Recorded geometry participates in span shifting but not
JSON, schema or semantic equality. It locates original source and does not
certify valid recovery content or the spelling of a subsequently modified model.
Re2c token exhaustion alone does not prove physical EOF: an early lexical stop
leaves ending geometry unknown instead of inventing the unconsumed buffer end.

The nine bullet-payload tiers likewise consume selected root range admission
before lowering the body. One reader (`lower_document_bullet_tier`) accepts a
whole `RangeAdmittedChildren`, with the body projection emitted from the
existing per-tier policy catalogue, including `%com`'s picture-capable carrier.
The same selected extraction supplies displaced recovery before admission.
There is no public tier lowering over a CST node: the former `api::tiers`
entry points took a `SourceBound`, which the public `parse_source`
and the generated views hand out, and returned a tier no admission judged
(`parse_com_tier` returned `Parsed` after reporting displaced recovery). Tier
parsing is public only through `ChatParser`, whose one admission refuses a
recovered tier. Optional
empty bodies, malformed-body reporting, label policy and wire formats remain
separate. The nested bullet/inline-picture parsers retain their existing
source-bound reads; selected root admission is not a claim that every nested
field is range-admitted or that recovered content is valid. Larger admitted
carriers and counted selected checks are costs, not a speed or peak-memory claim.
Misplaced-linker diagnostics likewise retain source-bound token text instead of
substituting a grammar name. Recovery collectors and main-tier language precodes
report unreadable coordinates as internal failures; an unreadable word-recovery
range is not an invalid control character and must not advise editing the CHAT.
The same distinction applies to generic, dependent-tier and utterance recovery
admission. An unreadable range produces an internal-failure diagnostic before
the readable-recovery classifier can run; utterance admission still taints every
potentially affected alignment domain. This does not change the diagnostics for
readable malformed CHAT or turn recovery into validity.
Structured-tier recovery keeps its generated `SourceBound` through
`source_slice()` and source-associated child traversal. The recursive reporter
accepts no independent source string and passes admitted recovery text directly
to the classifier. It retains ERROR/MISSING traversal boundaries, tier context,
diagnostic order and explicit internal failure on an unreadable child range.
Utterance recovery slots likewise retain their generated `SourceField` until
read admission. Their reporter accepts no independent node/text pair; equal
source bytes from another parse do not establish ownership. Unidentified
recovery still taints every potentially affected alignment domain, and failed
range admission remains an internal failure rather than CHAT invalidity.
Gem-label and option-name accumulation also rejects a failed source read rather
than returning a shortened label or incomplete flag set. Their outcome types
distinguish rejected admission from a genuinely absent label or empty options.
Participant entry lowering consumes the generated range-admitted carrier:
speaker/name/role slices are checked before decoding and read without another
fallible source operation. Missing/Error/Absent states, name order, role admission
and displaced recovery diagnostics remain. Admission failure reports internal
failure at the entry boundary and rejects the entry; it cannot expose a partial
name whose final word would be mistaken for a role. Only displaced-node evidence
is copied across the consuming transition, then released on success.
This opt-in costs storage: reference code+role and code+name+role entries perform
3/5 checks; repeated reads add none. Inline carrier storage grows 224 to 288
bytes, with 200 to 264 occupied bytes per repeated word group on the measured
64-bit build. The admitted owner occupies 360 bytes. These are transient layout
figures, not peak-memory or throughput claims; malformed/recovery entries may
also need storage for retained displaced evidence. Public APIs and grammar are
unchanged.
Gem headers retain `SourceBound` through their optional separator/text group
and free-text choices. Label lowering accepts no independent source string;
admitted text pieces need no second byte decode. Bare markers, missing/error
positions, continuation spacing and displaced-child reporting retain their
existing semantics. A node from an independent parse cannot enter this lowering
through another parse's owner, even when both inputs have identical bytes.
Unknown-header recovery preserves the authored header text, never a grammar-node
name substituted after a failed read. `HeaderSite` retains its admitted text;
transitional raw-node construction returns `SourceBindingError` and its callers
propagate internal failure. A rejected header fragment does not construct a
throwaway unknown-header model before returning its diagnostics.
The shared bullet/text-tier reader similarly propagates `CstFailure` through
its typed adapters to dependent-tier dispatch. A failed source-bound read cannot
become a successful empty payload. Authored empty optional bodies still lower
as empty content for validation, and malformed slots retain recovery diagnostics.
Nested segment reads use the same fallible transition: text, leaf and missing-node
source admission must succeed before accumulation can return `BulletContent`.
A failed read rejects that content instead of silently omitting a segment.
Inline bullet lowering likewise propagates source-binding failure separately
from malformed timestamp rejection; ordinary bullet recovery is unchanged.
The `%wor` timing adapter preserves its existing alignment-owned rejection
policy for malformed timestamps, but explicitly reports admission faults
as internal failures instead of silently discarding them with `.ok()`.
Main-tier body lowering preserves its source-bound ending through extraction.
Failure to read the body content or ending propagates as `CstFailure`; it cannot
produce a successfully constructed empty body. Structural recovery remains
separate from these producer failures.
All structured timestamp consumers pass `SourceBound<BulletNode>` to the
shared reader. Start/end fields retain that association through generated field
projection and checked reads. There is no independent source-string argument
to mismatch with a bullet, and unreadable fields report producer failure rather
than masquerading as missing timestamps. This changes neither overflow nor
leading-zero policy.
The Tree-sitter backend (`talkbank-parser`) and re2c backend
(`talkbank-parser-re2c`) have equal standing in the
[shared model's design](parser-backends.md#equal-backends-one-shared-model).
Tree-sitter was prototyped first and is currently the CLI default and
incremental LSP backend. Select re2c with `chatter validate --parser re2c`.
Those implementation facts do not grant either parser ownership of the model
or authority to define CHAT validity. Both can motivate shared-model changes,
including explicit malformed or recovery states.

Both backends locate a doubled interposed-word delimiter at the first colon.
The re2c lexer keeps the rejected event's token range. A following interposed
event, nonword event or pause receives its own admission. A following
annotation may need the lost host, so that shape goes through the ordinary
recovery path.

```mermaid
flowchart LR
    tokens[Interposed prefix and adjacent extra colon] --> word[Admit the contiguous word]
    word -->|word present, independent follower| reject[Report this colon and skip this event]
    reject --> resume[Continue with the next item]
    word -->|unreadable word or uncertain attachment| general[Ordinary main-tier recovery]
```

The finite reference workflow checks editor-facing source ownership after
lowering: byte offsets at main/dependent-tier starts and interiors select the
owning utterance, while headers, EOF and a turn's exclusive end do not select
that finished turn. These are byte coordinates, including multiline tiers,
not character indices. This does not prove that source-free reconstructed ASTs
have usable spans.

Model access is also distinct from validity. The missing-ID E522 spec still
exposes both declared speakers through `declared_speakers()`, but the speaker
without an ID has no `id_metadata()`. The participant-map join contains only
the materialized ID record. Diagnostics remain present; a UI may display the
declaration without fabricating metadata or certifying the file as valid.

### Flow-tier termination

The free-text `%flo` reader and its consumers share one terminator spelling
table. It determines the maximum suffix length, the typed token and its
writer. After separating any final media bullet, the reader tries possible
suffixes from longest to shortest and skips positions inside a UTF-8 scalar.
The validator and redactor use the same observed terminator and bullet.

```mermaid
flowchart LR
    body["Borrowed %flo body"] --> timing["Select optional final media bullet"]
    timing --> suffix["Inspect bounded suffix starts"]
    table["Closed terminator spellings"] --> suffix
    suffix --> reading["FlowReading retains the token and bullet"]
    reading --> validity["Validation reads the final and misplaced markers"]
    reading --> redaction["Redaction preserves the final marker and timing"]
```

## Tree-Sitter Parser

Generated recovery capabilities should survive through diagnostic helpers.
For example, the empty-colon reporter requires `KindMissing<ColonNode>`, not
an arbitrary colon node followed by a zero-width test. The producer already
distinguishes a present token from a missing placeholder. Retaining that state
does not establish that CHAT fixtures reach it: deleting a speaker colon still
produces generic E316 recovery, and E322 remains deferred.

An `ERROR` child in main-tier contents is recovery evidence, not a word suffix.
The parser reports its source-associated location without appending guessed
text to a preceding word, annotated word or replacement. An `@` prefix or a
marker-like character sequence cannot establish lexical ownership. The
whole-tree recovery backstop remains active; removing that text heuristic does
not remove recovery diagnostics or certify a recovered model as valid.

The canonical corpus contract checks the main-tier word traversal against both
reference files and error-spec fixtures: each retained word's raw spelling
equals its own UTF-8 source span, including in documents with parse errors.
This verifies source ownership, not validity of those recovered documents or
exhaustive coverage of all possible recovery trees.

The `talkbank-parser` crate wraps the tree-sitter C parser and converts its concrete syntax tree (CST) into the `ChatFile` model.

Full-file parsing is the canonical entry point. Isolated CHAT fragments are
parsed through the shared `ChatParser` entry points (`parse_word`,
`parse_main_tier`, `parse_dependent_tier`, and so on), which `TreeSitterParser`
implements through `ParserBackend` like every backend.

### CST → AST Pipeline

```mermaid
flowchart LR
    chat["CHAT text<br/>(.cha file)"]
    grammar["tree-sitter grammar<br/>(grammar.js → parser.c)"]
    cst["CST associated with<br/>its original source bytes"]
    walker["Source-bound typed traversal<br/>and Rust lowering"]
    ast["Model, when buildable,<br/>and diagnostics"]

    chat --> grammar --> cst --> walker --> ast
```

The parsed-source owner retains the original bytes alongside the CST. This
does not mean every whitespace byte has its own tree node. Rust lowering
extracts semantic information through the generated typed traversal layer,
described next. Source association, successful lowering and semantic validity
are separate contracts; the AST is not a byte-for-byte copy of the source.

### Source-preserving document and participant lowering

Document classification retains generated source-bound capabilities for both
complete and recovered documents. Associated child projections carry the
producer's source through lines and header dispatch without repeated
root-membership searches. Header fragments use the same dispatcher with their
already admitted wrapped-source slice.

Whole-file model lowering consumes an `ObservedFileSource`: its private
constructor reports the shared lexical findings over the complete input, then
binds the producing CST and that same diagnostic sink. Cold parsing, initial
and subsequent editor revisions, source-retaining parsing and tier-replacement
admission all cross this one boundary. Forbidden controls therefore remain
visible even in free text or in a tier selected for removal, and each parse
reports them once. Observation allows recovery; it does not certify validity.
The raw CST-only API retains its separate structural contract.

The generated `ParsedSource` owner also admits a fresh native parser session.
It resets suspended work before associating the next input with a tree;
otherwise native continuation could retain the previous input's prefix under
the new source identity. Explicit incremental reuse through an edited old tree
is preserved. The generated controlled entry distinguishes completion,
interruption with a caller-owned reason, and native unavailability, resetting
incomplete work before returning. Chatter's existing parser entrypoints use
the run-to-completion policy; this update does not install an editor deadline
or promise native parser termination.

A tree is reused only by the owner that parsed it. `ParsedSource` and the
editor's owning document are made only by the grammar's own parser, and an
old tree reaches a parse only through the runtime's consuming edit
transitions, which derive the edit from the two texts. No caller supplies a
raw old tree or an edit, so a stale tree cannot be paired with new text; the
boundary test that reused an unedited tree after deleting its input was
deleted with the API it probed. Range refusals remain where the parser
itself reports a range that is not a UTF-8 slice of its source.

The editor uses `TreeSitterParser::parse_chat_file_revision` and its opaque
`ParsedRevision`. A revision owns its text and the tree parsed from exactly
that text (the generated runtime's `Document`). The next transition takes
the new text and the previous revision by value: the runtime's verified
kernel derives the edit between the two texts, the old tree is reparsed, and
the owner of the new text comes back. When the native parser produces no
tree, the call reports one internal diagnostic and returns a
`RefusedRevision` holding the previous revision, unchanged, and the text.
The LSP owns no edit calculator and stores no separately replaceable
source/tree pair. `ParsedRevision::root_node` borrows the revision for
structural queries. Structural CST queries remain distinct from model
admission and do not certify recovered CHAT as valid.
Utterance lowering consumes an ordered walk from its source-bound view. The
walk selects the main tier and carries each dependent tier's source slice to
the exhaustive `DependentTierChoice` decoder. Parse-health handling and tier
dispatch keep the same source and placement evidence. User-defined `%x` tiers
retain the observed label and uninterpreted body. Optional empty bodies and
listed recovery remain visible through lowering.

Participant list and media header readers use the placed members of their
rule views. The participant speaker and name/role words retain their own
checked slices. A `MediaFilename` still passes its shared model constructor
after the view selects its exact token. Listed recovery stays with the
owning header and its source coordinates.

The filename check borrows an already canonical Unicode spelling. Identical
names are checked together, with one normalized string shared for both sides
when required. For different source spellings, the match carries each
canonical name and its ASCII case result forward into the diagnostics.

```mermaid
flowchart LR
    Names["Media name and transcript name"] --> Exact{"Same spelling?"}
    Exact -->|"Yes"| One["Check NFC once"]
    Exact -->|"No"| Two["Borrow or normalize each spelling"]
    Two --> Match{"Canonical names match with ASCII case folding?"}
    Match -->|"No"| E531["Name mismatch"]
    Match -->|"Yes"| Findings["Report case and normalization findings"]
    One -->|"Decomposed"| Both["Report both original names as noncanonical"]
```

The thirteen scalar/text headers and the single-value
`@Number`, `@Recording Quality` and `@Transcription` headers use the same
source-associated reader. Their entry points cannot take an independently
selected source, and model constructors receive borrowed checked payloads.
`HeaderSite` keeps the rule's placed walk. Its source and listed recovery
children come from that walk. When the body is empty, the same placements
supply its separator. Qualified empty headers reuse their existing header
view. The exact line text is prepared when a header is retained as unknown.
The two-slot `@Birth of`, `@Birthplace of` and `@L1 of` headers do likewise:
their participant slot requires generated `SpeakerNode` identity, and the
admitted result distinguishes `SpeakerCode` from borrowed value text. A failed
speaker read still prevents value decoding. The old owned-string slot reader
has no callers and is removed. Comment headers retain association through body
admission too; the bullet-text adapter receives that same source-bound node,
with no separate source argument. `HeaderSite` has only the producer-bound constructor,
so diagnostic sites cannot be built from independently paired nodes and input.
Options lowers its placed flags from the source-bound header view. Source ownership does not by itself exclude
recovery states or certify semantic validity of source-admitted values.

The `@Participants` and `@Languages` lowerers keep the generated
`SourceBound` value until a declaration is admitted. Only a rejected
outcome copies the original header bytes into an unreadable model.
`@ID` uses the same source-bound text at its rejection edge, so it never
indexes the transcript a second time for those bytes.

The participant metadata reference declares participants and writes their IDs
in different orders. It carries ages with years only, years and months, and
all three components. Both parser models and the validating JSON import
preserve the exact written age and distinguish an explicit zero month from
an absent month or day.

```mermaid
flowchart LR
    View["Placed header walk"] --> Site["HeaderSite with source and placements"]
    Site --> Complete{"CompleteBody admission"}
    Complete -->|"Written body"| Value["Lower the located value"]
    Complete -->|"Empty body"| Separator["Read the already placed separator"]
    Separator --> Empty["Empty header"]
    Complete -->|"Rejected body"| Recovery["Retain the original header line"]
```

### Source-bound deterministic views

`generated_views.rs` owns Tree-sitter's source association and rule views.
`ParsedSource` retains the producing bytes and tree, exposes their root as a
checked `SourceSlice`, and can release the tree for incremental editing only
after active borrows end. Source slices come from the root or its native
descendants. Native node IDs may be reused by incremental parses, so an API
that accepted a raw node ID alongside a different parse could misattribute
source ownership. Consumers can select by source coordinates through the
owned tree, and `SourceSlice::typed` refines a selected node's concrete kind.

```mermaid
flowchart TD
    input["CHAT bytes"] --> parse["ParsedSource"]
    parse --> root["Checked root SourceSlice"]
    root --> source["source_file view and outer siblings"]
    source --> actual["Native full_document"]
    source --> error["Native ERROR admitted as ErrorSource"]
    actual --> canonical["Ordinary full_document view"]
    error --> recovered["RecoveredView with placed surviving children"]
    canonical --> lower["Shared document lowerer"]
    recovered --> lower
    source --> siblings["Report outer sibling recovery"]
    lower --> lines["Line, header, utterance and dependent-tier views"]
    lines --> model["Located CHAT model"]
    lexer["re2c lexer and parser"] --> model
    model --> validation["Alignment and semantic validation"]
```

The [grammar workflow](../contributing/grammar-workflow.md) describes the
separate Tree-sitter and TSGU producer pins. At runtime, Chatter admits the
generated tables against the linked language once. A rule view walks the
native sibling list and retains its decisions in order. The selected positions
offer `SourceMember::Present`, `Missing` and `Absent`. A native ERROR or a child
that could not fill a position remains in the ordered walk as listed recovery.
Grammar supertypes such as `HeaderChoice`, `DependentTierChoice`,
`TerminatorChoice` and `BaseAnnotationChoice` give exhaustive bound alternatives
over a selected child. Sequence and repeat alternatives retain their named
view bodies.

Parser lowering reads already checked slices. It preserves the actual span of
words, bracketed material and ordered annotations, including the markers in a
retrace chain. The Phon, sign, WOR, MOR and GRA lowerers retain their existing
model admission edges. For example, a selected word and its timing bullet enter
the WOR word builder together, and a decided terminator retains the location
of its concrete token. Source-bound scalar and structured header readers
carry the exact header line to their model or explicit refusal. The separate
`CompleteBody` proof still protects headers that would otherwise present
truncated content after native recovery.

Repair and review use the same source producer. Their coordinate lookups
descend through owned slices to the enclosing carrier. A checked view selects
the repairable media filename or the structured field to inspect. The lookup
keeps the original byte range, and the repair policy still decides whether that
field warrants an edit.

Unreadable UTF-8 ranges and mismatches between the linked parser and generated
views are producer failures. Chatter sends those through the internal-fault
boundary. Recovered syntax stays in its available typed state, and validity
still belongs to model validation. The currency test checks the generator stamp
and contract digest. The reference agreement test checks native child
placement. The authored example suite checks the two parsers' models and
the downstream language path.

### Error Recovery

Tree-sitter can recover from unexpected input using `ERROR` nodes and missing
token placeholders. Rust lowering interprets that recovery evidence and
reports diagnostics through `ErrorSink`; a whole-tree backstop also reports
recovery regions. `DocumentRoot` supplies the original syntax tree and source
together, so sibling recovery remains visible even when lowering selected a
complete document. The backstop and local displaced-node handlers use the same
`RecoverySubtree` walk.

The pinned Tree-sitter engine includes inserted MISSING tokens in its error
summary and propagates child recovery to their ancestors. The walk uses
`has_error()` to skip clean subtrees before opening a child cursor. A subtree
with recovery carries one of three states. Only an actual ERROR can be
admitted as a document wrapper. A MISSING newline is checked at its insertion
point. Its final-line exemption applies only at EOF. When a missing newline
joins two utterances inside a recovered document, its syntax finding survives
even if validation also reports the missing `@End`.

```mermaid
flowchart TD
    root["Original syntax scope with its source"] --> recovery{"Tree-sitter recovery summary"}
    recovery -->|Clean| skip["Skip subtree"]
    recovery -->|Recovery| shape{"Admitted recovery shape"}
    shape -->|Recovery in descendants| descend["Visit children in source order"]
    shape -->|ERROR node| wrapper{"Accounts for the document?"}
    wrapper -->|Yes| descend
    wrapper -->|No| diagnose["Emit located syntax finding"]
    shape -->|MISSING token| eof{"Omitted final newline?"}
    eof -->|Yes| omit["No finding"]
    eof -->|No| diagnose
    descend --> recovery
```

Findings flow directly to the caller. Whole-document lowering excludes withheld
subtrees by CST identity. When the syntax tree needs a backstop, the region
sink retains a compact footprint of the diagnostics it forwards. It records
nonempty spans for overlap checks and keeps zero-width findings by exact byte
and diagnostic code. Ordinary lowering without syntax recovery forwards its
findings without building a footprint.

The backstop consumes the recorder before traversal. It seals the nonempty
spans into a sorted union and uses binary search to find the first possible
overlap. The backstop also checks for a prior zero-width finding at the
candidate's starting byte with the same code. Findings emitted during the
backstop cannot add coverage to its sealed input.

```mermaid
flowchart TD
    lower["Region lowering"] --> diagnostics["Forward each original diagnostic"]
    lower -->|"Syntax tree needs a backstop"| footprint["Collect span and insertion evidence"]
    footprint -->|Consume recorder| sealed["Sorted interval union and exact insertion keys"]
    sealed --> overlap{"Backstop finding covered?"}
    overlap -->|Yes| skip["Keep the region finding"]
    overlap -->|No| diagnostics
```

Recovery can retain useful surrounding structure, but does not guarantee a
complete or valid model. Lowering may reject individual elements, and a
full-file product may be unbuildable. Even an empty returned `ChatFile` must
be interpreted together with its diagnostics.

### ParseOutcome

Fragment and many lowering functions use `ParseOutcome<T>`:

- `ParseOutcome::parsed(value)`: retains a value, potentially with recovery diagnostics.
- `ParseOutcome::rejected()`: retains no value; callers are responsible for reporting rejection. The enum alone does not prove that a diagnostic was emitted.

This allows the parser to skip individual malformed elements while continuing to parse the rest of the file.

## Parser Equivalence

The reference journey checks clean parsing, complete validation and CHAT
roundtrip semantics independently for each backend. It also checks valid JSON
against the schema and reimports it through construction validation.

```bash
cargo test -p talkbank-parser-tests --test integration roundtrip_reference_corpus::
```

The parity test compares the two backends' models of the same original source
under LF, CRLF and CR:

```bash
cargo test -p talkbank-parser-re2c --test integration equivalence_tests::equivalence_reference_corpus -- --exact
```

Both checks exercise the authored reference population. Error reporting has a separate
[backend compatibility mandate](parser-backends.md#backend-compatibility-mandate).

## TreeSitterParser API

`TreeSitterParser` is the concrete Tree-sitter backend handle. Reuse an instance
across calls. The shared `talkbank_model::ChatParser` trait also supports
generic callers and backend parity tests; both tree-sitter and re2c implement
it. Its sink methods are generic, so the trait is not a `dyn` trait object.

| Entry point | Returned evidence |
| --- | --- |
| `parse_chat_file` | `ParseProduct::Built` retains a model and diagnostics; `Unbuildable` retains diagnostics without a model. `Built` is not a validity certificate. |
| `parse_chat_file_streaming` | Returns a `ChatFile` and sends diagnostics to the caller's `ErrorSink`. “Streaming” describes diagnostic delivery, not streamed input or incremental parsing. |
| `parse_source` | Returns a fallible source-and-CST owner, not a lowered `ChatFile`. |
| Fragment methods | Return `ParseOutcome` and report diagnostics to a sink, with a caller-supplied byte origin for document coordinates. |

Use the source-included recipes for
[parsing and validation](../chatter/integrating/library-usage.md#parsing-and-validating-a-chat-file)
and [custom diagnostic handling](../chatter/integrating/library-usage.md#custom-error-handling).
For editor reuse, see [source revisions](#editor-source-revisions): the
revision-aware owner binds edits to its own prior text instead of asking a
caller to coordinate an independent old tree and source snapshot.

### Diagnostic coordinates

Fragment parsing adds the caller's offset to model spans and
diagnostic document locations. `FragmentSource` admits the complete input
range before parsing and owns this translation for both backends. Admission
checks `origin + input.len()` without overflowing. Input lengths beyond
`u32::MAX` are rejected with E310 and an unknown location. Document origins
can exceed that parser input limit when their complete range fits `usize`.
A diagnostic's `ErrorContext` owns its own
source text, so its highlight remains relative to that text. Wrapper removal
is a separate operation owned by `WrappedFragment`; it projects the synthetic
source before applying any document origin.

Three coordinate spaces meet in a wrapped parse, and two of them are typed.
Wrapper construction admits a reusable `FragmentCoordinates` value from the
caller source and its actual position in the synthetic source. The value
retains both coordinate ranges, including the computed input endpoint.
Retaining the producer endpoint adds one machine word to a live wrapper.
Rebasing consumes a synthetic model through that retained map and checks its
participating spans against the input. Producer-range arithmetic happens
once at coordinate admission. Overflow is a `FragmentCoordinateError` from that
edge. A rebasing failure describes an out-of-input model span.

```mermaid
flowchart TD
    raw[Caller bytes and document origin] --> source[FragmentSource admission]
    source --> wrapper[Assemble synthetic source]
    wrapper --> coordinates[FragmentCoordinates admission]
    coordinates --> retained[WrappedFragment retains both coordinate ranges]
    retained --> parse[ParsedFragment and Synthetic model]
    parse --> rebase[Check model spans with retained coordinates]
    rebase --> model[Document-coordinate model]
    rebase --> refused[OutsideInput refusal]
    retained --> diagnostics[Clip diagnostic extents with the same coordinate map]
```

`FragmentSource` is the witness for the caller's DOCUMENT space (its input and
admitted origin). `Synthetic<T>` is the witness for the wrapper's own space:
every model or span lowered from a wrapper's parse is minted inside it
(`WrappedFragment::parse_file`, `ParsedFragment::lowered`, which the two
lowerers call with the value they built from the tree, and `node_span`), can
be narrowed but neither read bare nor used as a model, and leaves only through
the wrapper's `rebase`, `rebase_tier` (clamped to the caller's input),
`rebase_main_tier`, or its span queries (`covers_whole_source`, `input_span`).
The wrapper takes the caller's admitted `FragmentSource` rather than an
`(input, offset)` pair, so the document range is admitted once, and
`whole_input_error` is the one owner of a diagnostic about the caller's whole
input, placed in document coordinates at any origin. Forgetting the move, or moving twice, does not compile;
coverage checks (`require_complete_input`, `require_complete_tier_input`)
take `Synthetic<Span>` for the same reason. The third space, INPUT-relative
snippet coordinates, arises only inside the diagnostic sink. Introducing the
type on 2026-10-18 surfaced one omission: `parse_header` returned the lowered
header without the move, so payload spans (the `@Media` comma whitespace) came
back in wrapper coordinates. The participant-entry and MOR-word fragment APIs,
which used to hand their synthetic source to another public fragment API as if
it were a document (a second wrapper around the first), lower inside one
wrapper now.

The same ownership rule applies to `SpanShift` on `ParseError`: document
locations and secondary labels shift, but the retained `ErrorContext` text and
its relative highlight do not. Rebasing a diagnostic cannot rewrite an
independent context snapshot. Corpus fragment contracts check this public
operation against parser-produced rebasing, including the inverse shift.

The re2c text-tier APIs share source admission and rebasing. The return
type selects its body grammar. `ComTier` uses the comment lexer condition,
which recognizes inline pictures. The other typed text tiers use the
ordinary text body grammar. The constructor receives the location derived
from the admitted input and returns its model through the same rebasing
edge. The phonology word API consumes a one-item result and moves its word
into the rebasing step.

```mermaid
flowchart LR
    input["Caller text and document origin"] --> source["Admit FragmentSource"]
    type["Requested model tier type"] --> grammar["Select that tier's body grammar"]
    source --> grammar
    grammar -->|Readable content| model["Construct the typed tier with a local span"]
    grammar -->|Rejected| findings["Report source-bound findings"]
    model --> shifted["Rebase with the same admitted source"]
```

Word and main-tier fragments use the multi-root grammar directly, so there is
no synthetic prefix to subtract. They bind the parse owner's root and choose
their typed child through the generated source-associated field. Reading the
child admits its byte range without searching the tree for its identity again.
`MainTierFragment` admits a typed main-tier
node from a `ParsedFragment`, deriving the original input from the same owner
that assembled and parsed the newline-extended source. Capacity admission
precedes allocation; callers cannot supply an independent original input. The
node is admitted only when it covers the complete parse source and the root has no extra
or unexpected content. Lowering consumes that proof together with the original
input, clipping the aggregate tier/content spans to exclude an appended line
terminator. LF and CRLF supplied by the caller remain part of those spans.
Trailing garbage or another tier cannot be silently ignored.
Separator decoding maps a present alternative and a MISSING head of the same
kind through one semantic mapping: the generated missing enum is converted
variant by variant into the choice value its kind names (a measured CHECK
parity case, `*CHI:\t.`, depends on this). There is no unclassified
placeholder: a MISSING node of a kind the choice does not name is not the
choice's.

```mermaid
flowchart LR
    input[Word or newline-completed main tier] --> parsed[ParsedSource owns the tree and input]
    parsed --> root[Read the owning root]
    root --> selected[Project the source-associated choice]
    selected -->|Standalone word and clean syntax| word[Read the word range]
    selected -->|Main tier covers the parse source| main[Read the main-tier range]
    word --> wordmodel[Lower the admitted word]
    main --> mainmodel[Lower and rebase the admitted tier]
```

Marked-token and typed-text decoding share checked node-text admission. Its
typed result distinguishes a range outside the supplied source from a range
that cuts a UTF-8 code point. Marker stripping receives only the admitted text
and still rejects the wrong marker. This boundary proves readable bytes, not
identity with the source that produced the tree; producer-bound slices remain
the stronger API.

Language-list recovery carries its offending node in a `LanguageListFault`
variant: an unexpected first/subsequent code or an unparsable repeated group.
Comma and post-comma whitespace faults have their own variants as well.
The consuming reporter owns the corresponding wording and shared diagnostic
location, rather than accepting arbitrary message text at separate call sites.
Participant recovery follows the same pattern with `ParticipantFault`: list
comma/whitespace/entry expectations retain E506 and list context, while malformed
entry structure retains E316 and entry context. Sharing the reporter does not
merge those policies or remove unobserved recovery states.
Sign-tier token decoding retains either a generated word or the whole admitted
recovery-group carrier in `SinTokenSource`, which retains its checked source text.
Whole-group fallback derives complete text from that carrier's own parent,
preserving one token; an incompatible source is refused before lowering.
Its direct boundary test
does not claim that the fixture itself enters recovery during normal parsing.
Morphology feature-value decoding similarly accepts only its generated node
type, including kind-proven MISSING placeholders, and uses shared checked text
admission. Empty-value and unreadable-source refusals retain their existing
diagnostics; source compatibility is not mistaken for tree/source identity.
`ReadableRecovery::fragment_diagnostic` owns the pairing of a source-located
span with fragment-local display context. Word-error classifications supply
only their code and message; they cannot accidentally use another recovery
node's location or another fragment's context through this constructor.
The generic recovery classifier uses the same constructor for fragment-local
diagnostics. Classifications that need a subspan or full-source context remain
separate.

Main-tier conversion returns either the model or a private-constructor
`ReportedMainTierError` issued when the producer reports its rejection
diagnostic. Speaker admission retains that evidence through conversion, so the
fragment consumer needs no synthetic "failed to build" fallback. Recovery
diagnostics still precede rejection, and successful models may still carry
diagnostics; the result does not certify validity.

A native main-tier prefix borrows the admitted speaker spelling and retains the
colon's end for content coordinates. The completed tier interns the borrowed
speaker directly. The extraction's parent also supplies Tree-sitter's recovery
summary. A healthy parent skips the direct recovery walk. A damaged parent
reports direct ERROR children in their actual sibling order, including errors
which the visitor already listed as displaced. The owned carrier then lowers
the body and reports displaced children outside the ERROR set.

```mermaid
flowchart TD
    owner[Source-bound main-tier fields] --> prefix[Retain speaker slice and colon end]
    prefix --> status{Tree-sitter marks parent affected}
    status -->|Clear| body[Lower the retained body]
    status -->|Affected| errors[Report direct ERROR nodes in sibling order]
    errors --> body
    body --> displaced[Report remaining displaced children]
    displaced --> outcome[Intern the speaker and assemble the tier or release the refusal]
```

Header, utterance, participant-entry and dependent-tier adapters, including
the header and dependent-tier fragment entry points, use an
owned `WrappedFragment`: its constructor records the actual input boundary as
it assembles the source, and both the model projection and diagnostic sink use
that boundary. Its diagnostic sink removes that prefix from both primary and
secondary spans. Context is projected only when its text exactly matches the
owned synthetic source; an independent context retains its own coordinates
regardless of length. `cargo test -p talkbank-parser --lib api::fragment::tests`
checks long inputs, related labels and independent context text. These adapters
do not use the legacy sink's length heuristic. Header lowering consumes a
`HeaderFragment` that owns the located node together with its wrapped source.
Admission requires the node to account for all caller text: only surrounding
whitespace may lie outside it or extend into the synthetic line terminator.
A start-only check would accept the first of two headers and discard the
second. The public regression covers that refusal boundary, while controls
retain folded header content and caller-supplied LF/CRLF. Raw ordinal lookup
and document-root navigation remain separate traversal improvements.
Header lookup failures carry tree facts in `HeaderNotFound`, rather than
constructing a parse error with invented empty context. The fragment caller
attaches the real input and its full span; public fragment rebasing then adds
the document origin to the location while leaving that context local. The
`context_public_api::unlocated_header_reports_the_callers_source_and_origin`
regression exercises this failure through the public API at origins zero and
200.
Complete documents passed to the utterance adapter are recognized
through generated typed CST traversal and receive no extra document wrapper.
Main-tier recovery collection is a method of the admitted `MainTierFragment`.
The generated `SourceBound::descendants()` iterator owns its private cursor,
starts at the admitted main tier and cannot leave that subtree. Each descendant
retains its canonical source slice, including ERROR/MISSING nodes; a runtime
range refusal remains a diagnostic rather than a skipped node. Bound error
analysis consumes that slice without an independent source argument or another
UTF-8 admission. No caller supplies a separate recovery node, source or offset. Missing and error
nodes remain reported in source order. Diagnostic ranges are clipped to caller
input, excluding an appended newline, and error text uses checked UTF-8 slices.

`cargo test -p talkbank-parser --test integration context_public_api` reproduces
the fragment regression checks: UTF-8 word spans, caller offsets, rejected
fragments, and utterances with or without a trailing newline or document headers.
These guard against prefix subtraction that collapses valid word spans to
zero, subtraction of caller origins from errors, and unremoved synthetic
prefixes on rejected utterances and participant entries.

The E326 boundary test exercises both parsers with LF and CRLF, UTF-8 content,
and offsets zero and 200. Unsupported-line recovery must identify each skipped
line, retain following utterances, and preserve the diagnostic's local source
highlight. The `fragment_range_tests` public-API controls exercise both
backends above 2 GiB, past the former 32-bit coordinate limit, and with
overflowing ranges. Document offsets are `usize`; only the input length is
bounded, by tree-sitter's `MAX_PARSER_INPUT_BYTES`. They also verify that diagnostic context stays snippet-relative.
Synthetic terminators for morphology, phonology and grammatical-relation
fragments are parsed at local origin zero; only the extracted caller result
is moved into document coordinates. Wrapper allocation separately admits its
complete synthetic source size, and trimming a caller newline cannot bypass
admission of the original input range. Spans store
`usize` offsets, so no producer narrows an offset; the admitted parser paths
use no raw origin casts. Wrapper-to-fragment translation belongs to the checked
`FragmentSource` boundary; the obsolete offset-clipping sink is removed.

### Missing encoding declaration

The document grammar admits an absent `@UTF8` anchor as an explicit optional
slot. Lowering consumes that generated slot and retains the present headers
and utterances without inventing an encoding declaration. Shared validation
still rejects the file with E503. The Tree-sitter backend retains the present headers rather than
discarding the document and reporting them as missing. The authored E503 example and its declaration-present
control exercise this recovery; CLAN CHECK reports the corresponding CHECK (69).

The re2c file parser lowers each header line once and carries the resulting
model `Header`, its admitted source slice and its separator together in
`LocatedHeader`. Lowering derives the original full-buffer
source and lexer extent from that owner, without accepting a replacement source,
so shared missing-header diagnostics derive a real EOF from the final header.

The native model adapter consumes that header and each structured dependent
tier with their existing payloads and coordinates. It moves linkers, the
precode and the terminator into the new main tier. No copy separates those
values from the line that admitted them. Both backends emit model lines into
`DocumentLines`, which observes an options header when it is inserted. The
parse funnel applies document omissions and releases a read-only file
carrying the completed interpretation.

```mermaid
flowchart LR
    native["Native AST lines with source evidence"] --> move["Consume headers and structured tiers"]
    move --> lines["DocumentLines binds emitted options to line order"]
    tree["Tree-sitter model line emission"] --> lines
    lines --> finish["Parse funnel applies CA omission normalization and records findings"]
    finish --> file["LenientChatFile with completed omission context"]
```

The cross-backend `missing_encoding_keeps_the_document_and_locates_the_single_refusal`
test checks retained utterances, exact diagnostics, and EOF locations at zero,
nonzero and maximum representable document origins.

Recovery-wrapper suppression requires a private `DocumentRecoveryWrapper`
proof at the document position: every direct child must be a generated document
construct or separately reported recovery. A recognizable header beside malformed
raw tokens, or a stray header beside a complete document, cannot suppress E316.
Admission records the first child whose native recovery summary is set, including
children seen by the terminal-tier recognizer. The wrapper owns that observation,
its source, and a cursor positioned at the child. Reporting starts with the
already classified child and advances through the suffix. A wrapper with no
nested recovery finishes without opening a second cursor over its children.

`DocumentRoot` retains the parse owner and the selected document state. One
source-bound child walk finds a complete document even after a recovery
sibling. If the walk finds no complete document, its first admitted child
supplies the recovery candidate. Lowering uses the already bound parent when
the selected document has siblings. A complete document with no siblings
lowers directly. The diagnostic backstop covers the entire source. This
prevents trailing text after
`@End` from validating clean and avoids missing-header cascades when a leading
error precedes an otherwise complete document. Private fields prevent callers
from combining a document with an unrelated diagnostic scope.

Lowering consumes source-ordered `DocumentPart` values, rather than extracting
document children and discarding outer recovery. ERROR siblings of a concrete
document pass through the same producer-bound diagnostic route as errors inside
it. A duplicate `@End` fixture therefore retains E316 when omission of the final newline
moves recovery outside the document node. Reconstructed ERROR wrappers do not
establish that outer-document boundary: their siblings remain covered by the
whole-input backstop, so a lone End after a malformed Begin is not mislabeled
as a duplicate. The E501 spec supplies both final-newline regression variants.

```mermaid
flowchart TD
    root[Read the source-bound syntax root] --> children[Walk its document candidates once]
    children -->|Complete document is alone| direct[Lower the typed document directly]
    children -->|Complete document has siblings| siblings[Keep the admitted parent for ordered sibling recovery]
    children -->|No complete document| recover[Reuse the first admitted recovery candidate]
    root --> syntax[Keep the full syntax scope for diagnostics]
    syntax --> wrapper{Admit a document recovery wrapper}
    wrapper -->|Scope refused| finding[Report the ERROR in its own right]
    wrapper -->|One structural scope| saved[Retain the first nested recovery and its cursor]
    saved --> report[Report the saved recovery and the suffix in source order]
```

The document walker uses the generated source-associated projections for
encoding, Begin, End, preamble and ordinary lines. Each marker kind fixes
the header it can emit. Each recovery field retains the producing tree and
admits its readable range once. Document-level recovery can attach to an open
utterance. Recovery inside a line reports its own finding through the shared
range reader. Missing anchors continue to reach header validation.

When input ends before `@End`, Tree-sitter can leave the final main tier's
fields as siblings. The terminal recognizer consumes these fields in grammar
order, retaining the precode, content, terminator, postcodes and media bullet
from the original tree. It admits optional linkers and physical spacing in
their own positions. The same decoders and main-tier assembly handle wrapped
and flattened fields. An omitted terminator reaches ordinary validation,
which has the transcript's `@Options` context.

A displaced star at the beginning of the last line (a CHAT line, so with its
continuations) can also identify
an unparseable turn. Once complete terminal shapes have refused that line and
the document has no `@End`, the parser reports one E321 over the line, without
its line ending (`UnreadableLastLine`). A last line that the terminal shapes or
the ordinary line repeat do read, but whose tree holds an ERROR node, is
refused the same way before it is lowered: E321 is one rule over the last
line, shared with re2c, not a consequence of which CST shape recovery chose. Earlier turns remain in the partial model. A complete tier appearing
after a missing line break still reaches the separate E342 admission, even
when the first tier and its neighbor share the last physical line.

```mermaid
flowchart LR
    Slots[Source-bound terminal siblings] --> Shape{Recognize the complete grammar shape}
    Shape -->|Complete| Semantic[Use the shared main-tier decoders and assembly]
    Shape -->|Malformed last line, absent End| Rejected[Report one E321 over the rejected tier]
    Shape -->|Other displaced nodes| Backstop[Report their own recovery findings]
    Semantic --> Model[Retain the partial document]
    Rejected --> Model
    Model --> End[Validate the document trailer independently]
```

Each emitted header also contributes to the document's observed options.
Direct lowering and lowering with a header-selected tier plan carry that
observation with their completed lines. The finished document consumes it
to apply CA parenthetical omission normalization when the option calls for
it. Streaming and source-retaining file APIs share this transition.

```mermaid
flowchart TD
    document["Source-associated document fields"] --> marker["Generated encoding, Begin or End slot"]
    document --> item["Generated preamble or line slot"]
    marker -->|Present| header["Emit the header fixed by the marker kind"]
    item -->|Present header| header
    header --> options["Observe document options while emitting headers"]
    options --> complete["Finish the lines with their observed omission policy"]
    marker -->|Error| range["Admit the recovery field's source range"]
    marker -->|Absent| validate["Leave the anchor absent for validation"]
    item -->|Error| range
    range -->|Unreadable| fault["Report the producer failure"]
    range -->|Readable| scope{"Recovery position"}
    scope -->|Document| attach["Apply allowed document recovery and report findings"]
    scope -->|Inside a line| own["Report the local finding"]
```

Its input is the root of a produced tree: a `ParsedSource`, created by
`TreeSitterParser::parse_source`, or an editor revision's owning document.
Either owner retains the exact input supplied to tree-sitter and has no
independent tree/string constructor, and whole-file lowering reads both
through one private trait, so there is one lowering path. Document lowering
consumes the classification and derives source and capacity from it; there
is no separate source parameter and no bare tree to extract.

Recovery text uses the generated `SourceSlice` boundary. A slice is made
only by descending from a produced tree's root, so it carries the admitted
grammar and its checked text; no constructor binds a raw node to a text. Required-slot `Absent` remains a legitimate
reconstruction result for incomplete ERROR nodes; lack of a corpus witness
does not make it impossible. Standalone word and main-tier admission retain
checked source slices as well, with word selection driven by the generated
source-file union. Wrapped headers follow `WrappedFragment -> ParsedFragment ->
HeaderFragment -> Synthetic<Header>`: the middle phase parses the wrapper's own
source, header admission binds the selected node through that owner before
checking complete input coverage (whole line, or label supplied by the
wrapper), and lowering yields a value the wrapper must rebase. A wrapped
header has no whole-tree backstop, so when lowering keeps it as
`Header::Unknown` because its body is unparsable, the fragment reports the
header's own recovery nodes (E316) itself; the diagnostic does not depend on
whether the header arrived as a fragment or inside a document. Deeper token
APIs still retain independent source parameters and remain migration work.

The transitional raw-node text helper returns `ParseOutcome<&str>`, rejecting
out-of-bounds or non-boundary ranges without manufacturing empty text. Its
consumers only construct successful model values after a successful read.
This is a checked range boundary, not a substitute for source ownership.
Source-bound readers instead retain the parse owner and admit child fields
through it. In either route, unreadable source is an internal failure, not
malformed lexical content attributed to the author. Empty-feature and
missing-marker recovery remain separate structural diagnostics.
Other-speaker event lowering uses generated required slots; the generator,
not a parallel list of child positions and kind strings, owns its CST shape.

Header fragments and full documents share the exhaustive pre-`@Begin` header
decoder. Its generated choice includes `@PID`, `@Window`, `@Color words`, and
`@Font`; routing only `@PID` through that decoder would let the other
three fall through to successful `Unknown` values. Finite reference-corpus
tests compare header, main-tier and utterance fragment models with full-file
parsing, carrying the file's CA semantic context explicitly.
The shared decoder consumes a source-bound choice. Document lowering
projects it from the associated repeat; fragment lowering classifies its
already-bound source slice. Header spans derive from that same choice, not a
separate caller argument. PID lowering projects its generated free-text field
and admits its range before reading the value. A failed binding propagates as
an internal failure, distinct from a MISSING PID value (recovery) and from a
PID header with nothing after its colon (empty content, E553). Window, font and
color-word decoding use the same generated source-associated leaf admission:
their shared reader takes no independent source string and cannot turn a
binding failure into a malformed-header fallback. Required-presence admission
excludes Error/Absent at the admitted pre-begin envelope positions; lexical
Missing and empty-value policies remain.
The `@Languages` decoder likewise retains source ownership through the contents
and repeated list fields. Present language codes become model values only after
source-bound leaf admission; missing codes and malformed separators retain
their existing recovery diagnostics. A producer fault is an internal failure,
not an empty language code or a successful partial validation.
The `@ID` language field has its own typed component list: compact and spaced
commas are supported without relaxing the whitespace rule for `@Languages`.
Its decoder uses the same language-code admission for strict code leaves and
preserves opaque nonempty components for model validation. Empty components
retain their existing omission policy; no comma-splitting text parser mirrors
the grammar. An omitted entire field builds an empty model list (E510), while
recovery and source-binding failures cannot become successful omissions.
Every colon-bearing header the model carries, except `@Languages`,
`@Participants` and `@ID`, uses an optional grammar payload, so a header with
nothing after its separator parses without recovery. (`@Thumbnail` keeps a
required payload: it has no supported model, and any `@Thumbnail` line is
refused as unsupported, E525.) Each parser maps its node or token to the
model's header kind and nothing else; the kind owns the label, the empty form
and the constructor (`TextKind::header`, `QualifiedKind::header`,
`GemKind::labelled`, `PlainKind::empty`), so a parser cannot pair one header's
empty form with another header's builder. In tree-sitter one reader,
`read_body`, owns the optional payload for every header family and
distinguishes omission, a recovered slot and a source-read failure; in re2c
the line parser lowers the line once, classifying the exact source slice the
content tokens cover (the lexer tiles the source, so the slice needs no
allocation). Omission, or a payload that is only blanks, is the one
empty-content state: `HeaderContent::classify` makes the decision for both
parsers and is the only source of `HeaderText`, the nonblank proof every
payload is built from. Validation always refuses empty content (E553). Empty
content is what follows a written separator, and the state carries that
evidence (`WrittenSeparator`, minted from the separator's own text): when the
tab is a recovery placeholder (`@Date:` with no tab, reported as E303), the
header is retained as unknown instead. A blank body made only of recovery
placeholders is recovery too, never empty content. Before any slot is read,
`HeaderSite::complete_body` makes the single decision whether the body is all
that was written: an ERROR anywhere in the header (where the payload or a gem
separator belongs, in or beside a body read only in part, between a
participant and the colon, or after a gem's bare marker) is unparsable text.
The whole-tree backstop reports it (E316), and the header is kept as
`Header::Unknown` with its line as written, without the line terminator, and
the shared `MALFORMED_HEADER_CONTENT` reason (validation then reports E525).
Content is lowered only from a `CompleteBody`, which nothing else can build,
so no header family can build a header from the part of a body before an
ERROR; and because the header is judged before its slot, an ERROR wins over a
MISSING body, as in re2c. re2c reaches the same `Header::Unknown` by refusing
any content token its lexer marked malformed, blank or not, before a body
reader runs. The decision is drawn as a flowchart in
[the data model chapter](chat-model/chat-model.md#empty-header-content).
The three declaration headers keep required payloads and their own
declaration-admission recovery. Strict date/time tokens
win equal-length ties; a longer malformed value stays whole for validation.
Participant-header contents are required by the admitted ordinary envelope;
their source read remains fallible. A read failure propagates internally and
rejects header construction, without adding an empty-participants diagnostic.
The source-associated content reader for simple headers and participant metadata
carries distinct structural-recovery and producer-failure variants.
Only structural recovery can construct an `Unknown` header; a source-binding
failure is reported once at dispatch and rejects construction. Media-body
range admission propagates the producer failure before its infallible text reads,
instead of returning an unreadable body as a successful unknown header.
Nested slots retain the recovery states allowed by their individual proofs;
ordinary required-envelope admission is not a blanket recovery-free guarantee.
Participant entries own their `WriteChat` implementation, which the enclosing
header writer also uses. Reference-corpus entries exercise the standalone
participant fragment API through this canonical wire boundary, without a
second formatting implementation or fabricated participant models.
Error-spec documents also supply retained main-tier, header and dependent-tier
source spans to the standalone fragment APIs. Recovery tests compare local
and rebased admission, models and diagnostics, requiring evidence for rejection
and caller-owned UTF-8 ranges for diagnostic spans and labels, while leaving
diagnostic context relative to the original snippet. Full-document spec tests
independently enforce the authored diagnostic claims.
Main-tier inputs are also exercised after removing their terminal newline,
so the coordinate contract covers the adapter's synthetic newline boundary.
The legacy utterance adapter's full-document input mode is checked over the
same spec corpus, with and without terminal newlines, including documents
that cannot supply an admissible utterance. These are coordinate and recovery
contracts, not new claims about which whole-file validation rules should fire.

A grammar supertype is one generated enum of its concrete subtypes,
classified with `typed`, by kind number. The same enum holds bare kind
wrappers or source-bound ones. Content recovery uses
this classifier; it maintains no parallel list of alternatives.
Present content items retain their typed wrapper through dispatch, eliminating
the raw-node conversion and impossible second kind refusal.

Syntax completeness does not establish semantic validity; shared validation
still owns required headers and other CHAT rules. The LSP owns source-bound
analysis snapshots rather than a second parser-level cache-admission API.

At EOF, the generated unexpected fields already belong to the producing tree.
Lowering reads a stranded `MainTierNode` directly from its associated field.
For a flattened terminal sequence, `FlattenedMainTier` admits the ranges of
six grammar children and retains the speaker slice, contents, terminator and
locations needed to construct the model. The backstop uses the same sequence
classifier when deciding whether an ERROR accounts for the document. Its raw
nodes provide structural evidence for that decision. Only the source-admitted
fields can construct a tier.

Each source-admitted EOF form feeds the ordinary utterance builder directly.
Its local sink records
recovery damage while forwarding each diagnostic. Main-tier recovery taints
the main domain, while a damaged dependent tier can taint only its own
alignment domain. Warning severity leaves the observed tier health clean.
The E502 and E342 examples exercise the terminal paths with and without a
final newline. The E502 coordinate contract also exercises the maximum
representable source origin.

```mermaid
flowchart TD
    fields["Generated source-associated unexpected fields"] --> shape{"Terminal shape"}
    shape -->|Wrapped| wrapped["Read typed main-tier field"]
    shape -->|Flattened| flat["Read six grammar fields and retain admitted slices"]
    shape -->|Other| displaced["Surface displaced CST node"]
    wrapped -->|Readable| builder["Ordinary utterance builder"]
    flat -->|Readable| builder
    wrapped -->|Unreadable| failure["Report producer fault"]
    flat -->|Unreadable| failure
    builder --> observe["Forward diagnostics and record severity"]
    observe --> outcome["Utterance with completed parse health"]
```

### Document-level dependent tier recovery

Tree-sitter can keep a concrete dependent tier inside an utterance and place
the next malformed tier in a document-level ERROR. The line sink records the
end of the native utterance and its output line position. Both the direct
route and the route that waits for headers use that record. A route can
remove a concrete `%wor` without moving the native endpoint used to attach
the malformed `%mor` that follows it.

A recognized recovery tier can contribute an entry only by consuming the
adjacency check. A header closes the preceding utterance to attachment, and
a gap in the source refuses the attachment. Either case still lets recovery
mark the last utterance's dependent alignment as tainted. Its recorded line
position supplies the destination directly. The selected route returns one
utterance at that position and retains any deferred tiers bound to it.

```mermaid
flowchart TD
    native["Native utterance extent and output line position"] --> tail["Open recovery tail"]
    header["Later header"] --> closed["Closed tail with the same line position"]
    tier["One source-admitted morphology or GRA recovery tier"] --> check{"Starts at the open source end?"}
    tail --> check
    closed --> check
    check -->|Yes| attach["Retain tier and advance the endpoint"]
    check -->|No| taint["Taint the last utterance's dependent alignment"]
    attach --> taint
```

### AST Structure

The resulting `ChatFile` AST has a recursive content structure:

```mermaid
flowchart TD
    cf["ChatFile"]
    hdr["Headers<br/>@Languages, @Participants,<br/>@ID, @Options"]
    utts["Utterances[]"]
    mt["MainTier<br/>speaker + content"]
    dt["DependentTiers[]<br/>%mor, %gra, %pho, %sin, %wor"]
    uc["UtteranceContent"]
    bi["BracketedItem"]
    leaf["Leaves<br/>Word | ReplacedWord | Separator"]
    group["Groups<br/>Group | AnnotatedGroup |<br/>Retrace | PhoGroup | SinGroup | Quotation"]

    cf --> hdr & utts
    utts --> mt & dt
    mt --> uc
    uc --> leaf & group
    group -->|nested content| bi
    bi --> leaf & group
```

## Parser String Handling

The tree-sitter parser constructs owned model types (e.g., `MorWord`, `GrammaticalRelation`) directly from CST text. String-heavy types like `PosCategory` and `MorStem` are admitted by fallible constructors and use `Arc<str>` interning to avoid redundant allocations for repeated values. Short strings in model newtypes use `SmolStr` for inline storage; its capacity is an implementation detail, not a parser contract.


### Editor source revisions

The LSP stores one `DocumentAnalysis` per analysed revision, owning the
lowered model, diagnostics and the revision's text-and-tree owner. The next
revision's parse takes that owner from the superseded analysis and consumes
it, so the edit is derived from the exact prior text and debounced
intermediate edits cannot substitute the wrong baseline. The edit and its
row-and-column points are computed by the generated runtime's verified
kernel, in UTF-8 bytes; LSP wire positions remain UTF-16.

An analysis is shared and immutable, so its revision sits in a slot with
three states. Readers take a shared hold; the parse of the current revision
takes the owner out of an earlier analysis only when no reader holds it, and
otherwise parses afresh. An analysis whose owner was taken is not adopted
again for a later revision with the same text.

```mermaid
flowchart TD
    held["Held: text and tree, shared with readers"] -->|"current revision parses, no reader holds it"| taken["Taken: the next parse consumed it"]
    held -->|"a reader still holds it"| cold["Next revision parses afresh"]
    taken -->|"the parser refused the new text"| held
    unproduced["Unproduced: the parser returned no tree"] --> cold
```

Each changed analysis lowers the model, admits it, aligns it and validates it
in full. Native parse admission consumes the captured findings and carries
the exact source boundary through alignment. Missing headers can point to the
current revision's EOF. The new revision computes its own spans and findings. This removes the independent cache maps and custom validation sequence
that missed deleted headers and file-level checks. Tree-sitter incrementality
and whole-analysis reuse for identical source remain. More selective semantic
reuse needs an explicit dependency and span-identity design plus measurements.

Feature requests during debounce admit cached models/trees only for identical
source, otherwise parsing the requested text transiently. Pull diagnostics use
the same analysis constructor as pushed diagnostics. A replaced or closed
revision cannot commit its analysis, and push results carry the editor version.
No cache guard crosses asynchronous publication.

The existing stdio integration binary checks fresh-open/edit parity, skipped
revisions and requests during debounce. Its process owner handles shutdown and
cleanup; the message inbox preserves interleaved notifications while awaiting
responses. This catches production orchestration errors that isolated tree
splicing helpers could not.

For a local computation measurement, run the ignored `measure_analysis_latency`
library test with `--ignored --nocapture`. Optionally set
`TALKBANK_LSP_BENCH_SOURCE` to an existing transcript; it is read without changes.
Record build profile and distinguish computation from the 250 ms debounce.
The benchmark is intentionally excluded from CI and sets no timing threshold.
