# Alignment

**Status:** Current
**Last modified:** {{git-dates:page}}

Alignment in the toolchain includes structural tier relationships, timing
binding and a separate overlap-marker pass. Tier alignment is structural (counting and
pairing AST nodes); word extraction is positional (domain-ordered token
indices).

| Layer | Where | Purpose |
|---|---|---|
| **Tier alignment** | `talkbank-model::alignment` | Main-to-dependent and dependent-to-dependent structural mappings; `%gra` uses `%mor` chunks |
| **Word timing binding** | `talkbank-model::alignment` | Count matching, lexical corroboration and sequence assessment for `%wor` observations |
| **Word extraction** | `talkbank-transform::extract` | Pull NLP-ready words from the AST in domain order |

## Tier Alignment

Computes structural correspondence and reports mismatches between the
relevant tier domains. Most pairs relate a dependent tier to the main tier;
GRA instead relates to MOR chunks, and Phon includes tier-to-tier checks.
Lives in
`crates/talkbank-model/src/alignment/`.

### Borrowed morphology rows for token adapters

`Utterance::mor_pairing()` borrows the main tier, parsed MOR tier and
computed native correspondence from one immutable utterance. Its visitor
walks the canonical main positions and ordered MOR items together. A
borrowed row is matched, main-only or MOR-only. Every morphology payload
keeps its item index. The visitor carries the actual borrowed payloads
through a single walk and propagates a consumer's stop request.

The chunk-level GRA table streams the actual chunks and relations according
to the attached native rows. A chunk keeps its index and optional item host.
Token adapters use the MOR item index to join the two views. This preserves
clitic and terminator roles and exposes the original relation index for
each populated GRA side.

```mermaid
flowchart TD
    turn[One immutable utterance with computed alignment] --> mor[Native main-to-MOR pairing]
    turn --> gra[Native MOR-to-GRA pairing]
    mor --> visit[Walk ordered tokens and MOR items once]
    visit --> mainRows[Matched or one-sided item rows]
    gra --> stream[Stream chunks and GRA relations]
    stream --> chunkRows[Chunk position with optional MOR item host]
    mainRows --> host[Join by typed MOR item index]
    chunkRows --> host
```

### GRA structural evidence

The GRA model admits at least one relation at every entry point, including
raw JSON and coordinated edits. A rooted replacement block carries its
nonempty relations through renumbering and into the completed splice.
The splice writes the resulting nonempty relation sequence only after
both tier updates are prepared.

GRA validation analyzes authored dependency edges separately from MOR alignment.
A graph builder interns positive word indices into private node identities and
retains every parent edge, including competing edges for repeated indices.
Selecting the first relation would hide cycles according to source order and
break the monotone property used by recovery validation: deleting an edge cannot
create a cycle. The same traversal records the root population and the first
nonsequential authored index for E721.

The finished graph has resolved endpoints. Iterative DFS consumes it into cycle
evidence without recursive calls or repeated relation-list searches. A borrowed
`GraStructure` retains the resulting facts for one unchanged tier. Reporting
E723/E724 consumes it and produces a `WholeGraCandidate`. Alignment evidence
admits the candidate to `WholeGra`, which consumes the retained facts when it
reports E721/E722. A detected cycle suppresses the consequent missing-root
finding. Raw model mutation requires fresh analysis and tree validation.

```mermaid
flowchart TD
    tier[Authored relations] --> observe[One pass collects edges, root population and first index break]
    observe --> inspect[Classify dependency cycles]
    inspect --> report[Consume observations and report E723 and E724]
    report --> admit{Alignment permits whole-tier findings?}
    admit -->|yes| whole[Consume retained facts and report E721 and E722]
    admit -->|no| stop[Keep the findings already reported]
```

Coordinated replacement blocks have a stricter boundary: `BoundedBlockGraph`
checks dense ordering and in-range heads, then is consumed into
`RootedBlockGraph` only when every chain reaches its unique root. The immutable
result belongs to `SplicedBlock`. Iterative reachability caches completed paths,
so each head is traversed once even for long chains. This complete-tree admission
is distinct from the observed-edge evidence used for ordinary GRA diagnostics.

### Model-owned dependency projections

`Utterance::gra_pairing()` borrows the actual MOR tier, GRA tier and attached
GRA result from one immutable utterance. Its private constructor prevents
cross-utterance assembly. The editor's GRA selection and MOR hover use this
same `GraPairing` to select a chunk together with its canonical MOR host.
`MorTier::chunk_positions()` produces that index, host and borrowed payload in
one traversal. In the other direction, `relation_for_host` takes a MOR item
position and selects the relation for its first chunk. For `she'll sing`,
the post-clitic `will` occupies dependency position 2 and `sing` starts at
position 3. The reference journey checks the borrowed host rows and the complete
dependency graph on each parser's validated model and after JSON import.

Consuming `GraPairing::into_dependencies` resolves relation rows and endpoint
membership into `GraDependencies`. That owner retains the actual chunk inventory
and complete edges. Private `GraNodeId` values identify its nodes. ROOT is a
separate `GraDependencyTarget` variant. The DOT adapter borrows those nodes for
labels and consumes the completed owner through rendering.

```mermaid
flowchart TD
    utterance[One immutable utterance] --> pairing[GraPairing borrows actual MOR, GRA and result]
    pairing --> selection[Canonical chunk position carries its MOR host]
    pairing --> host[Select the relation for a MOR item's first chunk]
    pairing --> rows{Dependency row evidence}
    rows -->|Computed prefix| ready[GraDependencies owns chunks and resolved edges]
    rows -->|Refused head or blocked relation| refused[Unavailable graph retains its reason]
    ready --> dot[Consume into complete DOT output]
```

### Retained GRA populations and count phases

`GraInputs` observes actual MOR chunks and GRA relations together, then count
admission consumes it into `EqualGra` or `UnequalGra`. Only the equal phase
checks authored word/head indices for E712/E713. The unequal phase completes
E720 with its source-bound count finding. Both phases retain the first outside
head in their matched prefix for later dependency projection. The unequal phase
stops checking heads at that first refusal. The equal phase continues so it can
report every authored index finding. Heads address the full MOR chunk inventory,
including clitics and the terminator. A short tier can point outside its matched
prefix to a real chunk and still produce a partial dependency graph. A relation
beyond the matched prefix on a long tier contributes no edge. Either count
mismatch still prevents validation.

`GraCardinality` uses distinct source/target count roles branded with the GRA
index domain. Native correspondence carries those populations with its completed
head observation. `GraPrefix` retains that same cardinality through projection.
Imported rows are decoded into an immutable boxed slice and their populated sides
are observed once. Duplicate identities count as supplied populated rows.
A boxed observation retains the rows and counts together. Blocked computation
has its own closed state.

```mermaid
flowchart TD
    tiers[Actual MOR and GRA tiers] --> input[GraInputs retains both populations]
    input --> admission[Consume count admission]
    admission --> equal[EqualGra owns count equality]
    admission --> unequal[UnequalGra owns mismatch direction]
    equal --> checked[One matched-prefix walk observes heads and emits index findings]
    unequal --> count[E720 retains actual source context]
    count --> headWalk[Search matched prefix for its first outside head]
    checked --> native[Computed rows retain counts and head evidence]
    headWalk --> native
    native --> prefix[GraPrefix carries projection admission]
    wire[Supplied JSON rows] --> wireObserved[Boxed rows retain once-observed populations]
    wireObserved --> cardinality[Read populated sides in constant time]
    native --> cardinality
```

Imported populated-side counts establish row observations. Native source
inventory and head membership come from their actual producer. Table capacity
uses that retained population. A `GraPairing` carries native rows, while JSON
import discards saved utterance alignments and recomputes from the tier content.
Reordered, repeated and absent wire sides keep
those distinctions observable.

### Shared positional admission

MOR, PHO, MOD and SIN retain one domain-indexed `Correspondence<I>` representation.
Its closed states carry computed or imported positional shape, explicit wire rows
with observed counts, or blocked computation. `SourceCount<I>` and `TargetCount<I>` distinguish the two
roles and brand them with the dependent tier's index space. Native rows stream
from the completed populations. Imported arrays retain order, duplicate indices
and absent sides, observing their populated-side counts once.

`MainTierAlignment` exposes `source_for_target()` and `target_for_source()`.
Positional lookup uses the admitted common prefix in constant time. Explicit lookup
selects the first supplied matching row, including an unmatched endpoint. The
editor consumes these model-owned queries through its closed `TierDomain` types.
Canonical main-position selection still visits source content where required.

`PhonologyAlignment::target_of()` retains its ordinal-row contract. A reordered
wire array can therefore have an identity link while its ordinal query refuses
that position. The pure wire contract exercises this distinction across all four
domains. Structural index domains are explicit in `AlignmentPair<S, T>`.

```mermaid
flowchart TD
    source[Actual main source and target tier] --> shape[Observe role-specific populations]
    shape --> computed[Computed correspondence retains shape]
    shape --> units[Unit inventory reads the same observations]
    wire[Supplied JSON rows] --> observe[Observe populated sides once]
    observe --> imported[Canonical import retains positional shape]
    observe --> explicit[Irregular import retains identity and order]
    health[Blocked parse health] --> blocked[Blocked correspondence and finding]
    computed --> result[Immutable domain-indexed alignment]
    imported --> result
    explicit --> result
    blocked --> result
    result --> nativeLookup[Positional lookup uses common prefix]
    result --> wireLookup[Explicit lookup selects first supplied row]
    result --> stream[Stream rows to sidecars and display]
```

The utterance's alignment sources bind each observed population to its producing
tier. Main MOR and SIN counts and the MOR chunk count feed both the relationship
and the unit inventory. Once the PHO and MOD relationships have run, the inventory
consumes their shared main phonology observation. With neither side computed,
that inventory counts positions without collecting pauses. A blocked relationship
still carries its warning while the inventory describes the parsed tier content.

Phonology admission retains the actual main tier with its once-observed positions
and pauses. Count equality constructs `CountMatchedPhonology`, carrying that
source, the actual target and completed rows into consuming pause admission.
A count mismatch completes with its finding. Misplaced pauses retain their
producing source, target, rows and observed ordinals through final diagnostic
construction. Consumers supply a single owner at that transition.

```mermaid
flowchart TD
    main[MainSlots retains actual main source and observations] --> count[Admit target count]
    count --> unequal[Unequal counts complete with finding]
    count --> equal[CountMatchedPhonology carries source target and rows]
    equal --> pauses[Consume pause-position admission]
    pauses --> matched[Complete immutable alignment]
    pauses --> displaced[MisplacedPauses retains producing context]
    displaced --> finding[Consume into alignment and actual finding]
```

SIN shares the immutable producer/wire boundary. Its empty builder, mutable
fields and accumulator implementation are retired, along with the now-unused
`TierAlignmentAccumulator`, `PositionalAlignment` and `positional_align` APIs.
`AlignableTier` names its target domain, with main-tier source fixed by this
algorithm. The native SIN contract consumes its fixture's completed `ModelReview`
and borrows the actual retained alignment, preserving all five source cases.

### Importing positional alignment rows

The JSON reader recognizes consecutive ordinals on each side of a positional
alignment. As long as each side is a populated prefix and every row contributes
a position, its two counts reproduce the complete sequence. A canonical
import retains those counts and carries its wire provenance. The first
irregular row changes the state to explicit evidence. It materializes the
admitted prefix in order, keeps the irregular row, and counts later rows as
they arrive. Explicit identity queries still select the first matching row.

```mermaid
flowchart TD
    wire[Read the next wire row] --> prefix{Extends the positional prefix?}
    prefix -->|Yes| counts[Update the two counts]
    counts --> wire
    prefix -->|No| explicit[Materialize the prefix and retain the irregular row]
    explicit --> remaining[Record remaining rows and counts]
    wire -->|End of sequence| compact[Retain canonical imported counts]
    remaining --> retained[Retain explicit rows]
```

### Shared morphology and sign walk

One walk observes morphology and sign positions from the same immutable
main tier. A projected member uses each domain's existing admission.
Container decisions retain the domain-specific descent. If both domains
enter, the walker visits the children once. For a branch entered by one
domain, the single-domain walker completes it. An atomic sign group counts
as one sign while morphology visits its words.

```mermaid
flowchart TD
    main["Borrow the main tier"] --> shape["Project each source item"]
    shape --> member["Ask each domain to admit the member"]
    shape --> container{"Which domains enter this container?"}
    container -->|Both| nested["Visit children once for both domains"]
    container -->|One| single["Visit children for the entering domain"]
    container -->|None| settle["Keep any atomic sign already observed"]
    nested --> shape
    member --> counted["Source-bound morphology and sign populations"]
    single --> counted
    settle --> counted
    counted --> rows["Align retained tiers and stream unit inventories"]
```

### Dependent tier inputs

