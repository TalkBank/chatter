# `%wor` Timing Semantics

**Status:** Current
**Last modified:** {{git-dates:page}}

## Purpose

`%wor` is a timing sidecar over a named subset of main-tier word slots. It is
not an independent lexical transcript and it is not a structural dependent-tier
alignment like `%mor`, `%pho`, or `%sin`.

The main tier owns lexical identity. `%wor` contributes an optional inline
media bullet for each selected position. The visible word printed on `%wor` is
display material and optional corroborating evidence. It can prevent stale
timing reuse, but it never supplies lexical identity.

Main-tier precodes and word language markers determine language assignment.
The timing projection does not copy a main-tier precode into a generated
`%wor` tier. Parsing can retain a precode written on a timing tier for
faithful serialization. Neither slot selection nor timing correspondence
uses that field.

```mermaid
flowchart LR
    utterance["Main tier owns the utterance language"] --> projection["Select timing slots"]
    projection --> generated["Generate display words and per-word timing"]
    written["Written %wor tier"] --> parsed["Retain its parsed words, timing and optional precode"]
    generated --> writer["Serialize the timing tier"]
    parsed --> writer
```

Generation and serialization are different operations. Newly generated `%wor`
words use the named cleaned-text display convention. Serializing an already
parsed tier preserves its typed word structure, including shortening, compounds
and markers, then writes its timing bullet. It must not silently regenerate a
parsed display token from cleaned text. The selective-name and pseudonymizer
source/expected references exercise this distinction through fragment,
round-trip, normalization and downstream transform contracts.