One scan of the utterance supplies the parsed morphology, grammar, word
timing and sign tiers, selecting the first parsed occurrence of each.
Phon selects the first written source tier and retains whether it parsed.
Every companion occurrence remains in source order for validation.
The first of each companion kind supplies the unit count, including zero
parsed units when the first tier was refused.

The inventory carries these observations to unit counting and Phon
admission. Compact unit readers can use the counts directly. Alignment
consumes the Phon inputs into D8 judgment, and the source and companion
bindings share that utterance's observed parse health.

```mermaid
flowchart TD
    utterance[Utterance with dependent tiers] --> scan[Scan written tiers once]
    scan --> first[First parsed MOR, GRA, WOR and SIN]
    scan --> phon[First Phon sources and ordered companions]
    first --> units[Alignment unit counts]
    phon --> units
    phon --> judge[Admit each Phon source and companion]
    judge --> binding[Compute Phon bindings]
```

The alignment result carries the observed parse health to the file
admission pass. File admission folds those values into its own coverage
verdict as it consumes each completed utterance. Main-tier and
dependent-tier validation also share their local read of parse health.

### Compact unit inventories

Each native domain keeps a count. Its ordinal units are streamed to JSON
or to an iterator as needed. JSON reading validates each row but keeps
only a count while the indices remain ordinal. The first different index
materializes the retained prefix and preserves the original row order,
including repeats. Units carry membership positions, while the producing
tier owns source locations.

```mermaid
flowchart LR
    observed["Count measured on the producing tier"] --> native["Retained ordinal range"]
    input["JSON array"] --> ordinal{"All indices are ordinal?"}
    ordinal -->|Yes| native
    ordinal -->|No| wire["Keep prefix and explicit rows"]
    native --> read["Common immutable sequence reader"]
    wire --> read
    read --> json["Same ordered JSON array"]
```

### Source-bound row cursors

All five positional families stream through one private `RowCursor<S>`. Its
constructor borrows the actual `RowSource` and derives its ordinal range from
that owner's row population. Imported row population includes supplied rows
whose endpoints are both absent. Populated-side cardinality has its own meaning.
Consumers supply the source owner through the constructor.

Standard `Range` transitions retain bounded skipping and exhaustion. Direct
`count()` consumes the remaining length, while `nth()` and `last()` read their
selected row. This replaces two custom cursor implementations whose default
iterator combinators walked and reconstructed discarded rows.

```mermaid
flowchart TD
    source[Immutable retained row owner] --> population[Observe actual row population]
    population --> cursor[RowCursor binds owner and remaining Range]
    cursor --> next[Next reads one admitted ordinal]
    cursor --> skip[nth or last selects its bounded ordinal]
    cursor --> count[count consumes retained remaining length]
```

### Source-owned CLI display

`UtteranceDisplay::admit()` retains one `AlignmentInput`, binding the actual
utterance and attached metadata. A requested domain becomes a closed selected
payload, and complete output selects each actual domain through the same edge.
MOR, GRA, PHO and SIN stream borrowed rows from their model-owned pairings.
The PHO and SIN pairings select the actual dependent tier once. Their canonical
source walk and dependent-tier iterator advance together, carrying groups,
pauses, actions and one-sided rows in order. MOR uses the same positional row
producer. Blocked main-tier computations supply findings without starting a
row walk. Compact output skips the utterance heading. The full and compact CLI
journeys exercise authored paired and one-sided rows and a blocked finding.

```mermaid
flowchart TD
    utterance[Actual utterance and attached metadata] --> input[AlignmentInput retains both]
    input --> request[Admit requested domain]
    request --> one[SelectedTier carries domain payload]
    input --> all[Complete display selects actual domains]
    one --> output[Consume UtteranceDisplay]
    all --> output
    output --> rows[Native borrowed pairing]
    output --> blocked[Blocked main-tier findings]
    rows --> visit[Walk source positions and dependent items in order]
    visit --> stdout[Full or compact output]
    blocked --> stdout
```

### Retained main-to-MOR cardinality

`MorAlignment` retains the shared closed correspondence state. Native computation retains
`MorCardinality`, with distinct `main_words()` and `mor_items()` populations.
Its iterator streams positional rows, including the unmatched tail. The result
owns its findings and exposes read-only access. The producer lives in
`alignment/mor/compute.rs`, separate from immutable row storage and wire admission.

Decoding a JSON pair array observes populated sides once and retains those counts
beside the exact explicit rows. Reordering, gaps and duplicate indices retain
their supplied meaning. A count measures populated sides, so a high index cannot
inflate it into an invented inventory. Parse-blocked computation has its own
variant, owns its warning and exposes zero rows. Only native computation issues
the compact computed state. Imported data has its own admission boundary.

```mermaid
flowchart TD
    native[Actual main and MOR tiers] --> compute[Compute typed cardinality and findings]
    compute --> compact[Computed counts stream positional rows]
    input[JSON pair array] --> observe[Observe populated sides once]
    observe --> explicit[Explicit rows and retained observed counts]
    health[Refused parse health] --> blocked[Blocked relationship and warning]
    compact --> read[Read-only MOR alignment]
    explicit --> read
    blocked --> read
    read --> hints[Inlay labels read constant-time cardinality]
    read --> rows[CLI and sidecar stream rows]
    read --> ordinal[Transform reads one ordinal row]
```

Computed correspondence needs constant row storage and no pair-vector allocation.
Explicit rows retain their vector and an additional boxed observation payload,
keeping the native representation bounded. `pair_at()` provides constant-time
ordinal access to either representation. A source-index equality check still
admits the transform's requested ordinal against an imported row's actual source.
Editor relationships hold their domain's actual alignment owner and stream its
rows without materializing a temporary slice. Their source/target searches
remain linear in the supplied relationship rows.

A native Rust 1.100.0 `aarch64-apple-darwin` comparison against the parent model
and parser preserves full model JSON, MOR rows, findings and populated-side
counts over 2, 32 and 256 utterances plus E705/E706 specimens. `MorAlignment`
and its optional form remain 48 bytes, and `AlignmentSet` remains 696 bytes.
At 256 relationships, computation removes 256 Rust allocation events and 32,768
requested bytes. One hundred cardinality reads per relationship reduce observed
pair visits from 102,400 to zero. Explicit JSON decoding adds one allocation and
40 requested bytes per relationship for the boxed observed rows and counts.
A separate sparse input retains duplicate indices, a high target index and an
empty row, with populated-side counts of two and three.

CLI display admission obtains metadata from its actual utterance. Its consuming
renderer retains source/result association through full or compact output.

Computed GRA correspondence is a compact `ComputedGraRows` payload. It retains
the MOR chunk count, GRA relation count and completed head-membership outcome.
The aligner checks each head in the matched prefix while establishing its
range findings. On a count mismatch, E720 retains its diagnostic precedence and
the independent projection search stops at the first refused head. The alignment
result carries this refusal alongside its row cardinalities.

`GraAlignment::pairs()` and the shared `TierAlignmentResult` interface stream
owned index pairs. Computed correspondence uses constant storage. Explicit
wire rows retain their original array, order and optional sides. Serde writes
both representations through the same row iterator, and decoding always creates
explicit rows. Runtime head evidence has no wire representation.

```mermaid
flowchart TD
    tiers[Actual MOR and GRA tiers] --> compute[Compute counts and matched head membership]
    compute --> compact[ComputedGraRows carries counts and head outcome]
    wire[JSON pair array] --> explicit[Explicit rows retain order and values]
    compact --> prefix[Consume admitted computed prefix]
    compact --> refused[Report the first outside head]
    prefix --> dependencies[GraDependencies owns nodes and complete edges]
    compact --> stream[Stream positional pairs]
    explicit --> stream
    stream --> output[Wire and presentation output]
```

Computed dependency projection takes O(C + R) work and O(C + R) output storage.
It consumes the carried prefix and directly produces complete endpoints. Its
chunk inventory reserves directly from the carried MOR count. It builds no
relation lookup table and repeats no endpoint range checks. Standalone alignment
JSON still preserves explicit rows for wire consumers. The graph joins tiers
only to their own native computation.

`GraAlignment::cardinality()` returns retained computed populations in constant
time. For explicit rows it counts actual populated sides in one pass. Inlay
hints consume those populations. MOR hints use their retained cardinality for
both native and imported rows.

GRA result rows and findings are read-only outside their admission module.
`GraPrefix` fields and the compact representation are private there. Ordinary
consumer fixtures cannot reconstruct a proof by updating its fields. JSON deserialization preserves
untrusted presentation data when reading the alignment result on its own.
`GraPairing` borrows the current model owner's native computation. Dependency
admission checks its endpoint membership, and dependency-tree validation
remains with `GraStructure`.

`GraPairing::into_table()` retains the producing pairing for CLI alignment
display. Each row advances the populated sides of the native correspondence
and lends the actual chunk and relation. Full and compact output render
those values directly, with one chunk traversal and no chunk buffer.
Dependency graph projection retains its own inventory for endpoint lookup.

GRA hover selects a native row by cursor position and asks
`GraPairing::neighborhood()` for its paired chunk, authored head and direct
dependents. One ordered walk supplies the source word, host and dependent
labels. An out-of-order authored dependent number still appears in the
relation text. The paired row supplies the displayed word. An unresolved head
keeps its numeric reference, and a row without a native source supplies local
relation text. Definition and highlight requests take the narrower transition
directly to a linked host and source span.

```mermaid
flowchart TD
    cursor[Native cursor] --> row[Select GRA row position]
    row --> navigation[Locate paired host and span]
    row --> hover[Resolve hover neighborhood]
    hover --> native[One native row walk]
    hover --> local[Local relation if no paired source]
    native --> detail[Paired chunk, authored head and paired dependents]
```

The immutable LSP analysis retains a complete DOT or unavailable response for
each requested utterance. Its [revision-bound projection](../contributing/lsp-testing.md#retained-dependency-graph-projections)
reuses that result while current-session admission observes editor replacement.

#### Allocation observations

A Rust 1.100.0 `aarch64-apple-darwin` comparison compiled the parent model at
`98731e98a8ee3800cb9e4eacee2736c7658db142` and the current model with the
same dependencies. Native analysis prepared immutable valid inputs before
thread-local tracking. The parent decoded the same serialized authored tiers
and rows. Both aligners produced identical JSON. These observations count Rust
allocation and reallocation requests during each isolated phase.

| Words plus one terminator | Parent row requests / bytes | Compact row requests / bytes | Parent graph requests / bytes | Computed graph requests / bytes |
| ---: | ---: | ---: | ---: | ---: |
| 4 + 1 | 2 / 384 | 0 / 0 | 4 / 528 | 2 / 280 |
| 128 + 1 | 7 / 16,256 | 0 / 0 | 9 / 18,384 | 2 / 7,224 |
| 4,096 + 1 | 12 / 524,160 | 0 / 0 | 14 / 589,776 | 2 / 229,432 |

The computed graph's two allocations hold its exact-sized chunk inventory and
resolved edges. A four-word source with a refused out-of-range head took zero
requests during current projection, using its carried refusal before creating
an inventory. The parent issued four requests totaling 528 bytes for that case.
Requested bytes accumulate growth allocations within each phase. Source parsing,
model preparation, serialization comparisons and output formatting occurred
outside tracking. The fixed-layout cost is recorded in the
[struct layout review](chat-model/wide-structs.md#compact-gra-correspondence).

### Source-bound sidecar positions

The sidecar builder accepts an immutable `AnalyzedRevision`. Its URI, exact
source, model and completed alignment come from that owner. The model's
`visit_mor_positions` supplies each main morphology position together with its
selected source payload, index and location. The sidecar renders that payload
through `WriteChat` and converts its retained location with one document line
index. Its output vector reserves from the completed MOR inventory count when
available. Existing relationship rows are serialized from the completed alignment.

```mermaid
flowchart TD
    revision[One analyzed editor revision] --> model[Retained model and completed alignments]
    revision --> source[Exact source and URI]
    model --> walk[Canonical MOR position visitor]
    walk --> position[Private MorPosition with index and source payload]
    position --> unit[Render selected spelling and metadata]
    source --> ranges[One UTF-16 line index]
    position --> ranges
    unit --> sidecar[Current schema-2 sidecar]
    ranges --> sidecar
    model --> sidecar
    sidecar --> current{Producing session current?}
    current -->|yes| reply[Return sidecar]
    current -->|superseded| refused[ContentModified]
```

`main_units` uses the MOR main-position sequence. Regular groups expand into
selected lexical leaves. Replacements use their selected correction words,
retrace and exclusion policy stays with the canonical walker, and tag separators
retain their own positions. Local word annotations remain attached to their
selected source spelling. Replacement targets carry their own source locations
and metadata. The visitor carries admitted selection into presentation, replacing
per-ordinal scans and independent eligibility decisions.

The same visitor supplies token adapters with `MorPosition::token_text()`.
Its `MorPositionPayload` distinguishes a selected lexical word from an
admitted tag. Lexical positions carry nonempty cleaned text and the optional
replacement anchor. Tag positions carry the producing separator and its
canonical glyph. Both borrow the producing model, and token consumption
needs no separate eligibility or spelling pass.

Each relationship array keeps its own domain. MOR links main morphology
positions to MOR items. GRA links MOR chunks to GRA relations. PHO and MOD use
main phonology positions, and SIN uses main sign positions. A presentation joining
those rows needs the corresponding domain inventory. The current extension
consumes utterance ranges and terminal timing for playback.

The count module owns sinks and indexing, `count/selection.rs` owns recursive
selection, and `position_word.rs` owns the borrowed word choices. Admission
binds plain or annotated source spelling to the selecting domain. MOR retains
the nonempty cleaned text. A correction additionally carries its replacement
anchor. PHO and SIN retain the admitted source and give a replacement its own
spoken-original case, including recovered originals allowed by that policy.
Diagnostic extraction renders the selected lexical word. Editor presentation
can retain its local annotations and source span.

On Apple Silicon, the former layout and the current release type compiled
with the same compiler measure 32 and 48 bytes for `MorPosition`. Its retained
text is a borrowed string. `PhoPosition` stays at 24 bytes and `SinPosition`
at 32 bytes. These visitor records add no fields to the persisted AST.

```mermaid
flowchart TD
    authored[Plain or annotated word] --> admission[Admit source and text for a domain]
    admission --> mor[MOR authored word with cleaned text]
    admission --> spoken[PHO or SIN admitted source]
    repl[Authored replacement] --> correction[MOR selected correction and anchor]
    repl --> original[PHO or SIN spoken original]
    tag[Main-tier separator] --> admitTag[Admit a MOR tag glyph]
    mor --> lexical[MOR lexical payload]
    correction --> lexical
    admitTag --> tagged[MOR tag payload]
    lexical --> indexed[Number each admitted MOR position]
    tagged --> indexed
    indexed --> token[Borrow token text and source evidence]
    spoken --> positions[Number each admitted PHO or SIN position]
    original --> positions
```

### Shared phonology source positions

`%mod` and `%pho` borrow one `MainPhonologyPositions` per utterance. The first
health-admitted side observes the main slot count and ordered pauses together.
Each typed source admission classifies its own items once, retaining D8
refusals and the indices and spelling of whole-item pauses. Only a group
whose members are all nonpauses goes to the part scanner. An admitted
plain word stores its single part inline. Both the
main-tier pairing and the `%phoaln` pause rule consume those observations.

Native count admission gives an equal-population proof before main-tier pause
comparison. A pause paired with an item D8 refused is excluded from that
comparison. Mismatched populations go directly to the count finding. When a
pause finding needs a preview, the shared main-tier owner renders it lazily.

```mermaid
flowchart TD
    main["Borrowed main tier"] --> scan["Canonical PHO position walk"]
    scan --> source["Main count and ordered pause positions"]
    mod["Typed %mod source"] --> model["D8 verdict and observed model pauses"]
    pho["Typed %pho source"] --> actual["D8 verdict and observed actual pauses"]
    model --> count["Native count admission per source"]
    actual --> count
    source --> count
    count -->|"Equal populations"| compare["Compare observed pauses against the main tier"]
    count -->|"Unequal populations"| preview["Shared lazy main-tier preview"]
    compare -->|"Misplaced pause"| preview
    model --> companion["Group-safe sources"]
    actual --> companion
    companion --> pairing["%phoaln compares the ordered pause positions"]
```

### Canonical editor relationships

Hover, highlights and navigation consume `SyntaxAnalysis`, which binds the
native CST, exact source and completed model to one immutable producer.
A privately constructed `SourceCursor` observes the protocol coordinate once.
Speaker/header navigation retains this document-wide capability. Cross-tier
operations consume it into an `UtteranceCursor`, selecting its producing
utterance once. The immutable analysis admits a lazy ordered index of utterance
ranges. Later cursor requests binary-search the same analysis and inspect at
most two candidate utterances. The final tier hit keeps the existing endpoint
affinity, including a shared boundary. Overlapping or reordered ranges use
source-order selection. A new revision owns a fresh index. The native
`UtteranceView` retains a fixed-size selection cache
for morphology, phonology and sign. Each requested domain's canonical visitor
feeds a sink that retains one selected position. PHO and MOD share the same
phonology cell. Exact selection returns `ControlFlow::Break` with the borrowed
position, ending the recursive walk immediately. An unmatched original spelling
can retain the first replacement anchor while the walk searches for an exact
correction position. Exhaustion returns that retained fallback. Auxiliary
per-request selection storage stays constant with transcript length. Missing relationships
return before a source walk.

`UtteranceView<State>` shares relationship lookup across raw-model and native
states. `ModelOnly` supports index-based relationship queries. Source-offset selection
requires the native cursor, which grants
CST selection and `Link::locate()` through the carried producing tree. Source
positions are immutable borrowed values with private producers. Completed
`SelectedTarget` and `LocatedLink` values retain their model lifetime without
borrowing the transient selection cache. Mutation remains excluded while the
producing model is borrowed.

```mermaid
flowchart TD
    syntax[Source-bound SyntaxAnalysis] --> ranges[Lazy revision-local utterance ranges]
    ranges --> ordered{Disjoint ranges in source order?}
    ordered -->|yes| nearby[Binary search for up to two candidates]
    ordered -->|no| scan[Keep source-order candidates]
    nearby --> cursor[Apply tier hit and endpoint affinity]
    scan --> cursor
    cursor --> owner[Native UtteranceView]
    owner --> computed{Computed relationship available?}
    computed -->|yes| sink[Canonical early-exit selection]
    computed -->|absent| local[Local target hover]
    sink --> cache[Fixed domain cells share PHO and MOD selection]
    cache --> link[Link retains source and actual target]
    link --> located[Consume into LocatedLink with native geometry]
    owner --> target[SelectedTarget retains actual item and span]
    target --> located
    located --> presentation[Render hover, highlights or destination]
    local --> presentation
    presentation --> current{Producing editor session current?}
    current -->|yes| response[Return response]
    current -->|superseded| withheld[Withhold response]
```

`try_visit_mor_positions`, `try_visit_pho_positions` and
`try_visit_sin_positions` propagate the callback's result through domain leaf
admission, replacement words, nested groups and the indexed source walk. Each
frame returns the same `ControlFlow` result. The LSP therefore has one retained
replacement candidate during traversal and one completed result afterward.
The former mutable `Exact` state and its per-callback guard are retired.

The complete visitors call that same traversal with `Infallible` as the break
payload. Counts, mismatch labels, sidecars and word projections consequently
complete every position. Their irrefutable `Continue` bindings are checked by
the compiler. The obsolete top-level prefix-count API is retired. Source
selection reads canonical domain positions and their retained indices directly.

```mermaid
flowchart TD
    source[Immutable source and domain query] --> visit[Canonical recursive visitor]
    visit --> exact{Exact source position?}
    exact -->|yes| stop[Stop canonical walk<br/>Break carries borrowed position]
    exact -->|no| anchor[Retain first replacement anchor when matched]
    anchor --> more{More positions?}
    more -->|yes| visit
    more -->|exhausted| fallback[Return retained replacement fallback]
    stop --> complete[Complete domain selection]
    fallback --> complete
```

A domain's private-construction view joins actual tier items, canonical source
payloads and completed pair identities from the same utterance. Forward lookup
matches the pair's source index. Reverse lookup matches its target index. Row
order has no semantic role. `Link` retains both payloads. Native target selection
also carries the selected CST span, and consuming `SelectedTarget::into_link`
produces a `LocatedLink` when its computed source exists. The highlight adapter
uses that retained geometry and one document line index.

#### Native Phon companion coordinates

Tree-sitter represents each `%modsyl`, `%phosyl` and `%phoaln` body as one
`text_with_bullets` node. Individual model words have no native CST word nodes.
Hover therefore selects within the producing body's exact byte slice through
`PhonBody::word_at`. This uses the same token scanner as grammar collection,
including one-space separators and CHAT continuation indentation. Rendering
lengths cannot recover the bytes occupied by a continuation.

The scanner's sink either collects a `NonEmptyVec` for section parsing or retains
one `PhonTokenPosition` for coordinates. The latter carries original spelling,
word index and body-relative span without a token vector. Both sinks finish
whole-body whitespace admission before returning. A malformed suffix refuses a
selection even when the cursor preceded the suffix. The geometry scan is
necessary because the parsed model currently discards physical word positions.

Reading the first scalar of a word establishes that its slice is nonempty.
The scanner carries that proof to the first separator or the end of the body,
and only a scan ending on a word can release the accumulated result. A
repeated space discards the partial result. The remaining source still goes
through continuation checks so an invalid continuation keeps diagnostic
precedence. The authored syllabification reference exercises multibyte IPA
on both sides of an indented continuation.

```mermaid
stateDiagram-v2
    [*] --> Start
    Start --> Word: admit first nonempty slice
    Word --> Separator: space or continuation
    Separator --> Word: admit next nonempty slice
    Separator --> Separator: another continuation
    Start --> EmptyToken: leading separator
    Separator --> EmptyToken: repeated space
    EmptyToken --> EmptyToken: keep checking continuations
    Word --> Complete: end of body
    Separator --> Refused: end of body
    EmptyToken --> Refused: end of body
```

`SelectedCompanion<K>` privately joins that native selection with the actual
model word and its relation-specific index. Consuming `resolve` carries completed
counterpart lookup into `ResolvedCompanion<K>`. Rendering consumes that result.
Model and actual phones have distinct wrapper types and typed accessors.
`%phoaln` reads each side's independently computed index from its binding row.

```mermaid
flowchart TD
    cursor[Native utterance cursor] --> body[Exact companion body from producing CST]
    body --> scanner[Canonical Phon scanner with selection sink]
    scanner --> valid{Whole body whitespace admitted?}
    valid -->|yes| word[SelectedCompanion retains actual word and typed index]
    valid -->|no| refused[Withhold selection]
    word --> resolve[Consume resolve using completed binding outcome]
    resolve --> result[ResolvedCompanion retains model and actual counterparts]
    result --> render[Consume into hover]
```

A diagnostic does not by itself determine binding availability. An unknown
syllable constituent code such as E736 preserves reconstructible phone text and
can retain a binding. A malformed syllable such as E735 refuses its parsed word.
Hover follows the model's completed outcome for each case.

Regular groups contribute their selected leaves. Pauses shift phonology
positions while leaving morphology positions unchanged. Sign actions and atomic
sign groups occupy sign positions. MOR replacement targets retain their own
locations for reverse links. Main selection first seeks the exact correction
word and then the authored replacement owner, so an original-word click selects
the first admitted correction while a correction-word click selects that word.
Local main-tier targeting retains its word/angle-group policy. Cross-tier links
select the canonical payload under the cursor within those targets.

The shared CST cursor walks only the producing tier's overlapping branches.
After selecting an outer item, it skips that item's descendants. A nested
phone/sign group therefore remains inside its owning item. The cursor stops at
the requested match and allocates no child vectors. GRA selection retains its
actual relation and computed MOR host, with explicit unavailable host evidence.
Navigation consumes that association directly.

```mermaid
flowchart TD
    relation[Native GRA relation and selected span] --> row[Match GraIndex in completed GRA rows]
    row --> chunk[MorChunkIndex]
    chunk --> host[Canonical MorChunkPosition carries host and payload]
    host --> item[Admit actual MOR host item]
    item --> source[Match host target in completed MOR rows]
    source --> position[Canonical MorPosition retains spelling and geometry]
    position --> hover[Hover and main highlight]
    position --> jump[Definition destination]
    item --> morRange[Locate host item for MOR highlight]
```

These are request-local borrowed views. Canonical payload storage is separate
from persistent AST storage. Native tree/model/source admission survives while
its immutable producer is held. The current-session response boundary still
observes edits, close/reopen and concurrent requests independently.

### TierDomain and PositionalDomain

```rust
enum TierDomain { Mor, Pho, Sin, Wor }        // walks, descent, word membership
enum PositionalDomain { Mor, Pho, Sin }       // counts and extraction
```

`TierDomain` is the vocabulary of the walkers and the membership rule
(`TierWord::admit`), and it has `Wor`. `PositionalDomain` is what a count or
an extraction takes (`count_tier_positions`, `collect_tier_items`,
`AlignableTier::DOMAIN`, `extract_words`), and it has no
`Wor` on purpose: the `%wor` count and pairing are
`WorMainTierProjection`'s (`MainTier::wor_projection`, then `bind_timing`
for the count and `corroborate_wor_timing` for the words), so the count and
extraction functions carry no second implementation of that count. The
overlap-marker position walk in `alignment/helpers/overlap.rs` uses
the shared `%wor` walker and advances its counter only for eligible words.
`PositionalDomain` converts into `TierDomain` infallibly; the reverse is a
`TryFrom` that refuses `Wor`.

Internally, the shared positional traversal carries a static domain through
both top-level and bracketed content. Its emitted payload is domain-indexed:
`%pho` positions can contain a word, a phonological group, or a pause, never a
sign group or action. `%mor` has no atomic-group payload; `%sin` can carry sign
groups and top-level actions. These are producer guarantees, not filters in a
phonology-specific second walk. Runtime-domain public APIs dispatch to this
same traversal; their signatures and alignment policies are unchanged.
Leaf admission emits the domain-typed position directly to the sink. The shared
walk does not receive an optional payload and re-test admission at each leaf;
only the policy owner decides whether a separator, pause or action contributes.

The measuring-group policy selects its atomic payload before constructing a
position. Mutable word traversal asks that same policy for the decision without
an AST payload, while immutable word traversal projects its answer to entered
content. Neither owns a second domain table. Existing spec/reference contracts
cover the container/domain matrix, grouped diagnostic presentation and shared
phonology indices; type-level exclusions do not replace those policy tests.

The same utterance produces different counts per membership domain:

| Rule | Mor | Pho | Sin | Wor |
|---|---|---|---|---|
| Skip retrace groups | Yes | No | No | No |
| Count pauses | No | Yes | No | No |
| PhoGroup | Recurse | Atomic (1) | Skip (0) | Recurse |
| SinGroup | Recurse | Skip (0) | Atomic (1) | Recurse |
| Include fragments (`&+`) | No | Yes | Yes | No |
| Include nonwords (`&~`) | No | Yes | Yes | No |
| Include fillers (`&-`) | No | Yes | Yes | Yes |
| Include untranscribed | No | Yes | Yes | No |
| Include tag-marker separators | Yes | No | No | No |
| `ReplacedWord` aligns to | Replacement | Original | Original | Original |

For the word filter (`TierWord::admit`), shared descent policy and content
walkers, see [CHAT Data Model](chat-model/chat-model.md). Leaf walking,
positional counting and NLP extraction consume that policy differently:
an atomic group contributes one alignment position but no extracted word.
Use the positional owner for structural counts, not the number of callbacks
from a leaf walker or the length of an extracted word list.

### Program word counts

`CountingPolicy` selects retrace entry, replacement side and authored
roles through `visit_counted_words`. Each selection uses the shared
source-order walker and the parsed boundaries. `inspect words` uses
`WRITTEN`, which includes retraced material and visits replacement originals.
It reports original spelling alongside its cleaned projection. `LEXICAL`
skips retraces, visits replacement targets and includes authored lexical
bodies. Programs that count retraced material supply `RetraceCounting::Include`.
In particular, the lexical role policy
counts `x(x)x` and `xxx@u` as authored lexical forms. The current MOR and
WOR rules still exclude their full cleaned marker spellings. Their static
position walk uses `TierWord::admit` and retains the admitted spelling.

```mermaid
flowchart TD
    document[Source content] --> walk[Shared source word walk]
    policy[Program CountingPolicy] --> walk
    enter[Enter or skip a retrace] --> side[Original or replacement target]
    side --> role[Include or exclude authored role]
    walk --> enter
    role --> count[Program word stream]
    document --> tier[Typed dependent tier traversal]
    tier --> positions[Admitted tier positions]
```

### Completing or stopping a word walk

`try_walk_words` uses the same recursive descent and domain policy as
`walk_words`, `walk_words_scoped` and `walk_words_bounded`. Its callback returns
`ControlFlow<B>`. A `Break` carries the actual result through every enclosing
annotation and group immediately. Complete-walk adapters instantiate an
`Infallible` break payload, so their callbacks always continue. Leaf selection,
language scope and boundary classification stay with their existing owners.

The full-content walker has the same two forms. `try_walk_content` can return
a borrowed result from within any bracketed group as soon as it is found.
`walk_content` uses the same recursion with an uninhabited break payload.
Media linkage uses the first admitted timing bullet. An editing guard can
stop at the first written bullet because an occupied timing slot is enough
to prevent replacing its media metadata.

```mermaid
flowchart TD
    content[Main-tier content and bracketed groups] --> walk[Visit the next eligible leaf]
    walk --> callback{Callback result}
    callback -->|Continue| walk
    callback -->|Break with evidence| result[Return through every enclosing group]
    walk -->|End of content| complete[Complete observation]
```

Retrace joining selects a closed `JoinRequirement` from the actual final
retrace and requested scope. Only repetition requires borrowed material.
The prefix comparison interleaves plain-word admission with borrowed spelling
comparison, stopping at the first refusal or complete match. Corrections and
the broad same-speaker scope avoid material extraction. `EligibleJoin` retains
its owned successor and exclusive target borrow through consuming application.
Neither endpoint can change while that admitted operation is held.

### Retrace handling, alignment-critical

Retraces are the most alignment-critical content type. A `Retrace` node
wraps content the speaker said then corrected.

| CHAT | Rust kind | JSON kind |
| --- | --- | --- |
| `[/]` | `Repetition` | `repetition` |
| `[//]` | `Retracing` | `retracing` |
| `[///]` | `Reformulation` | `reformulation` |
| `[/-]` | `FalseStart` | `false_start` |

JSON stores the kind under the required `retrace_kind` property. This
lets the decoder refuse the former `kind` property, where
`reformulation` described `[/-]`.

- **Mor:** skip entirely (count `0`). The retrace was a false start;
  only the correction carries morphological analysis.
- **Pho, Sin:** recurse, words were physically produced and have
  phonological / gestural data.
- **Wor:** recurse, retrace ancestry does not change `%wor` membership.

**Critical invariant:** parsing must preserve retrace structure, including
its annotated wrapper and its position at either content layer. This includes
single-word retraces with
replacements (`word [: repl] [* err] [//]`). If a retrace is
accidentally emitted as a bare `ReplacedWord`, it counts for `%mor`
alignment, causing false E705 errors. The canonical retrace and replacement
references exercise their distinct extraction policies. Full data model + parsing
pipeline + CHAT examples in
[Retraces and Repetitions](../chat-format/retraces.md).

### AlignmentPair

```rust
struct AlignmentPair<S = usize, T = usize> {
    source_index: Option<S>,
    target_index: Option<T>,
}
```

Generic index-pair primitive. `Some`/`Some` means both indices are present;
one `None` represents a mismatch placeholder. Structural aliases retain their
index spaces: `MorAlignmentPair` uses `MainWordIndex`/`MorItemIndex`,
`PhonologyAlignment<I>` rows use `MainWordIndex`/`I` (`PhoItemIndex` for
`%pho`, `ModItemIndex` for `%mod`), and `SinAlignmentPair`
uses `MainWordIndex`/`SinItemIndex`. Main-tier positions remain domain-relative;
sharing `MainWordIndex` does not make Mor and Pho positions interchangeable.

The Phon companion bindings are not main-tier alignments and do not use
`AlignmentPair` or `MainWordIndex`. They name the index spaces they join:
`SylBindings<ModItemIndex>` and `SylBindings<PhoItemIndex>` answer
`source_of(SylWordIndex)` with a source item, and a `PhoalnRow` pairs a
`ModItemIndex` with a `PhoItemIndex`. A position becomes an item only through
the accessor of its own space (`Utterance::mod_item`, `Utterance::pho_item`,
`SylTier::word`), so no reader converts an index to `usize` by hand. See
[Phon alignment outcomes](#phon-alignment-outcomes).

Index construction is also distinct from sequence admission. Zero-based index
newtypes accept any `usize`; they identify a domain without certifying bounds
or a particular transcript. `SemanticWordIndex1` additionally excludes zero,
including on JSON import. Its `to_chunk_index()` safely subtracts one, but the
result may still exceed the MOR tier's chunk count. `MorTier::chunk_at()` takes
the raw zero-based index and returns `None` when no chunk exists. `GraHeadRef`
classifies wire zero as `Root` and positive values as word references; this
classification does not validate a dependency graph.

`is_complete()` checks only that both indices are present;
`is_placeholder()` checks for absence. Neither proves bounds, source identity
or that a producer computed the row. Likewise,
`TierAlignmentResult::is_error_free()` inspects diagnostics only, not provenance
or completeness of a publicly accumulated result.

### Per-domain results

| Type | Function | Source → Target |
|---|---|---|
| `MorAlignment` | `align_main_to_mor()` | Main → `%mor` items |
| `PhoAlignment` | `align_main_to_pho()` | Main → `%pho` tokens |
| `ModAlignment` | `align_main_to_pho()` | Main → `%mod` tokens (the same phonology domain and algorithm; targets are `ModItemIndex`) |
| `SinAlignment` | `align_main_to_sin()` | Main → `%sin` tokens |
| `GraAlignment` | `align_mor_to_gra()` | `%mor` chunks → `%gra` relations |
| `SylBindings<ModItemIndex>` | the Phon admission | `%modsyl` words → `%mod` items |
| `SylBindings<PhoItemIndex>` | the Phon admission | `%phosyl` words → `%pho` items |
| `PhoalnBindings` | the Phon admission | `%phoaln` words → D5 slots of `%mod` and `%pho` |

`%gra` aligns to `%mor` *chunks*, not items. Clitics create additional
chunks (`pro|it~v|be&PRES` = 2 chunks: main + post-clitic).

### Trait abstractions

| Trait | Purpose | Implementors |
|---|---|---|
| `IndexPair` | `source()`/`target()` on any pair type | `AlignmentPair`, `GraAlignmentPair` |
| `TierAlignmentResult` | Read-only `pairs()`/`errors()` | Structural alignment result types |
| `MainTierAlignment` | Domain-typed source and target identity lookup | `MorAlignment`, `PhonologyAlignment<I>`, `SinAlignment` |
| `AlignableTier` | What a structural tier provides for generic alignment | `PhonologyTierRef<S>`, `SinTier` |

Native positional count admission uses `AlignableTier`. Completed results retain
streamed correspondence and their findings.
`%mor` uses an input observation with the main and morphology tiers and
their counts. Its terminator check compares the variants while ignoring
source locations. A mismatch in counts or the terminator requests the same
lazily rendered tier preview. `%gra` takes `MorTier` as its source.

The [shared positional admission](#shared-positional-admission) graph carries
phonology count equality into pause comparison. Diagnostic rendering visits main
content again only on the failure path.

### `%wor` drift is not a structural alignment error

`%wor` is a timing-annotation sidecar, not a structural dependent tier.
Validation does **not** reject a `%wor` word-count mismatch. The positional
counts it checks are the main tier against `%mor`, `%pho`, `%mod` and
`%sin`, and `%mor` against `%gra`; the Phon companion counts are rules of
the Phon admission, which validation also runs. (The count-only
`ChatFile::validate_alignments` gate is removed in 0.35.0: full validation
with alignment reports the same counts.)
This does not exempt `%wor` syntax, word bullets or media-linkage evidence
from their own validation rules.

Consumers that need timings call `bind_wor_timing()`. Its typestate result is
one of `Missing`, `Drifted`, or `CountMatched`. A
`CountMatchedWorTimings` value exposes the common count and borrowed word pairs
after equal counts have been observed under the named `FilteredLexicalV1`
membership policy. The borrowed words retain their original model fields;
count matching does not admit those fields as corroborated timing. Position
permits the next comparison. Callers that need timing slots must pass
that state to `corroborate_wor_timing()`, which compares the parsed `%wor`
display tokens with the canonical display sequence derived from the main tier.
Only `CorroboratedWorTimings` exposes positional slots. Each such slot takes
lexical identity from the main tier and timing from the corresponding `%wor`
word bullet. `%wor` text may refuse unsafe reuse but cannot supply lexical
identity. A present but untimed slot is `WorSlotTiming::Unaligned`; it is not
conflated with a missing tier or count drift.

When the sidecar is already present, use
`main.wor_projection().bind_present_timing(wor)`: it returns either count-matched
evidence or count drift. The optional binding route delegates after handling
absence. Binding consumes the selected main-tier slots and borrows the recorded
words in one pass. Each retained slot owns the two sides of one positional pair.
If one side ends early, drift reports the exact counts, including any surplus
recorded words. An unmatched untranscribed marker also causes drift. A surplus
marker after the final matched word is detected when finishing placement. Its
interval stays on the written tier, and the sidecar cannot supply a timing
binding. Corroboration consumes the paired slots in their admitted order.

One ordered traversal and one membership policy supply both the count and
projection. The alignment phase carries the count-only observation of its
utterance into the unit inventory and timing sidecar. This avoids building a
projection for every utterance and repeating the walk when a timing tier
exists. The structural aligners borrow the same selected morphology, grammar
and sign tiers as the unit inventory, which writes every native ordinal
through one producer. Timing binding and tier generation request the full projection with
borrowed words and producing root positions. See
[`%wor` Timing Semantics](wor-timing.md) for the timing contract.

```mermaid
flowchart LR
    main["Borrowed main-tier content"] --> walk["Ordered slot admission"]
    walk --> count["Count only"]
    tier["Optional parsed %wor"] --> observed["Observed word counts for one utterance"]
    count --> observed
    observed --> units["Alignment unit inventory"]
    observed --> summary["Timing sidecar for parse-admitted tiers"]
    walk --> retained["Projection with borrowed words and roots"]
    retained --> binding["Match projected slots to recorded words"]
    tier --> binding
    binding -->|unplaced word or marker| drift["Exact counts and any stretch-placement refusal"]
    binding -->|every recorded slot placed| pairs["Count-matched positional pairs"]
    pairs --> spelling["Lexical corroboration"]
    retained --> generation["Generated %wor"]
```

### Phon tier-to-tier alignment

A second class of alignment operates **between dependent tiers**. It is a
different layer from the main-line pairing described above: the main line
pairs with `%mod` and `%pho` one token per word, while the four Phon
companions pair with those source tiers and never with the main line. The
[Phon tiers chapter](../chat-format/phon-tiers.md#known-differences-from-the-specification)
shows the one case where the two layers disagree about a file.

| Companion | Source relationship | Count code |
|---|---|---|
| `%modsyl` | `%mod` words | E725 |
| `%phosyl` | `%pho` words | E726 |
| `%phoaln` | D5 slots from both `%mod` and `%pho` | E727 |
| `%phoint` | `%pho` words, one interval group each | E746 |

`%modsyl` is a syllabified reannotation of `%mod`, and `%phosyl` of `%pho`;
those counts match directly. `%phoint` has one group per `%pho` word.
`%phoaln` has one word per D5 source slot, with both source tiers required.
`PhoalnSlots` walks the source lists by position: while both lists have a
word, the two share a slot; after one list ends, each remaining word occupies
a slot. A pause is a word like any other in the walk. That the two words of
a slot are both pauses or both not is rule 2.8 (E774), judged before the
grammar and so before the walk: a pause on one tier only stops the tier.
Authored alignment pairs never decide which source position advances.

`PhoalnWordBinding` carries the alignment word and its source-owned slot.
The count, editor relationships and reconstruction consume the same D5
positions. A missing alignment word cannot shift later source bindings, and
an insertion cannot create a new source slot. E727 reports the single slot
count obligation.

D5 metadata starts from the already-admitted source words. They arrive as
`PhonSourceWords<ModSource>` and `PhonSourceWords<PhoSource>`: the same
representation and two types, so the model words cannot be passed where the
actual words belong. The walk does not reclassify raw `%mod`/`%pho` text.
The consuming slot owner is not cloneable. Each slot knows its positions in
their own index spaces: a `ModItemIndex` for the `%mod` item and a
`PhoItemIndex` for the `%pho` item, each minted from the tagged word list,
so the two cannot be swapped or read as main-tier words.

`PhoalnSlots::walk` pairs every slot with every authored word exactly once
and hands each pairing to its caller as a `PhoalnWordBinding`: `Bound` (an
authored word and the slot it occupies), `MissingAlignment` (a slot no
authored word occupies; it has no row and still counts) or
`SurplusAlignment` (an authored word past the last slot; its row is
`PhoalnRow::Surplus`). Word `n` occupies slot `n` until the words or the
slots run out, so a walk meets surplus words or unbound slots and never
both. The walk returns a `SourceSlotCount` only when it is
exhausted, so a prefix count cannot stand in for the rule 2.5 verdict.

```mermaid
flowchart TD
    sources["Admitted source words<br/>tagged %mod and %pho"] --> walk["PhoalnSlots::walk<br/>one pass"]
    tier["Immutable alignment tier"] --> walk
    walk --> bound["Bound word<br/>Count slot; keep its slot (Both,<br/>or ModelOnly / ActualOnly past<br/>the end of one tier);<br/>compare phones (2.3, 2.4)"]
    walk --> missing["Missing word<br/>Count unbound slot, no row"]
    walk --> surplus["Surplus word<br/>Count it; its row is derived"]
    bound --> complete["SourceSlotCount<br/>only from an exhausted walk"]
    missing --> complete
    surplus --> complete
    complete --> result["Rule 2.5 verdict<br/>and, when recorded, PhoalnBindings"]
```

The grammar walk checks each side under rule 2.1 and holds the ordinals
that witnessed a two-null pair. Only a full grammar admission carries those
ordinals forward for rule 2.2. A later malformed side discards the pending
observations. Readers of bindings alone keep no ordinals. This eliminates
the separate pass over the pairs for rule 2.2.

```mermaid
flowchart LR
    word["Source-owned alignment pairs"] --> check["Check rule 2.1; observe null-pair ordinals"]
    check -->|Malformed side| refusal["Rule 2.1 finding"]
    check -->|Every side admitted| grammar["Admitted words with null-pair ordinals"]
    grammar --> findings["Publish rule 2.2 findings"]
    grammar --> slots["Walk D5 source slots and compare admitted sides"]
```

That one pass serves every reader. The reconstruction rules 2.3 and 2.4
compare each `BoundPhoalnWord` with the source words of its slot; the count
rule 2.5 reads the returned count; and the bound slots of `PhoalnBindings`
are collected on the way when the alignment set records the relationship
(the caller passes a closure that keeps them), and not built at all when it
does not (the closure drops them). The count is known only at the end of the
walk and is reported before the per-word findings, so those are held until
it is. A finished walk proves its traversal finished, not that the
transcript or its phonetic correspondence is valid.

`PhonAdmission` owns the one admission used by content validation and
`compute_alignments()`. The diagram separates source presence, grammar and
usable source evidence: the name `AdmittedSyllables` or `AdmittedAlignment`
does not mean the complete CHAT document is valid.

```mermaid
flowchart TD
    utterance["Borrow one utterance"] --> analysis["JudgedSources<br/>Classify companion tiers and keep the first %mod and %pho"]
    analysis --> words{"Rule 4.1<br/>Judge D8 once per source"}
    words -->|"D8 refused a word or source is unparsed"| badwords["Source reports its own diagnostic<br/>Stop companion"]
    words -->|"No D8 refusal"| require{"Required source present?"}
    require -->|"No"| missing["Stop: E771"]
    require -->|"Present"| present["PresentSource<br/>retained CompanionNeed"]
    present --> groups{"Admit groups"}
    groups -->|"Pause"| pause["Stop: E772"]
    groups -->|"No observed pause"| safe["GroupSafeSource"]
    safe -->|"%modsyl, %phosyl, %phoint"| grammar{"Companion grammar<br/>(needs the proof of its own sources)"}
    safe -->|"%phoaln: both sources"| positions{"Pause positions (rule 2.8):<br/>each slot holds a pause on both<br/>%mod and %pho, or on neither?"}
    positions -->|"One-sided pause"| onesided["Stop: E774"]
    positions -->|"Yes"| aligned["PauseAlignedSources"]
    aligned --> grammar
    grammar -->|"Refused tier"| refused["Stop: E601 naming<br/>rule 1.1, 2.1 or 3.1"]
    grammar -->|"Parsed tier with no body"| empty["Stop: E735 (%modsyl, %phosyl),<br/>E739 (%phoaln) or E316 (%phoint),<br/>naming rule 1.1, 2.1 or 3.1"]
    grammar -->|"Parsed, word or side malformed"| malformed["Stop: E735 or E739"]
    grammar -->|"One source admitted"| gsource["GrammaticalSource"]
    grammar -->|"%phoaln admitted"| gpair["GrammaticalSources<br/>model and actual"]
    gsource --> trust{"PhonBindingTrust<br/>one decision for the relationship"}
    gpair --> trust
    trust -->|"Unknown provenance<br/>or recovered tiers"| withheld["Admitted companion<br/>Source words withheld"]
    trust -->|"Vouched"| source["Admitted companion<br/>Borrowed PhonSourceWords"]
```

Beside this chain, and whatever it concludes, a companion whose binding parse
health does not vouch for is reported with the E600 skipped warning when the
companion and every source tier it names are parsed. See
[Withheld trust](#withheld-trust).

The implementation lives in `talkbank-model`:
`validation/utterance/phon_tier.rs` owns `PhonAdmission` and the admitted
companion types. `JudgedSources` borrows the utterance that supplied the
source words and companions. Recording takes that evidence alone and reads
parse health and record timing from its utterance. `phon_tier/sources.rs`
admits source words, requires the
sources, and checks group pauses. Its grammar step takes a `GroupSafeSource`
for a single source or `PauseAlignedSources` for `%phoaln`. It returns a
parsed companion with a `GrammaticalSource` or `GrammaticalSources` proof.
The latter uses one trust decision to yield an `AlignmentSources` with both
sources or neither. Only the grammar transition grants access to the
parsed companion. The signatures enforce the order from D8 through
presence, group pauses, `%phoaln` pause positions, grammar and trust.
`phon/source.rs` owns
`PhonSourceWord` and its D2 comparison text, D3 phones and D4 timed elements.
`metadata/alignment/phoaln.rs` owns D5 slots and their bindings. For `%phoaln`,
both presence checks precede either group-pause check, and both sources must
be admitted to enable source-dependent relationships.

Two classifications of a dependent tier feed this admission, and each is
written once in the model. `DependentTier::phon_companion_role` says whether
a tier is one of the four companions (parsed or refused) and, if so, which:
it returns a `PhonCompanionRole` whose variant carries a `PhonCompanion<K>`
typed by the companion's relation `K` (`ModsylRelation`, `PhosylRelation`,
`PhoalnRelation` or `PhointRelation`). `DependentTier::phonology_source`
says whether a tier is the `%mod` or the `%pho` source and attaches its tag
(`ModSource` or `PhoSource`). The companion loop reads the first; the source
lookup (`Utterance::phonology_source`, once per source kind) reads the
second. Both matches are exhaustive, so a new tier variant must be placed in
each to compile.

The companion classification is generated, together with everything else
that depends on which companion a tier is, from one table: the
`phon_relations!` invocation in `phon/identity.rs`. Each row names a kind,
its parsed and refused `DependentTier` variants, its parsed tier type, its
section grammar, its sources and its three stopping rules. From the rows come
the four relation types and their `PhonRelation` and `BoundRelation`
implementations, `PhonCompanionRole`, `PhonTierKind::sources`,
`health_tier`, `binding_health_tiers`, `presence_rule`, `group_pause_rule`,
`grammar_rule` and `lower`. A parsed tier is paired with its relation
through `PhonRelation::Tier`, so a `%phosyl` body cannot be offered as a
`%modsyl` companion. The source a companion reads, the index space of its
binding, its diagnostic codes and its slot in the alignment set all follow
from the relation, and two tiers cannot be crossed. The parse-health gates,
the admission's source lookups and the skipped warning derive from the same
rows; none of them restates a list. The file also owns `PhonRule`, the closed
set of rule numbers every Phon diagnostic cites, and `PhonRule::codes`, the
error codes each rule can be reported with.

"The companion tier of a kind" has one definition, like "the source tier":
`Utterance::phon_companion::<K>()` is the first tier of the kind, parsed or
refused. The recorded outcome, the parsed-tier accessors (`modsyl_tier`,
`phosyl_tier`, `phoaln_tier`, `phoint_tier`), the alignment units and the
language server all read it, so none of them can name a later duplicate
while another names the first.

Parse health is asked once per companion, by `PhonAnalysis::enter`. The
answer is a `PhonBindingTrust` from `ParseHealthState::phon_binding_trust`:
`Vouched`, `UnknownProvenance`, or `Recovered` with the nonempty list of the
binding's tiers that were recovered (the companion, a source, or several).
That one value is handed to the withheld-warning predicate and to
`admit_words`; no later step consults parse health again.
`can_bind_phon_companion` is the same answer reduced to a boolean. `%phoint`
uses the same question as the other three companions.

##### Withheld trust

When the answer is not `Vouched`, the rules that compare a companion with its
source words are not run (1.3 and 1.4; 2.3 to 2.5; 3.2 and 3.6). That is
reported, by the E600 skipped warning (or its unknown-provenance wording),
once per companion, for all four kinds, under one condition read from the
relation table: the companion is a parsed tier and every source tier its
kind names is a parsed tier. A refused companion, a missing source and a
source kept as raw text are not "skipped": each has its own diagnostic.
The recovery wording names each recovered tier itself and marks that tier's
own line: a `%phoaln` whose `%pho` was recovered is told so about `%pho`,
never about `%mod` or about "the `%mod/%pho` tiers".

The warning is a finding of the admission, like a rule diagnostic. It is
never stored in the alignment set's diagnostics and never read back from
them, so `Utterance::validate` reports it without a prior
`compute_alignments()`, and a validation after an edit reports the tiers as
they then stand. Withheld trust is decided before the companion's rules:
a companion that is skipped and also breaks a rule gets the warning, its
rule's diagnostic, and the `Skipped` outcome.

An unparsed source stops the companion at rule 4.1 and owns its own
finding. A missing source is handled by the presence step. Once the
companion passes grammar, withheld trust stays explicit in
`ReconstructionSource::Withheld` or `AlignmentSources::Withheld`. Independent
checks can still report an illegal constituent code, a two-null pair or
invalid interval timing, while source-dependent counts and reconstruction
remain unavailable. `Bound::conclude` consumes the admitted syllabification
or alignment value, reporting its rules and building its outcome in one pass;
without admitted sources the outcome is `SourceUnavailable`. `%phoint` has no
recorded outcome and is consumed by `Admitted::report`.

Each `%phoaln` side must be one phone or one pause.
`is_one_phone_or_pause` judges a side by counting the units the D8 scanner
emits; it builds no source word and allocates nothing.

The scanner retains the first pending diacritic's offset while admitting
further leading diacritics. The base consumes that pending prefix to produce
one phone. U+0335 extends the open phone if it follows a base or combining
diacritic. Immediately after a directional diacritic, it belongs to that
diacritic's role decision. The authored E773 examples express the resulting
phone boundaries as `%phoaln` rows.

For syllabification, the comparison borrows the spelling of a plain word
or the only part of a one-part group. A group with several parts joins those
parts in order. The authored E737 examples cover both group forms.

```mermaid
flowchart LR
    first["First leading diacritic"] --> pending["Pending prefix carries its first offset"]
    pending -->|Another leading diacritic| pending
    pending -->|Base consumes the prefix| open["Open phone"]
    open -->|Combining stroke follows a base or combining mark| open
    open -->|Next phone or end| emit["Admitted phone for the alignment row"]
    group["Admitted source group"] --> count{"Number of parts"}
    count -->|One| borrow["Borrow the part's spelling"]
    count -->|Several| join["Join parts in source order"]
    borrow --> compare["Compare with the syllabified word"]
    join --> compare
```

#### One admission per validation

The admission that decides a companion's alignment outcome is the one that
finds the rules it breaks. `PhonAdmission` has three entry points over that
one admission:

| Entry point | Findings | Outcomes | Used by |
|---|---|---|---|
| `validate` | reported | not built | `Utterance::validate`, `ChatFile::validate` |
| `record` | not built | recorded | `Utterance::compute_alignments` |
| `record_carrying` | nonempty findings returned | recorded | Complete file validation |

`compute_alignments` builds no Phon diagnostic at all: every finding is
offered as a closure, and a reader that wants none never runs it. An editor
that recomputes alignments for inlay hints pays for the outcomes only.

File alignment completes a Phon admission for every utterance. A local
mutable buffer collects its diagnostics. `AlignedPhon` keeps nonempty
buffers in utterance order, tagged with their producing positions. Validation
consumes those buffers alongside the same immutable aligned model. A position
without a retained buffer has completed admission with no findings.

```mermaid
flowchart LR
    compute["record_carrying<br/>one PhonAdmission"] --> outcomes["AlignmentSet.phon<br/>modsyl, phosyl, phoaln"]
    compute --> found{"Any findings?"}
    found -->|Yes| findings["Retain nonempty findings at the utterance position"]
    found -->|No| gap["Completed admission with no retained row"]
    findings --> validate["Consume findings in utterance order"]
    gap --> validate
    alone["validate without a<br/>preceding computation"] --> fresh["one PhonAdmission<br/>outcomes not built"]
    hints["compute_alignments"] --> quiet["one PhonAdmission<br/>no diagnostic built"]
```

The file retains the nonempty findings only until reporting consumes them.
The alignment cache keeps the companion outcomes. Standalone raw-model
validation admits the tiers as they currently stand.

#### Retained source facts within one analysis

`ObservedPhonTiers` captures the first model and actual source and all
companion occurrences during one pass over the dependent tiers. The first
four companions fit in the capture's inline buffer. Judgment borrows a
nonempty view of that exact buffer for the duration of the alignment or
validation operation. This also preserves the order of any extra
occurrences when the buffer has spilled.

```mermaid
flowchart LR
    tiers[Dependent tiers] --> capture[Capture selected sources and ordered companions]
    capture --> any{Companions present?}
    any -->|No| verdict[D8 source verdict only]
    any -->|Yes| borrowed[Borrow the captured companion slice]
    borrowed --> judge[D8 source words and scoped judgment]
    judge --> use[Compute outcomes and report findings within the borrow]
```

Parsed source owns lazy group findings and D8 word admission results,
including structured failures. Companions use the same admitted words
for reconstruction. Ordinary phonology without a companion requests the
D8 verdict only.

`CompanionNeed` retains the companion kind and diagnostic location through
`require()` and the consuming `admit_groups()` transition. It derives its label
from the generated Phon catalog and its rule numbers from `PhonTierKind`. A retained
group finding contains the source word and pause, never a diagnostic rendered
for the first companion. Each requesting companion binds its own rule and label.
For alignment, both presence requirements still precede either group check,
even if another companion has already found a pause in the actual source.

```mermaid
sequenceDiagram
    participant C as Companion checks
    participant A as PhonAdmission
    participant S as Parsed source
    C->>A: Require source with CompanionNeed
    A->>S: Read group finding initialized once
    S-->>A: Source finding without companion context
    A-->>C: Group-safe capability or rule-specific refusal
    C->>A: After grammar, admit source words with PhonBindingTrust
    A->>S: Read D8 result initialized once
    S-->>C: Borrowed PhonSourceWords or retained source failure
```

The admission borrows the utterance, so dependent-tier mutation cannot coexist
with its retained facts or returned capabilities. A new admission after
mutation starts without evidence from the previous source. This is scoped
reuse within one admission, not a global cache. The alignment computation and
the validation that follows it share one admission through the returned
`PhonFindings`, described above.

Peer-parser controls exercise all companions together and distinguish the
three group-pause rule contexts from an alignment missing-source refusal.

These diagnostics describe the supplied CHAT tiers, not the provenance or
cause of a mismatch. See
[Reading a diagnostic](../chat-format/phon-tiers.md#reading-a-diagnostic)
for the boundary between structural validation and transcription repair.

#### Refused companions and the grammar rule

A companion line whose content the Phon grammar refuses never becomes a
parsed tier. Both parser backends keep it as
`DependentTier::Unparsed{Modsyl,Phosyl,Phoaln,Phoint}`, whose payload is a
`RefusedPhonTier<K>`: the raw line together with a `PhonRefusal`, one of
`Grammar` (the section grammar's own error), `NoSeparator` (the line has no
`:<TAB>` after its label, so it has no body) or `ReportedDamage` (the body
is grammatical, and the line is kept as text because its parser reported
damage on it). `K` is the tier's relation, not its grammar, because `%modsyl`
and `%phosyl` share a grammar and are still two tiers.

The refusal is a function of the retained line, and the JSON form is the
line alone. A parser keeps a grammatical line unparsed only for damage it
reported, so reading such a line back as `ReportedDamage` makes writing and
reading a document the identity for everything a parser can produce, and its
message does not call well-formed text malformed. A `source` that is more
than one tier line (a line break not followed by the continuation tab) is
refused by the shared line admission. Both backends borrow the admitted
source, label and body through the grammar reading. Recovery retains them
as an owned `UnparsedTier`.

The line's own label is checked where the refusal is built. On JSON import a
line of another tier is a deserialization error, so an `UnparsedModsyl`
cannot hold a `%com` or a `%phosyl` line. `PhonTierKind::lower`, the one
lowering both parsers call, is total: handed a line whose label is not the
kind's, it reports an internal error at the line and returns the
`DependentTier::UnreadableText` marker under the line's own label, so the
two backends cannot treat that case differently and the line's slot stays
in the model. The
parser adds no diagnostic for a `Grammar` refusal. Validation reports it, on
the edge that has already established source presence and the absence of a
group pause, as one E601 whose message names rule 1.1, 2.1 or 3.1. Reporting
it there is what keeps the specification's order: a companion that lacks its
source is E771 and nothing else, even when its text is also malformed.

A refused companion taints only its own parse-health domain. The pairings of
the main line with `%mor`, `%pho` and `%mod` in the same utterance are still
computed and still report their own count errors.

#### Phon alignment outcomes

`AlignmentSet::phon` holds the optional outcomes for `modsyl`, `phosyl`
and `phoaln`. The first encountered companion of each kind fills its slot
with a present `PhonAlignmentOutcome`. A later companion can report findings
while the first outcome stays in place. An empty slot after the walk means
the utterance has no companion of that kind. The record filled during the
walk is the record the alignment set retains.

The first companion tier of a kind decides the outcome, in this order of
precedence:

| Outcome | JSON `status` | Decided when |
|---|---|---|
| `None` | field omitted | The utterance has no such companion tier |
| `Skipped` | `skipped` | The companion tier and every source tier it names are parsed, and parse recovery or unknown parse provenance withholds trust in one of them. Decided before the companion's rules, so it holds even when the companion also breaks one |
| `Refused` | `refused` | Otherwise, a presence, group-pause or grammar rule stopped the companion. This includes a companion kept as raw text and a companion whose source tier is missing. Validation reports that one rule |
| `SourceUnavailable` | `source_unavailable` | Otherwise, the companion is grammatical and a source tier cannot supply D8 words: it is kept as raw text, or D8 refused one of its words. The source tier owns that diagnostic |
| `Aligned` | `aligned`, with `pairs` and `count_mismatch` | Otherwise. The companion is bound to its source words; `count_mismatch` is `null`, or the two counts of a rule 1.4 or 2.5 mismatch |

The same condition decides `Skipped` for all three relationships (and the
warning for `%phoint`, which has no recorded outcome): it is read from the
relation table, so `%phoaln` is skipped only when both `%mod` and `%pho` are
parsed, as a syllabification tier is only when its one source is. A skipped
outcome is its status alone. The warning that explains it is a finding of
validation, stated from the tiers as they are when validation runs; computing
alignments formats no warning and stores none.

JSON places each present outcome directly in the alignment set object with
its `status` and the fields for that status. Omission decodes to `None`.
When a field is present, the decoder requires a tagged outcome and rejects
`null`, `{"status": "absent"}` and unknown outcome keys.

```mermaid
flowchart LR
    tiers["Walk authored Phon companions in order"] --> slot{"First companion of its kind?"}
    slot -->|Yes| record["Record the present outcome with its binding or refusal status"]
    slot -->|Later duplicate| findings["Report findings and retain the first outcome"]
    record --> complete["Retain the three optional outcomes in the alignment set"]
    findings --> complete
    complete -->|Present| status["Write a tagged JSON object"]
    complete -->|Absent| omit["Omit the JSON field"]
```

An aligned binding stores no diagnostic either. A count mismatch is two
numbers (`SylCountMismatch`: `words` and `source_words`; `SlotCountMismatch`:
`words` and `source_slots`), and the rule 1.4 or 2.5 diagnostic is formatted
from them where validation reports it. A JSON document therefore cannot
supply a diagnostic of its own choosing through an outcome, and a document
whose counts are equal, or disagree with its rows, is refused.

The outcome is generic over its binding type, because the three
relationships join different index spaces:

| Field | Binding type | It says |
|---|---|---|
| `modsyl` | `SylBindings<ModItemIndex>` | `source_of(word)`: the `%mod` item a `%modsyl` word is bound to. The pairing is by position, so the binding holds the two word counts (the tier's and its source's), not a table; how many words are bound is the smaller |
| `phosyl` | `SylBindings<PhoItemIndex>` | the same, for `%phosyl` and `%pho` |
| `phoaln` | `PhoalnBindings` | `row(word)`: one `PhoalnRow` per authored word, `Bound` to a `PhoalnSlot` (`Both`, or `ModelOnly` or `ActualOnly` past the end of the other tier), or `Surplus` when it lies past the last slot. The binding stores the slots of the bound words and what lies past them, so a surplus row is derived and is never before a bound one |

In JSON every row is `{"source_index": .., "target_index": ..}`. For a
syllabification tier row `n` is `{"source_index": n, "target_index": n}`,
one per bound word, and a document whose rows are anything else is refused.
For a `%phoaln` row either may be `null`; both `null` is `Surplus`, and
surplus rows are the last rows, as many as the stated counts imply (a
document that says otherwise is refused). A
consumer reads `PhoalnRow::model()` and `actual()` and cannot index the main
tier with either. The schema definitions are named for what they bind: the
three outcomes are `SylBindingsToModItemIndexOutcome`,
`SylBindingsToPhoItemIndexOutcome` and `PhoalnBindingsOutcome` (each holds
its binding's fields beside `status`), and their rows are
`SylBindingToModItemIndex`, `SylBindingToPhoItemIndex` and `PhoalnRow`. The
main-tier ones are named the same way
(`MainWordIndexToPhoItemIndexAlignment`,
`MainWordIndexToModItemIndexAlignment`, and a
`MainWordIndexTo...AlignmentPair` per target space).

Every Phon diagnostic is reported by `Utterance::validate` whether or not
`compute_alignments()` has run, so `AlignmentSet::collect_errors` returns
none of them.

#### Typed representation

Syllabification retains source word text and admits a typed view containing
lexical phones, bare marks and known or unknown constituent codes. Alignment
pairs distinguish correspondence, insertion, deletion and an explicitly
invalid two-null pair. JSON import does not restore parser trust or turn
malformed content into valid data.

Pause recognition borrows grammar-admitted source text. Source projections and
group findings carry that evidence without constructing owned pause values.

A tier body is divided into tokens once, by `phon_tokens`, which returns
`PhonToken`s: slices of the body, each proved nonempty and free of a space or
line break. The section parsers build their model values from those proofs,
so the model cannot hold the empty shapes the grammars have no production
for. A `%modsyl` or `%phosyl` word is a `SylWordText` and a `%phoint` timed
element's text is a `PhointText`, each one token; the pairs of a `%phoaln`
word and the phones of a `%phoint` group are `NonEmptyVec`s. The words of a
phonological group `‹...›` in `%pho` or `%mod` (`PhoGroupWords`) are a
`NonEmptyVec` as well. The re2c parser requires a first word. The Tree-sitter
lowerer admits the ordered words into `PhoGroupWords` at its CST boundary,
moving the existing buffer into the type. JSON requires a first array member.
D8 admission of a source word receives the resulting nonempty group.

A single Tree-sitter phonology or sign group position can contribute at most
one tier item. Its lowerer returns that item directly, tagged as a word,
token, or group. The encompassing tier appends it to the tier's item buffer.

```mermaid
flowchart LR
    pho["Typed phonology position"] --> pho_item["Optional PhoItem"]
    pho_words["Ordered group words"] --> proof["PhoGroupWords"]
    proof --> pho_item
    sin["Typed sign position"] --> sin_item["Optional SinItem"]
    pho_item --> pho_tier["Phonology tier items"]
    sin_item --> sin_tier["Sign tier items"]
```

The three section parsers take a `PhonBody`, the
text after `%label:<TAB>` proved nonempty, and return a `NonEmptyVec`, so
none of them has an opinion about an empty body. A tier with no body at all
is decided once, by the lowering: it is still a parsed tier with an empty
list. That is the one emptiness validation reads, and the empty-content rule
and the grammar rule both report it.

Syllable admission retains source-borrowing phone/code tokens in a private
complete-word view, `SylWordRef`. It is the only tokenized form of a
syllabification word; validation does not copy each phone into an
intermediate model. Unknown codes remain available for the independent rule
1.2 check. Reconstruction compares the admitted characters directly with D2
source text. A successful comparison produces no reconstruction string; only
a failed comparison grants a mismatch view that streams its spelling into the
diagnostic.

```mermaid
flowchart TB
    body["Tier body"] --> tokens["phon_tokens<br/>borrowed PhonToken proofs"]
    tokens --> word["SylWordText<br/>one nonempty token"]
    word --> lexer["SylWordRef<br/>one complete grammar admission,<br/>borrowed typed tokens"]
    lexer --> comparison{{"Compare with admitted D2 source"}}
    comparison -->|"Equal"| matched["No reconstruction string"]
    comparison -->|"Different"| mismatch["Mismatch view formats the diagnostic"]
```

D2 comparison text borrows unchanged words, pauses and one-part groups from
the admitted source. Only a multi-part group allocates its joined text; D3
phone slices and D4 timed-element slices remain source-borrowed.

Admitted source words own the D2/D3/D4 projections; source-bound D5 slots carry
those projections and their positions, each in its own tier's index space,
into reconstruction. The
interval model retains each phone and bullet instead of collapsing timing to
an utterance-level span.

#### Specification and conformance evidence

The normative source is
[Phon CHAT tiers 1.0 draft at commit `c9fc896612fe251e4b147e32e1a8c97904335f83`](https://github.com/speechmetrics/phon-chat-tiers/blob/c9fc896612fe251e4b147e32e1a8c97904335f83/spec/phon-chat-tiers.md).
Refer to its [ordered admission rules](https://github.com/speechmetrics/phon-chat-tiers/blob/c9fc896612fe251e4b147e32e1a8c97904335f83/spec/phon-chat-tiers.md#rule-numbers-and-statuses)
and [D1 to D8 definitions](https://github.com/speechmetrics/phon-chat-tiers/blob/c9fc896612fe251e4b147e32e1a8c97904335f83/spec/phon-chat-tiers.md#definitions)
when changing these types. Moving upstream `main` is useful for following
development, but cannot silently replace the implemented rule version.

Chatter's authored reference corpus and error specifications own the
executable evidence for these rules. A violation witness for each numbered
rule exercises both parsers and the shared validation path. Additional authored
cases pin recovery, priority, wire preservation and clean reconstruction.
An independent checker comparison records its executable identity, input hash
and specification revision separately from these tests. See the
[checker comparison guidance](../chat-format/phon-tiers.md#comparing-with-phons-checker).

### Parse-health gating

Alignment diagnostics honor `ParseHealth` metadata. If a dependent
tier's domain is parse-tainted, mismatch errors for that domain pair
are suppressed. Main-tier taint blocks all main→dependent alignments.
Dependent-tier taint blocks relationships that depend on that tier: for example,
MOR taint blocks both main↔MOR and MOR↔GRA. Which domain a damaged tier
taints is one table in the model (`StandardDependentTierKind::health_tier`),
read by both parser backends; a tier no relationship reads, such as `%com`
or a custom `%x` tier, has none and blocks nothing. Phon tier-to-tier relationships
have one gate, `can_bind_phon_companion(PhonTierKind)`: the companion and
every source tier its kind reads must be clean
(`PhonTierKind::binding_health_tiers` lists them). The shared
`PhonAdmission` above asks the same question once per companion, in the form
that also names the recovered tiers, before creating count or source
bindings.

`ParseHealthState::Unknown`, including after JSON import, cannot authorize any
alignment. Adding one tier's taint or all dependent-tier taint preserves
`Unknown`: evidence of damage cannot establish that the remaining tiers were
parsed cleanly. Tainting an already parser-backed state only withdraws trust;
it never enables an alignment that was previously unavailable.

File-level checks and derived metadata share the unknown-provenance warning
owner and direct callers to parser-backed validation. Do not stamp reconstructed
or JSON-loaded content as parser-clean merely to suppress that warning. Only a
parse can finish an utterance as parsed (`ParseFunnel::finish_utterance`,
whose proof only a whole-file parse's sink makes); it is not a shortcut for
model assembly.

Explicit [checked construction](chat-model/chat-model.md#constructing-rather-than-parsing)
is a separate admission path for assembled typed documents. Its `Constructed`
state permits alignment checking but does not claim parser provenance or source
span authority. Adding recovery taint withdraws construction admission entirely;
it must never turn construction into partially clean parser evidence.

The canonical provenance workflow checks single-tier, dependent-only and
whole-utterance trust withdrawal against parsed spec/reference models. Broad
recovery must discard cached pairs and WOR timings, retain the semantic content
and tier presence, and produce stable diagnostics on repeated recomputation.
Dependent-only recovery leaves main-tier provenance clean; whole-utterance
recovery warns about both damaged alignment sides. These are public API recovery
transitions, not claims that the clean seed files contain those parse errors.

`compute_alignments()` clears the previous alignment diagnostics and builds a
new `AlignmentSet` before replacing the utterance's stored metadata. A blocked
structural relationship retains a warning result rather than a fabricated
match; blocked WOR timing leaves no sidecar. Callers must inspect provenance
and diagnostics, not interpret a present metadata object as successful alignment.

### Authored roles and word slots

Alignment decides which spelling evidence a word needs from its authored
category and target tier. An excluded role leaves the cleaned projection
unevaluated. The selected candidate carries that same word into its
remaining check.

| Authored role | `%mor` | `%pho` and `%sin` | `%wor` |
|---|---|---|---|
| Unprefixed | Lexical projection | Nonempty projection | Lexical projection with full written timing shape excluded |
| Omission, including CA | Excluded | Excluded | Excluded |
| Filler | Excluded | Nonempty projection | Lexical projection |
| Nonword or phonological fragment | Excluded | Nonempty projection | Excluded |

Every accepted projection in the table supplies nonempty text. The lexical
rule excludes the full markers `xxx`, `yyy`, and `www`, including miscased
forms. A shortened marker keeps its exact spelling and remains lexical for
this rule. An unprefixed phonetic body and a composite word can project to
the same marker without acquiring an authored prefix.

Replacement selection has its own source boundary. MOR assesses each
correction under the ordinary gate. PHO and SIN select the unprefixed spoken
original by role, even when that original has an empty cleaned projection.

## Word Extraction

`extract_words()` (in `crates/talkbank-transform/src/extract.rs`) uses
the content walker to pull words from the AST in domain-specific order,
over a `PositionalDomain` (`%wor` words are the projection's).
Returns `Vec<ExtractedUtterance>`; each entry carries its speaker, utterance
index, and ordered `words`. Each `ExtractedWord` carries cleaned `text`,
`raw_text`, `utterance_word_index`, and `form_type`. Its governing language
mark is private: use `language_kind()` or `resolve_language()` so resolution
retains the position captured from the source during traversal. Tag-marker
separators (`,` `„` `‡`) are included as words in Mor because they have
`%mor` items (`cm|cm`, `end|end`, `beg|beg`).

Canonical replacement/retrace references verify the extracted sequences in
all three domains. Mor uses replacement words and omits retraced material;
Pho/Sin use the eligible spoken originals, including retraced words. Ordinary
explanatory annotations do not create extra extracted words. Extraction is
read-only and must preserve the original CHAT serialization.

`count_utterance_content` counts exactly the items this extraction emits,
using the same `visit_extractable` owner with a counting sink. It is not an
alias for `count_tier_positions`: extraction emits eligible words and Mor
tag separators, not atomic groups, pauses or actions. Sharing the
`PositionalDomain` selector does not make these output index spaces identical.

### Run-partitioned `%mor` extraction

`collect_mor_runs(content)` and `extract_mor_runs(chat_file)` return the same
`%mor` words partitioned into runs (`MorRuns`, a sequence of non-empty
`MorRun`s). A run is a maximal stretch of plain counting `%mor` words in one
container with nothing else between them, which a tokenizer may re-split as
one piece of text. Each annotated counting word, each counting replacement
word and each tag-marker separator is a run of its own. Retraces, words
`%mor` does not count (`xxx`, fragments, fillers), pauses, events, actions,
markers, excluded scopes and container edges end a run.

The rule that reconciles groups with single words is that a run never crosses
a scope edge, and a scoped annotation on one word opens a scope of that one
word. So `a <b c> [!] d .` has runs `a`, `b c`, `d`, while `a b [!] c .` has
`a`, `b`, `c`.

The model's `walk_words_bounded` is the descent `walk_words_scoped` runs, with a
`BoundedWordStep::Boundary` at every scope edge and wherever a non-leaf item
or excluded content stood; `walk_words_scoped` is that walk with the
boundaries dropped. Each ordinary word and MOR correction enters through
`TierWord::admit`, which binds nonempty text to its producing word. PHO and
SIN replacement originals carry `SpokenOriginal`, which can yield empty
cleaned text from recovery. These two choices travel with their enclosing
language scope into extraction's joining or standalone steps.

Counting consumes the steps without allocating output strings. The flat
collector and run builder both use `push_extracted` to own the selected
spelling and assign its index. A reference-corpus test checks their flat
word sequences and the independent alignment counts utterance by utterance.

```mermaid
flowchart TD
    Walk[Scoped word leaves and boundaries] --> Ordinary[Ordinary word or MOR correction]
    Walk --> Replacement[PHO or SIN replacement]
    Walk --> Other[Tag separator or run break]
    Ordinary -->|Admit word and text| TierWord[TierWord with borrowed projection]
    Replacement -->|Select by role| Original[SpokenOriginal with replacement source]
    TierWord --> Step[Extraction step with governing scope]
    Original --> Step
    Other --> Step
    Step --> Count[Count selected items]
    Step --> Output[Own the selected spelling once]
    Output --> Flat[Flat word sequence]
    Output --> Runs[Nonempty MOR runs]
```

## Overlap Marker Iteration

CA overlap markers (⌈⌉⌊⌋) appear at three content levels,
`UtteranceContent` (top-level), `BracketedItem` (inside groups), and
`WordContent` (intra-word, `butt⌈er⌉`). One API in
`talkbank-model/src/alignment/helpers/overlap.rs`, on the shared
`walk_content` at the `%wor` domain, with `TierWord::admit` controlling word
counter increments. That additional membership check keeps positions on the
`%wor` projection's scale; the walker alone does not count eligible words.

### `extract_overlap_info`, region-based

The marker stream owns pairing state: opening boundaries, available closing
boundaries, and consumed closing boundaries are distinct variants. Pairing
consumes only a later closing boundary of the same kind and index; there is no
parallel bitmap whose state can drift from the markers. Unmatched openings and
closings remain explicit in the result. Opening regions retain source order,
followed by orphaned closing regions in source order. This is positional
analysis, not a validity claim or an observed acoustic onset time.

Pairs markers by (kind, index) into `OverlapRegion` structs. Each
region represents a matched ⌈...⌉ or ⌊...⌋ pair. Index-aware:
`⌈2...⌉2` forms a separate region from `⌈...⌉`. Mismatched indices
leave markers unpaired. Onset-only ⌈ (without ⌉) is a legitimate CA
convention, region has `end_at_word = None`,
`is_well_paired() = false`, but `top_onset_fraction()` still works.

### Cross-utterance, the overlap relation

Whole-file pairing is `FileOverlaps` in `talkbank_model::model::overlaps`,
built once by `FileOverlaps::of`: side-typed openings, 1:N settled sets,
preference-only proposals, unresolved openings with closed reasons, and
per-speaker region closing. See [Overlap Pairing](overlap-pairing.md) for the
type graph and the matching rule. `extract_overlap_info` above remains the
within-utterance positional view for onset estimation; it does not pair
across utterances.

`corpus/reference/ca/overlap-siblings.cha` covers same-index siblings on one
line, a later top reusing the index, mixed timed and untimed respondents and
an interleaved comment; a contract test builds its relation under both parser
backends and requires them to agree.

### Overlap validation

| Code | Level | Check |
|---|---|---|
| E347 | Cross-utterance | Indexed opening the relation leaves unresolved (error) |
| W347 | Cross-utterance | Unindexed opening the relation leaves unresolved (warning) |
| E348 | Cross-utterance | Overlap end that closes no region of its speaker (error) |
| E373 | Parse | Invalid overlap index values (must be 2-9); the model's `OverlapIndex` admits no other, so the parser reports it |

Onset-only marking is legal and reports nothing. E704 is the timed
self-overlap check and no longer reads overlap markers.

`chatter inspect overlaps <path>` is exploratory. It prints TSV rows only
for files whose models contain overlaps. Each input must parse without
error (`ErrorFreeChatFile`): the audit stops at the first file with parse
errors, naming it, rather than count what a recovered model holds. It does
not validate, so the report cannot certify input validity. Its counts and
its `--database` records come from the overlap relation; see
[Overlap Pairing](overlap-pairing.md#chatter-inspect-overlaps).
Its temporal heuristic compares bullet starts against the top interval with
a two-second tolerance; that is not acoustic validation.

The legacy `--database <path.jsonl>` option writes a JSON-lines report, not a
transactional database or resumable ledger. Input discovery and parser setup
precede output creation. The destination must be new: existing paths, including
input aliases and symlinks, are refused atomically rather than overwritten.
Read, record-write and final-flush failures exit unsuccessfully without the
“written” completion message. A newly created partial report is retained for
inspection, not deleted or treated as complete. Successful flushing confirms
I/O completion, not crash durability, CHAT validity or acoustic accuracy.

## Coordinated `%mor` / `%gra` replacement

`MorTier::splice_range_coordinated` (and the single-item
`splice_coordinated`) replace a contiguous range of `%mor` items and the
matching `%gra` relations in one atomic edit. A downstream code-switching
workflow can use it per language span: reparsed items replace the primary
analysis, and replacement can change chunk counts (`it's` becomes `it~'s`).
This API does not itself choose the language span or run a tagger.

The replacement is a `SplicedBlock`, built by `SplicedBlock::new(mors,
relations)` from the items and one relation per chunk in block-relative form.
Building it is the only route to a block, and it parses the relations once:
head `0` becomes the span root and every other head a `BlockChunk` (the
block's own 1-based numbering, a different space from the host's
`SemanticWordIndex1`). A block is a tree with exactly one root; a count
mismatch, a relation out of chunk order, a head outside the block, no root or
two, or a cycle is a `SplicedBlockError`, so the splice never sees one.
`SplicedBlock::root_chunk()` returns that admitted root as a `BlockChunk`.
Callers can use it for an explicit host redirect without inspecting or
validating the block's relations again. The root and relations are immutable
after admission.

The requested item range admits a first item and the remaining slice. Its
first item supplies a lexical chunk, so counting the replaced span produces
a nonzero cardinality directly. Each host relation must carry its own chunk as
its index (relation `k` of the tier, from 1, has index `k`), because every
head is read as a chunk number; a host numbered otherwise is refused
(`HostIndexOutOfOrder`). Inside the splice, the numberings it moves between
are separate private types (`host_chunks.rs` beside the splice): a host chunk
before the splice (`PreChunk`), after it (`PostChunk`), a block chunk
(`BlockChunk`), and a chunk or item of the replaced range. `Geometry::locate`
sorts a pre-splice chunk into kept or replaced, and `Geometry::translate`,
which takes only a kept chunk, is the one route from the pre-splice numbering
to the post-splice one; `Geometry::place` is the one route from a block chunk.
`HostWindow` retains the admitted MOR items and splits the numbered GRA
relations at the replacement boundaries. It takes the first and last chunk
from the actual replacement slice and carries the before and after slices
into root search and result assembly. `MatchedRedirects` admits the proposed item
targets against this window and the donor block. Resolving them visits every
admitted old item and sizes the redirect table from the same window.
The finished splice derives its write range from the retained items.
Raw wire indices are produced when preparing result relations.
Preparation reads the tiers through shared reborrows. A
`CoordinatedSplicePlan` owns the exclusive borrows of those two
destinations and the complete replacement. Callers that need a check
before writing use `MorTier::prepare_range_coordinated` and read
`proposed_relations()`. They can also inspect `original_relations()`
for a refusal report. `commit(self)` writes the exact prepared edit.
Dropping the plan leaves both tiers unchanged. The immediate splice
uses the same prepare and commit path.

`prepare_range_coordinated_with_root_fallback` lets the caller choose
one alternate `SpanRoot` on a typed `RootPlacementRefusal`. The root
check runs against the admitted host window while the original block
and redirects are still intact. Both root choices use the same window.
The prepared result records `SpliceAttachment::Requested` or
`SpliceAttachment::Fallback` with the first refusal. A caller can keep
its own attachment policy and check the proposed GRA before publishing.

```mermaid
flowchart TD
    request["Requested MOR item range"] --> items["Admit nonempty ReplacementItems"]
    host["Host GRA relations"] --> numbered["Check dense host numbering"]
    items --> partition{"Split GRA at the replacement bounds"}
    numbered --> partition
    partition -->|"Host too short"| unchanged["Return the exact refusal"]
    partition -->|"Fits"| window["HostWindow owns the split and its endpoints"]
    window --> attachment{"Place the requested root"}
    attachment -->|"Root refused"| fallback{"Caller offers an alternate?"}
    fallback -->|"Yes"| alternate{"Place alternate in the same window"}
    fallback -->|"Decline"| unchanged
    alternate -->|"Refused"| unchanged
    alternate -->|"Placed"| redirects["Match the proposed targets to the admitted items"]
    attachment -->|"Placed"| redirects
    donor["Admitted SplicedBlock"] --> redirects
    targets["Proposed host redirects"] --> redirects
    redirects --> prepare["Resolve every replaced chunk and assemble relations"]
    prepare -->|"Refused"| unchanged
    prepare -->|"Complete"| plan["CoordinatedSplicePlan borrows both destinations"]
    plan --> view["Inspect original and proposed relations"]
    view -->|"Commit"| write["Write MOR and GRA"]
    plan -->|"Commit immediately"| write
    view -->|"Drop"| retained["Keep both tiers unchanged"]
```

Four kinds of `%gra` head are rewritten, each by its own rule:

- A head inside the block becomes the block chunk placed after the host
  chunks before the range.
- The span root attaches where the caller's `SpanRoot` says:
  `UtteranceRoot` (head `0`, relation `ROOT`), or `HostChunk { chunk,
  relation }`, a host chunk named by its index BEFORE the splice, which the
  splice translates like any host head (shifted when it lies after the
  range), with the relation the span root takes under it. That relation is
  an `AttachmentRelation`, which refuses a root label, so `ROOT` under a host
  head cannot be written. `SpanRoot::from_gra_head(head, relation)` reads the
  anchor off a host relation's `GraHeadRef`.
- A host head past the replaced range shifts by `new_chunks - old_chunks`.
- A host head INTO the replaced range depended on a word, so it must land on
  the chunk of the block that stands for that word. Only the caller knows how
  old items correspond to new ones, so it states that as a `HostRedirects`
  value, and the splice validates the statement against the admitted host
  range and the block before it changes anything.

```mermaid
flowchart TD
    plan["HostRedirects"] --> by{"ByItem or PerItem?"}
    by -->|"ByItem (equal item counts)"| counterpart["Stream one counterpart per item"]
    by -->|"PerItem(targets)"| each{"targets[k]"}
    each -->|"Chunk(c)"| stated["every old chunk of item k -> block chunk c"]
    each -->|Counterpart| counterpart
    counterpart --> shape{"old item k and block item k<br/>have the same chunk count?"}
    shape -->|yes| chunkwise["old chunk j -> new chunk j"]
    shape -->|no| head{"One head outside the counterpart's chunk interval?"}
    head -->|yes| headchunk["every old chunk -> that head chunk"]
    head -->|no| ambiguous["no target: refused if a host<br/>relation depends on item k"]
```

`HostRedirects::ByItem` refuses unequal item counts
(`RedirectItemCountsDiffer`). `PerItem` with the wrong number of targets, a
`Chunk` target outside the block, or a `Counterpart` for an item the block
does not have is refused (`RedirectCountMismatch`, `RedirectOutOfBlock`,
`NoCounterpart`). A dependent of an item with no unique head chunk is refused
(`NoUniqueHeadChunk`), but only when such a dependent exists. The validated
form, one target per replaced old chunk, is private to the splice and built
from the admitted host, so it cannot be validated against one range and
applied to another. The counterpart's contiguous chunk range answers head
membership in constant time, so each relation of a changed counterpart is
visited at most once for this decision.

### What the splice guarantees

Host admission checks relation numbering, not complete host validity. Existing
out-of-range heads or cycles outside the affected dependency chain are not
repaired by the splice. Retain the valid-host precondition below and validate
the transformed document before publication; successful splicing alone is not
whole-document acceptance.

The splice adds no cycle and no second root: if the host `%gra` was a tree,
the result is a tree. The block is a one-rooted tree by construction; the
span root attaches to the utterance's root only when no host relation outside
the replaced range is already a root (`UtteranceRootTaken`), and to a host
chunk only when that chunk lies outside the range (`SpanRootInReplacedRange`),
within the host (`SpanRootOutOfHost`), and its own chain of heads does not
reach the range (`SpanRootDependsOnSpan`: with `x@s y@s z .` and `z -> x`,
the span `x y` cannot hang under `z`). Every refusal leaves both tiers
unchanged. The method's rustdoc carries a worked L2 example: in `dont@s:eng
mal geh .`, the span `dont` becomes `do~n't`, `mal` (a dependent of `dont`)
moves to the span root `do`, and the span root keeps depending on `geh`,
chunk 3 before the splice and 4 after it.

## Design Principles

1. **No string hacking.** All alignment operates on typed AST
   structures (`Word`, `MorTier`, `AlignmentPair`), never on serialized
   CHAT text.
2. **Domain-aware from the start.** `TierDomain` gates traversal at the
   walker level. Downstream code never re-implements retrace / group
   skipping logic.
3. **Deterministic over approximate.** Tier alignment and word
   extraction use deterministic, positional algorithms over the typed
   AST.
4. **Typed index spaces.** Structural pair aliases carry source and target
   index types rather than cloned payloads. Preserve those types through
   consumers; raw integer compatibility does not establish correspondence.
5. **Exhaustive policy review.** Prefer exhaustive matches when every content
   variant needs a policy. A wildcard compiles when a variant is added, so
   compiler success alone cannot prove all consumers were reviewed.
6. **Shared traversal.** Reuse the owning walker and membership policy rather
   than maintaining a second traversal whose domain rules can drift.

## Downstream Consumers

| Consumer | Crate | Usage |
|---|---|---|
| Validation | `talkbank-model` | Cross-tier checks (including E714/E715 and E725 to E727), and overlap rules E347, W347 and E348 from the file's overlap relation |
| LSP hover | `talkbank-lsp` | Show aligned tier items for word under cursor |
| Word extraction | `talkbank-transform` | NLP-ready words from utterances |
| Overlap audit | `chatter` | `chatter inspect overlaps` |
| `%wor` generation | `talkbank-model` | Build `%wor` tier from main tier |