WOR does not carry main-tier scoped error, explanation, replacement or retracing
annotations. The [CHAT manual's word-level diarization section](https://talkbank.org/0info/manuals/CHAT.html#Wor_Tier)
excludes comments and retracing marks from echoed words. Both parsers reject
these annotated tiers as timing models and retain complete original source as
`UnparsedWor` at the file boundary. They must not consume an annotation and then
serialize a plain word in its place. A bare action `0` cannot become an empty
word; omission words such as `0dog` retain their bodies. Word-internal structure remains supported;
this is distinct from generating cleaned display words from a main tier.

### Separator admission

A word timing tier can carry a comma, tag marker, or vocative marker as an
untimed `WorSeparator`. Tree-sitter uses the generated marker alternative.
re2c selects the three corresponding lexer tokens. Both retain the original
location. Main-tier projection admits the same three separators once and
carries the marker and its location through generation. Other main-tier
separators have no timing-tier representation.

```mermaid
flowchart LR
    tree["Tree-sitter marker alternative"] --> typed["WorSeparator with source location"]
    native["re2c comma, tag, or vocative token"] --> typed
    main["Selected main-tier separator"] --> typed
    wire["JSON separator glyph"] --> imported["WorSeparator with unlocated origin"]
    typed --> item["WorItem::Separator"]
    imported --> item
    item --> chat["Write canonical CHAT glyph"]
    item --> json["Write canonical JSON glyph"]
```

The separators occupy their original positions in the item sequence and
contribute no word slots. Both parsers reject a main-tier-only separator
inside `%wor` and retain the original tier in file recovery. JSON import
admits only the three glyphs under the existing `text` key.

### Timing evidence and association

Actual timing presence is a separate typed question from correspondence.
`WorTier::timing_evidence()` returns `Absent` or a `RecordedWorTiming` carrying
the first real word-level bullet. Media validation uses this state directly.
Equal counts with no bullets are not timing evidence, while a real bullet
remains timing evidence even when counts drift. Alignment processing is not
required to observe a bullet already in the typed CHAT model. A `%wor` tier
cannot carry a trailing tier-level bullet: the grammar does not permit that
state, and `WorTier` cannot construct or serialize it.

Each parsed bullet consumes the immediately preceding untimed word. A leading
bullet, a bullet after a separator, or a second bullet cannot be associated
without loss. Tree-sitter's standalone-word lowering carries an `UntimedWord`
into the pending slot; attaching a bullet consumes it, so an already-timed
word cannot enter that slot. Both file parsers retain such a tier as
`UnparsedWor`, with its complete original source, and refuse it as timing
evidence. Numerically
unrepresentable timing also rejects the whole parsed tier; valid sibling timing
remains in the retained source. Fragment APIs requiring `WorTier` reject these
inputs. Untimed words remain supported. Recovery is not a partial timing model.

Complete CHAT admission rejects a word bullet that ends at or before it starts
(E362). Untimed words remain legal partial timing, and there is
no cross-word monotonicity, word-overlap or cross-speaker restriction (see the
leniency policy, Decision 10). A consumer that needs positive intervals, such as
`assess_wor_timing_sequence`, additionally requires every slot to be timed. Each word bullet
carries its own source span, so E362 is located inside its `%wor` tier.

These are word-level rules, not the main-tier timeline rules. See
[Bullet Validation](bullet-validation.md#current-policy-by-timing-surface)
for the global E362 start-order check, per-speaker E701/E704, media linkage,
and the distinction between overlapping words and overlapping utterances.

The adaptive source-bound replacement plan (`WordTimingPlan::PreferRetained`)
first removes tiers with owned lowering failures or located validation errors.
If errors cannot be attributed to a word tier, it removes all remaining word
tiers and records that uncertainty. Removal is not proof that each discarded
tier was independently defective:

```mermaid
flowchart TD
    L[Lower each %wor once] -->|own lowering failed| R1[Removed: OwnLowering]
    L -->|clean| I[Move entry into the document]
    I --> V{Validate the candidate}
    V -->|valid| A[Admit; removed tiers decide the disposition]
    V -->|errors inside word tiers| R2[Remove those tiers: LocatedValidation]
    R2 --> V
    V -->|errors in no word tier| R3[Remove every remaining tier: UnattributedValidation]
    R3 --> V
    V -->|rejected, no word tier left| F[Refuse: a retained fault]
```

A validation diagnostic belongs to a tier when its span lies inside that tier's
source span; the tiers holding an error are removed with every diagnostic
inside them bound to the receipt (`RemovedTier::cause`), and the reduced
document is validated again. Errors located in no word tier remove every word
tier still retained, recorded as unattributed with the shared diagnostics; any
retained fault then still refuses. That fallback is the old remove-all
behaviour: when removal makes such an error go away, it shows only that the
error depended on word tiers, not which one, so the receipt says
"unattributed" rather than naming a cause. If a removed tier carried a recorded word
bullet, the next validation runs in the timing-regeneration phase, so a file
whose only timing was in removed tiers becomes a pending regeneration (E544
obligation), while one that keeps some timing is a complete replacement. A
preservation plan has no exemption of any kind.

### Rejected-model repair ownership

`LoweredAdmission<Plan>` owns the native model, producing source, parser findings
and completed tier plan. During native lowering, each `DeferredWordTier` holds
its entry with its exact CST identity and raw findings. When the plan finishes
the tier's utterance, still inside the parse, it consumes the tier's
`CompletedDiagnostics` admission: an internal finding refuses the whole plan
before retained input errors decide document refusal. A tier with no input
error is placed in its utterance at its source slot before the utterance is
finished; one with an input error, or with no entry, becomes a removal
receipt. Input-error and timing classification run once, there. Consuming
`LoweredPlan::admit_deferred` yields the placed and removed tier maps
(`WordTimingTiers`), or the tool failure.

The first candidate consumes this complete record into
`WordTimingCandidate<State>`. Its common context carries the source, borrowed
transcript name, parser findings and tier maps through every model phase.
`WordTimingInput` holds native input or a completed repair. Consuming validation
moves the same context into an admitted or rejected candidate.

```mermaid
flowchart TD
    raw[Deferred tiers placed as their utterances finish, inside the parse] --> completion[Consume the placed tier maps]
    completion --> failed[Intrinsic tool failure]
    completion --> lowered[LoweredAdmission with placed tiers]
    lowered --> input[Candidate of WordTimingInput]
    input --> check[Consume validation]
    check --> admitted[Admitted candidate]
    check --> rejected[Candidate of ValidationFailure]
    rejected --> plan[Plan against the owned rejection]
    plan --> apply[Apply the plan to its original draft]
    apply --> edited[Completed edit admission]
    edited --> input
    admitted --> finish[Consume source-bound result and receipts]
```

The rejected candidate's `reduce(self)` takes its own failure. The private tier
maps and model cannot be supplied independently at that operation. It first
refuses a retained fault when there are no word tiers left. Intrinsic tool
failure also refuses repair and keeps the failed model record.
`ValidationFailure::into_rejection` returns `RejectedChatFile`, which exposes
read-only inspection and consuming `plan`. The planner sees the original model
and moves the findings into its attribution. `PlannedChatRepair<Plan>` keeps the
plan and original draft together until consuming `apply` completes edit
admission. Its mutable draft borrow cannot escape the callback.

Located attribution holds `NonEmptyVec<FaultyTier>`, so every located repair
removes at least one tier. An unattributed repair removes the remaining tracked
word tiers. Each receipt keeps its actual source tier and the findings that
caused removal. Original byte spans still describe the source/CST association.
Completed edits withdraw stale metadata and use construction-aware validation
for both complete admission and timing regeneration. `ReplacementFailure::Edit`
retains a refused completed draft and its recovery site.

Removal receipts record their required validation phase when each receipt is
inserted. Discarding a recorded word bullet selects regeneration for subsequent
rounds. The owner reads this phase directly, avoiding a scan of all previous
receipts on each validation attempt. Remaining timing can still satisfy complete
admission during that phase. Native bounds and source-span checks establish the
CST-to-model correspondence that the Rust owner alone cannot prove.

Callback errors abort the in-memory planning or application attempt and return
the caller's error. Completed output admission is issued only after application
succeeds and recovery checking completes. Every revalidation follows an actual
model change. Model payloads move through these transitions without an AST copy.

## Current membership policy

The canonical policy is `FilteredLexicalV1`. A typed
`WorMainTierProjection` is its single traversal owner. Both `%wor` generation
and timing binding consume that projection, so a policy edit cannot update one
path and leave the other behind.

| Main-tier content | Current membership |
|---|---|
| Regular word | Included |
| Filler such as `&-um` | Included |
| Retraced regular word | Included |
| Original surface of a replacement | Included when otherwise eligible |
| Phonological fragment such as `&+w` | Excluded |
| Nonword such as `&~gaga` | Excluded |
| `xxx` (unintelligible) | Never a word slot and never offered to an aligner. An optional slot of its own: bound when the sidecar writes `xxx` there, generated only when the main-tier `xxx` carries a time |
| `yyy` (awaiting phonetic coding) | The same as `xxx`: never a word slot, an optional slot of its own, bound when the sidecar writes `yyy` there, generated only when the main-tier `yyy` carries a time |
| `www` (deliberately untranscribed) | The same as `xxx`: never a word slot, an optional slot of its own, bound when the sidecar writes `www` there, generated only when the main-tier `www` carries a time |
| Omission | Excluded |
| Separator or terminator | Excluded |

This policy is explicit because the meaning of one-to-one correspondence
depends on which main-tier items count. A future research policy must receive a
new name and separate evaluation. It must not silently change
`FilteredLexicalV1`.

## Typed binding and correspondence states

Consumers call `bind_wor_timing(main, wor)`. The data state is one of:

- `Missing`: no `%wor` tier exists. This is distinct from a present empty tier.
- `Drifted`: the recorded sidecar could not be placed. The metadata
  distinguishes ordinary count drift from `unplaced_untranscribed`,
  which gives an `ambiguous` or `unmatched` reason.
- `CountMatched`: every recorded word has a unique provisional position. This
  state permits a lexical comparison and exposes no timing slots.

Placement (`alignment/wor/placement.rs`) decides the word count before,
and in precedence over, any marker. When the counts agree, the n-th `%wor` word times the n-th main-tier word, so words are
paired by position and never inside the placement walk. What the walk
places is the optional markers, by *gap*: a marker written after k `%wor`
words can only time a main-tier marker of the same kind standing after k
main-tier words. A run of canonical `xxx`, `yyy` and `www` in one gap binds
in source order when the supply is complete and each written marker is the
kind the main tier has at that position. An omitted run contributes no
slots, and a partially supplied run refuses timing reuse. A matched marker
without a bullet remains untimed.

A count difference takes precedence over a marker that failed to place
(`WorTimingMisfit::WordCount` before `Untranscribed`): a timed fragment or a
missing filler shifts every later slot, so the first marker that collides is
a symptom. Metadata uses the same placement without allocating the pair
list. It reports the word count for both unit inventories when the tier is
placed or only a marker failed (the counts then agree), and the two counts
when they differ. A marker is in no count, so a sidecar that writes the slot
and one that omits it report the same numbers. Refusal leaves the parsed tier
available.

### The untranscribed stretch is its own type

A written `xxx`, `yyy` or `www` is the slot of an untranscribed stretch of
the main tier.
Its interval is the time of that stretch, measured by an aligner or
estimated by one that could not align it. It is not a word, and each phase
keeps it in a type no word API accepts:

| Phase | A word | An `xxx`, `yyy` or `www` stretch |
|---|---|---|
| `%wor` tier model | `WorItem::Word(WorWord)` | `WorItem::Untranscribed(UntranscribedStretch<Box<Word>>)` |
| Tier iteration | `WorTier::words()`, `word_count()` | `WorTier::untranscribed_stretches()` |
| Main-tier membership | `WorSlotMembershipPolicy::admits` | `WorSlotMembershipPolicy::untranscribed_stretch` (`is_untranscribed_stretch` for the yes or no) |
| Corroborated timing | `CorroboratedWorTimings::slots()` | `CorroboratedWorTimings::untranscribed_stretches()` |
| Complete timing | `CompleteWorTimings::slots()`, adjacencies, hull | `CompleteWorTimings::main_stretch_dispositions()` for every marker, or `untranscribed_stretches()` for written markers |

One proof type, `UntranscribedStretch<W>`, says that a word stands for a
stretch, and one function, `UntranscribedStretch::admit`, makes it: the
word's authored body is the canonical `xxx`, `yyy` or `www`. The proof
carries which, as the closed `UntranscribedStatus` (`kind()`), and the
match inside `admit` is the one statement of which kinds have a slot. A
form or language marker or a part-of-speech tag on the marker changes
nothing, so `xxx@s:spa`, `www@b` and `yyy$n` are stretches too. The
main-tier membership policy and the `%wor`
item admission both take their answer from that function, so the two tiers
cannot classify a word differently.

Both parsers, JSON import, `WorTier::from_words` and generation build tier
items through `WorItem::from_word`. No other code can make a `WorWord`, the
payload of `WorItem::Word`, so a consumer matching on `WorItem` meets the
stretch as its own variant and never as a word. The stretch item keeps the
word as written, so a marked `xxx` or `yyy` round-trips through CHAT and JSON
unchanged. A tier's words are changed in place only through
`WorTier::rewrite_words`, which admits each result again.
`WorUntranscribedStretch` carries the borrowed main-tier marker, its
`kind()`, its producing root, its `MainWorStretchIndex` and its optional
recorded interval. The index counts the canonical stretch markers of that
main tier in order, including omissions. Word count, timing completeness,
adjacency and hull concern only the lexical slots.

After unique placement, `CompleteWorTimings::main_stretch_dispositions()`
merges the retained stretch count and the written bindings in one ordered
iterator. `Omitted` carries the marker's stretch index. `Written` carries
the original binding, with an interval if the sidecar supplied a bullet.
For `one xxx two xxx three`, if the sidecar writes only the second marker
in its lexical gap, stretch 0 is omitted and stretch 1 owns that interval.
An inline timing refresh can collect the ordered interval updates during
admission. Once the shared borrow ends, the writer updates the same
destination tier by clearing the first marker's stale bullet and writing
the second marker's time. The writer needs only its mutable traversal.

A written marker binds only a main-tier marker of its own kind. Placement
refuses an unmatched marker or a partial run with ambiguous assignments.
The CHAT tier stays valid.

To record a time for a stretch, set `Word::inline_bullet` on the main-tier
`xxx`, `yyy` or `www`, the same field that times a word, and call
`generate_wor_tier`. The generated tier then carries the bare marker of
that kind and its bullet at that position. A marker with no time generates
nothing, so a file that times none generates the tier it always did.

The authored `wor-optional-runs.cha` reference checks both native parsers
and validating JSON import. Its first turn omits the opening and closing
`xxx` runs but binds the middle one. Its second turn supplies the entire
sequence. Each interval is checked against its producing main-tier position.

```mermaid
flowchart LR
    main["Required words and optional xxx, yyy, www"] --> place{"Place recorded slots"}
    wor["Authored %wor entries"] --> place
    place -->|Unique| pairs["Word pairs retain their main-tier roots"]
    place -->|Unique| stretches["Retain stretch count and written bindings with ordinals"]
    place -->|Drift or unplaced marker| withheld["Withhold timing reuse"]
    pairs --> lexical["Corroborate display spelling"]
    lexical --> timing["Use corroborated word intervals"]
    lexical --> complete["Complete word timing"]
    stretches --> complete
    complete --> dispositions["Yield omitted or written disposition for each stretch"]
```

Consumers pass `CountMatched` to `corroborate_wor_timing`. The next state is:

- `Uncorroborated`: one or more `%wor` display tokens differ from the canonical
  display tokens generated from the current main-tier projection. The state
  exposes exhaustive mismatch diagnostics but no timing slots.
- `Corroborated`: every display token matches the canonical generated token at
  its count-matched position. Only this state exposes positional timing slots.

Each corroborated slot has:

- a borrowed typed main-tier `Word` and its `cleaned_text`, which remain the
  only lexical identity;
- `WorSourceContent`, retaining the producing main tier and that word's
  top-level content position, including the whole root of a nested word;
- the exact corroborating `%wor` `Word`, exposed by `wor_word()` for
  source-bound display-token updates that preserve timing and metadata;
- `Timed(WorRecordedInterval)` when the corresponding `%wor` entry has an
  inline bullet;
- `Unaligned` when the entry exists but has no inline bullet.

This transition detects same-count edits when they change at least one
canonical display token. It cannot establish immutable common origin: repeated
tokens can be exchanged invisibly, and CHAT does not carry a generation
identifier. The state is therefore named `Corroborated`, not `Aligned` or
`Proven`.

Selective transforms must finish corroboration before proposing `%wor`
changes. They derive replacement display text from the selected main-tier
word. The `tiers/wor-drift.cha` reference covers both count drift and
same-count lexical drift. Neither grants a transform permission to pair words.

Sequence assessment builds a complete hull and adjacency evidence while
each interval is positive. The first defect ends that computation, releases
any partial hull and adjacency storage, and becomes the first element of an
ordered, nonempty refusal. Only later defects are collected from the
remaining slots.

## Temporal sequence transition

Lexical corroboration is necessary but not sufficient for algorithms that need
a word-timing hull. A corroborated tier may still contain an untimed slot, a
zero or backwards interval, or adjacent word intervals that overlap.

Consumers call `assess_wor_timing_sequence(corroborated)` for the next checked
transition. It returns one of:

- `Empty`: the sidecar is present and corroborated, but the membership
  policy selected no words. There is no hull.
- `Rejected`: the binding contains one or more `Unaligned` or
  `NonPositiveInterval` issues. The diagnostic state exposes typed slot indices
  and numeric evidence, but no partial hull.
- `Complete`: every selected word has a positive interval. Only this state
  exposes borrowed main words paired with typed recorded intervals, a min/max
  `WorTimingHull`, and every typed adjacency relation.

Each adjacency is `Gap`, `Touching`, `Overlap`, or `BackwardStart`. Overlap and
backwards starts remain visible evidence, but do not erase a hull that is still
mechanically defined by the recorded extrema. An algorithm that requires
common origin, acoustic accuracy, non-overlap, or monotonic starts must state
and enforce that later policy over additional evidence or the relation types.

These alternatives have an order: a start earlier than the previous start is
`BackwardStart`, even if the intervals also overlap. Otherwise the current
start is compared with the previous end to distinguish overlap, touching and
gap. The reported overlap duration is the previous end minus the current
start, not necessarily the intersection length when one interval contains
the other. Consumers needing intersection geometry must check both ends.

The assessment transition is infallible because its control flow makes the
remaining construction failure unrepresentable. An empty binding returns
`Empty`. A nonempty binding assesses the first slot before it can construct a
complete accumulator. A first-slot failure starts a rejected accumulator; a
first complete slot is the required seed for the hull. No caller or internal
branch can construct a nonempty complete sequence without that seed.

`WorSlotIndex`, `WorMediaOffsetMs`, `WorDurationMs`, and `WorTimingHull` have
private constructors. Callers cannot construct these wrappers from arbitrary
integers. Recorded offsets and durations derived by subtraction remain different
types. These copyable numeric values do not, however, carry a source identity:
an index issued for one assessment is not type-branded to that assessment, and
equal coordinates do not establish a common recording. Keep them associated
with their producing result. `WorSourceContent`, described below, separately
retains the actual main-tier borrow and root position.

`CompleteWorTimingSlot::interval()` returns the admitted `MediaTiming`
directly. Speaker attribution passes it to `TrackOwnership::of`. Use
`timing()` to read the recorded offsets. A rejected assessment moves its
ordered `NonEmptyVec<WorTimingSequenceIssue>` into the speaker refusal.

```mermaid
flowchart LR
    bound[Corroborated word timings] --> assess{Assess slot coverage and duration}
    assess -->|No word slots| empty[Empty sequence]
    assess -->|Timing defect| rejected[Nonempty ordered timing issues]
    assess -->|All intervals positive| complete[Complete slots carrying MediaTiming]
    rejected --> refusal[Incomplete word timing refusal]
    complete --> measurement[Measure ownership from admitted intervals]
```

Count-matched pairs and corroborated `wor_word()` still expose borrowed words.
The original bullets alone establish only the offsets recorded in CHAT.

This is deliberately stricter than ordinary CHAT validation. CHAT can retain
legacy or partially aligned data. A timing-consuming algorithm needs an
explicit admission contract and must not infer one from the fact that the
file parsed.

The count types for the main sequence and the physical `%wor` sequence are
different newtypes. Callers cannot swap them accidentally. Constructors for
the proof states and counts are private.

The count-matched state is deliberately named for the fact it actually proves.
It does not claim common origin and it cannot expose timing. The corroborated
state is also deliberately limited: canonical display equality provides useful
evidence against stale reuse, but serialized CHAT carries no immutable
generation identity. Acoustic or common-origin qualification requires later
evidence and a different state.

The binding borrows both typed sequences until correspondence is decided.
Corroboration retains main-tier words as lexical identity and copies the two
recorded media offsets into private-constructor coordinate types. It does not
clone a temporary generated `%wor` tier or reduce structured lexical identity
to a string.

The main-tier projection owns word and separator selection in source order.
Its constructor is private to `MainTier::wor_projection()`. Generation derives
the visible tier from this capability, and binding consumes the same capability
to obtain lexical slots. There is no independent counter or generator whose
agreement must be tested at runtime. Count drift between a parsed legacy tier
and its main tier remains a `Drifted` data state.

The projection also issues `WorSourceContent` for each selected word. Its
private construction binds the root index to the immutable producing main tier;
`source()`, `index()` and `content()` read that association. Locations compare
by producing main-tier identity and position, not semantic equality of copied
models; comparison and debug formatting do not traverse that main tier.
These stronger source comparisons also apply to timing-binding equality.
`main.wor_projection().source_slots()` exposes the borrowed main-tier word,
its root and its zero-based `MainWorSlotIndex` even when `%wor` is absent.
Read the word's byte offsets from `Word::location` when it came from CHAT.
Repeated words inside a retrace share a root but have distinct leaf identities.
The original word of a replacement remains the source, and a compound
occupies one slot. An all-word walk includes excluded leaves such as `xxx`,
so its ordinal can differ from `MainWorSlotIndex`. A consumer can join the
two views by comparing borrowed word identity within the same main tier.
`WorSlotIndex` belongs to the separate recorded timing assessment.

A content rewrite can call `MainTier::clone_with_content` with its owned
`TierContentItems`. The candidate carries the original tier metadata and
recovery evidence without copying the old body. Project the candidate while
deciding what to keep from its dependent tiers, then move that same candidate
into the rewrite. Validate the edited document before publication.

Timing binding carries the same borrowed word and root through count matching,
corroboration and complete timing. Ordinary and speaker splits use the root to
keep each enclosing item intact. Source-slot inspection establishes main-tier
membership only.

```mermaid
flowchart LR
    Edit[Source tier and owned replacement items] -->|clone_with_content| Main[Typed MainTier]
    Main --> Projection[WorMainTierProjection]
    Projection --> Sources[MainWorSlotIndex, borrowed Word and root]
    Projection --> Generated[Derived WorTier]
    Projection --> Binding{Timing binding}
    Parsed[Parsed legacy WorTier] --> Binding
    Binding --> Missing
    Binding --> Drifted
    Binding --> CountMatched[CountMatched, one sequence of pairs with source roots]
    CountMatched --> Correspondence{Canonical token correspondence}
    Correspondence --> Uncorroborated
    Correspondence --> Corroborated[Corroborated, source roots retained]
    Corroborated --> Sequence{Sequence assessment}
    Sequence --> Empty
    Sequence -->|first defect, then remaining defects| Rejected[Rejected, nonempty issues]
    Sequence --> Complete[Complete, source roots retained]
```

## Generation and parsing

For newly generated data, word timings are embedded on typed main-tier words.
`MainTier::generate_wor_tier()` derives the visible sidecar from those words.
It copies main-tier `cleaned_text` for display and copies the inline bullets for
timing.

For parsed legacy CHAT, the main tier and `%wor` are separate AST values. A
consumer must use the binding transition and then lexical corroboration before
recovering timing by position. Different display words produce an
`Uncorroborated` state. They do not replace main-tier lexical identity and do
not make the CHAT file invalid.

## Validation versus evidence admission

CHAT validation preserves a readable `%wor` tier even when a different word
count or an unplaceable `xxx`, `yyy` or `www` prevents timing reuse.
A successful validation therefore cannot authorize a timing operation.
Read the stored sidecar to inspect placement. Use the binding of the exact
tier to obtain positions. A consumer regenerating timing must explicitly
choose replacement if it needs to discard a stale but readable tier.

```mermaid
flowchart TD
    Valid[Validated CHAT with readable %wor] --> Bind{Unique placement?}
    Bind -->|Count or marker mismatch| Drift[Drifted - no paired words]
    Bind -->|Yes| Match{Display words agree?}
    Match -->|No| Refuse[Uncorroborated]
    Match -->|Yes| Use[Check intervals for the operation]
```

Placement compares the counts in `finish`, after the walk, rather than as a
consuming transition into a count-matched state before it: the metadata path
walks the main tier once, and its word count exists only after that walk, so
a count-first transition would cost a second walk per utterance on the
validation path. The walk never pairs a word, so it has no count arm either
way.

Evidence-consuming algorithms have a stricter contract. They must refuse
`Missing`, `Drifted`, or `Uncorroborated` when their operation requires word
timing. They must also decide whether `Unaligned` slots, empty intervals,
nonmonotonic intervals, or timings outside the main bullet are acceptable for
that specific operation. Structural and lexical admission do not prove
acoustic accuracy.

Temporal completeness does not prove acoustic accuracy either. It establishes
only coverage, positive duration, a min/max location hull, and explicit
adjacency geometry. The aligner may still place a perfectly well-formed onset
or offset too early or too late. Model score, boundary origin, human
calibration, and downstream merge outcome belong to a later evidence layer.

## Research boundary

The abandoned goal of timing every spoken main-tier item remains a legitimate
research question. It is not a correction to current semantics until the
membership question has been specified and evaluated. In particular,
fragments, nonwords, untranscribed material, interactional sounds, retraces,
and editorial replacements need explicit rules.

Confidence, acoustic quality, and provenance should remain typed internal
evidence attached to a binding or downstream decision. Chatter must not revive
public `%xalign` clutter as a side effect. A public `%wor` tier remains a
derived view unless TalkBank deliberately adopts a new visible format.

Alternative policies and acoustic qualification should be tested against
immutable evidence artifacts before changing corpus output. The relevant
questions include:

- whether the proposed policy reduces human correction time;
- whether every additional slot can receive defensible acoustic boundaries;
- whether changed timing improves the placement of manual transcripts merged
  onto automatic ones;
- whether confidence and provenance improve decisions without becoming public
  transcript clutter;
- whether a new policy can coexist with legacy `%wor` data without ambiguous
  automatic reinterpretation.

## Release boundary

Consumers must pin a compatible, reviewed Chatter revision and qualify their
own behavior against it. A release-pinned consumer needs a release containing
the required API; a separately authorized immutable development revision is
not a released artifact. A moving checkout is not a reproducible dependency.
Do not reproduce membership or correspondence in a parallel downstream pairing:
use `bind_wor_timing` followed by `corroborate_wor_timing` when those APIs are
available in the selected revision. Regression evidence must show both that a
same-count token edit is refused and that `%wor` text never becomes lexical
authority.

Downstream code that currently derives a main-tier bullet by manually checking
every `%wor` word and taking the minimum and maximum timing should then use the
sequence transition, `WorTimingHull`, and typed adjacency relations. This
removes the repeated loose procedure while preserving the important rule that
one untimed word cannot claim a complete child-utterance span. Compatibility
with a downstream policy must be measured before replacement because the new
API reports overlap and backwards starts instead of silently ignoring them.
