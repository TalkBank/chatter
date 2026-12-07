# Admitted Timing and the Indexed Source Parse

**Status:** Current
**Last modified:** {{git-dates:page}}

A transcript's media bullets and source positions are facts Chatter proves
once, while it parses and validates a file. Consumers that work on an
error-free file (a transcript merger, a forced aligner, a corpus converter)
used to prove them again: every one re-checked that a bullet's start lies
before its end, clamped a duration with `saturating_sub` in case it did
not, and re-walked the model to find where each line, retrace and freecode
sits in the source, unwrapping a location that is optional in the general
model. This chapter describes the two type changes that carry those proofs
to the consumer instead.

1. A bullet as written and an admitted interval are different types:
   [`WrittenTiming`] and [`MediaTiming`].
2. A source parse that recorded no recovery can be indexed once into
   [`IndexedSourceChat`], a view borrowing the source bytes and the
   error-free model that promises a non-optional span for exactly five
   kinds of construct, each beside its model node, whether or not the
   parse has been validated.

Neither type change alters which files are valid. One validity change was
made beside them, found while writing the index: E362 now also refuses an
internal main-tier bullet that is empty or backward (see
[below](#what-validation-proves-and-the-index-re-admits)).

## Written timing and admitted timing

A bullet in a file is an observation: two unsigned millisecond offsets
between U+0015 delimiters. Nothing about parsing makes them ordered. `60_5`
and `5_5` parse, and validation reports them (E362 for a main-tier bullet,
terminal or internal, or a `%wor` word, E742 for a `%phoint` phone). The model
must hold such a value faithfully, so the writer can write what was read
and validation can say what is wrong with it.

An interval a consumer computes with is a different thing: a span of media
time with positive length. Until this change both meanings were one public
struct, `MediaTiming { pub start_ms, pub end_ms }`, with a `Default` of
`0_0`. Any caller could build an inverted one, and the type said nothing
about whether the value in hand had ever been checked.

```mermaid
flowchart LR
    src["bullet bytes"] -->|parse| W["WrittenTiming\nany order"]
    W -->|"try_admit()"| M["MediaTiming\nstart < end"]
    W -->|"try_admit()"| E["NonPositiveTiming\nEmpty | Backward"]
    M -->|"written()"| W
    M -->|"overlaps(), duration_ms()"| C["consumer arithmetic\nno re-check, no clamp"]
```

| Type | Meaning | Construction | Fields |
| --- | --- | --- | --- |
| `WrittenTiming` | the two offsets as written, any order | `WrittenTiming::new`, the parsers | public `start_ms`, `end_ms` |
| `MediaTiming` | an interval of positive length | `MediaTiming::try_new`, `WrittenTiming::try_admit` | private; `start_ms()`, `end_ms()` |
| `NonPositiveTiming` | why a written pair is not an interval | returned by the two admissions | `Empty { at_ms }`, `Backward { start_ms, end_ms }` |

`WrittenTiming` keeps public fields on purpose: every pair of offsets is a
legitimate observation, so a constructor that checked nothing would only
hide that. It has no `Default`, since `0_0` is a value a reader would take
for a real bullet. `MediaTiming` has no `Default` either, and its only
constructors check `start < end`, so its accessors need no `Option` and
`duration_ms()` returns a `NonZeroU64` by subtraction that cannot underflow.
The way back, `MediaTiming::written()`, is total: an admitted interval is
always writable. `hull()` (the smallest interval covering two) is total for
the same reason.

Validation's own interval checks (E362 for a main-tier bullet, terminal or
internal, and a `%wor` word, E742 for a `%phoint` phone) call
`WrittenTiming::try_admit`, so "valid" and "admits as a `MediaTiming`" are
one rule, not two comparisons that happen to agree.

The two states a bullet can be in that an interval cannot, empty and
backward, exist only as `NonPositiveTiming`, on the written side. They are
the reason an admission fails, never a state of the admitted value.

`MediaTiming::overlaps` treats intervals as half-open, `[start, end)`: two
intervals overlap when each starts before the other ends, so touching
intervals (`0_500` then `500_900`) do not.

### Which type each holder takes

The rule for the census: a value is a `MediaTiming` only where something has
proved it positive at that point; everywhere else it is the written
observation. Validation itself reads written values (it is what reports
them), so most holders inside the model are written.

| Holder | Type | Why |
| --- | --- | --- |
| `Bullet::timing` (main-tier terminal and internal, `%wor` words, `%phoint` phones) | `WrittenTiming` | what the file says; validation judges it |
| `BulletContentBullet` (bullets inside text tiers) | `WrittenTiming` | same |
| `SelectedMedia<_>` in speaker timing findings, the E362/E701/E704 predicates in `validation::temporal` | `WrittenTiming` | the rules run over every parsed bullet, valid or not |
| `%phoint` interval rules (`RecordInterval`, the observed extent) | `WrittenTiming` | E742 and E743 are reported on them |
| CA overlap index (`utterance_timing`) and `chatter debug overlap` | `WrittenTiming` | built over any parse, recovered ones included |
| Transcript merge edits and their records (`TerminalEdit::Replace`, `TerminalBulletOutcome::Replaced`, `BulletEdit::assembled`) | `WrittenTiming` | a draft holds the timing it will hand to its own validation |
| Transcript merge source positions (`SourcePosition::Timed`) and their anchors (`TimedAnchor`) | `MediaTiming` | `ErrorFreeUtterance::terminal_timing` admits the written interval before copying the row. A non-positive interval yields `MergeError::NonPositiveTiming`. The anchor of an untimed run holds the whole interval. |
| The gem-exterior policy and its receipt (`GemExteriorPlacement`) | `MediaTiming` | the policy admits the reference rows it reads (a row that does not admit is `MergeError::NonPositiveTiming`, never "untimed") and keeps their hull; a placement's two intervals are private `MediaTiming`s that only the policy sets, so none is backward or contradicts its `exterior()` |
| A joined retrace's bullet (`join_retrace`) | `MediaTiming`, written back | the two bullets are admitted and the union is their `hull()`, never backward; a pair whose bullets do not both admit is not joined |
| Rediarization's bullet ownership (`TrackOwnership::of`) | `MediaTiming` | the caller admits the bullet once; an empty or backward one is `FlagReason::NonPositiveBullet`, not "no overlapping turn" |
| `OverlapMarkerInfo::estimate_onset_ms` | `MediaTiming` | interpolation needs a positive duration; the clamp is gone |
| Rediarization's union of held time (the private `NonEmptyTimeSpanMs`) | `MediaTiming` | it was a second copy of this type |
| Bullets of an `IndexedSourceChat` | `MediaTiming` | admitted once, when the index is built |

A diarizer's turn (`rediarize::TimeSpanMs`) stays its own type: an input
turn may be empty, which an interval may not. An admitted interval converts
to one totally (`From<MediaTiming>`).

The gem policy's placement rule is a closed "strictly before or strictly
after" comparison on the interval endpoints: a donor that ends exactly where
the gem starts, or starts exactly where it ends, is neither. That is not
`MediaTiming::overlaps`, which is half-open and calls touching intervals
disjoint; switching to it would place touching donors outside the gem, a
policy change rather than a type change, so the rule is kept as it was.

## Source bodies for display

The parse owner retains the exact source and its diagnostics. Its
`source_transcript()` lends a sequence of `SourceLine` entries when the
producer built a document. Headers, utterances, unreadable lines and
parser records retain their model order. Each utterance lends its own
main-tier body and ordered dependent-tier entries. The viewer can read
the body and original model entry together without collecting a second
list of source lines or matching repeated speakers back to source.

Each body uses the parser's own range. A successful `SourceText` carries
the borrowed text and range together. An unavailable location or one
outside the source reports an error for that body. The model crate owns
`SourceBoundParse` and its display view, so either backend can use them.
The full index below shares the source range check and adds interval and
construct admission for transforms.

`SourceBoundParse::review_with_policy()` consumes the parse when a viewer
wants semantic findings as well. Intrinsic classification precedes semantic
review. A built parse with ordinary findings can continue to the shared
model review, which uses the producing EOF and supplied transcript name.
The completed result retains the parser batch and the model review's
findings as separate observations. Source slices and alignment rows then
come from the same reviewed model, even when the semantic findings include
errors. Writer admission follows its own path below.

```mermaid
flowchart TD
    source[Source bytes and one producing parse] --> present{Document built?}
    source --> findings[Retained parser diagnostics]
    source --> classify[Consume parse and classify intrinsic findings]
    classify -->|Built and completed| review[Review model with alignment]
    classify -->|Unbuildable or tool fault| reviewRefused[Source review refusal]
    review -->|Completed findings| reviewed[Source and retained model review]
    review -->|Tool fault| reviewRefused
    reviewed --> lines
    present -->|Yes| lines[Ordered source transcript]
    present -->|No| unavailable[Document unavailable]
    lines --> utterance[Source-bound utterance]
    utterance --> slices[Check the range of each requested body]
    slices --> body[Borrowed SourceText]
    slices --> refused[Location error on that entry]
    source --> admitted[Consume the producing attempt for error-free admission]
    admitted --> index[Full source and timing index]
```

## The indexed source parse

`AdmittedSourceChat` already pairs a file's source bytes with the valid
model parsed from those same bytes; its fields are private and only a
parse of those bytes makes one (for Chatter's own parsers; see
[below](#three-standings-one-owner-one-index) for what that does not cover). What it did not carry is where things are. A
model `Location` is `Located(Span)` for a parsed value and `Unlocated` for
a constructed or imported one, so a reader of the general model must handle
`Unlocated` even when it knows the file was parsed.

`index(&self)` walks such a parse once and returns `IndexedSourceChat<'_>`,
a view that borrows it. The walk turns every location it needs into a
`Span`, checks that the span lies inside the source on character
boundaries, admits every parsed main-tier bullet as a `MediaTiming`, and
admits every freecode's code text. The view promises exactly these spans
and no others:

| Construct | Reader | Each entry |
| --- | --- | --- |
| Every line, in document order | `IndexedSourceChat::lines` | `IndexedLine`: `Header(IndexedHeader)` or `Utterance(&IndexedUtterance)`, with `line()` |
| Header line (`@...`) | `IndexedSourceChat::header_lines` | `IndexedHeader`: the `Header`, its `line()` (a `ModelLineIdx`) and its source text |
| Utterance | `IndexedSourceChat::utterances` | `IndexedUtterance`: the `Utterance`, its `line()` and the rows below |
| Main tier, continuation lines included | `IndexedUtterance::main_tier` | the line as both parsers measure it |
| Retrace (`<a b> [/]`, `dog [//]`), nested ones included | `IndexedUtterance::retraces` | `IndexedRetrace`: the `RetraceRef` node, its `ContentNesting`, and the content through the marker with any annotations after it |
| Freecode (`[^ text]`), at any depth | `IndexedUtterance::freecodes` | `IndexedFreecode`: the `Freecode` node, its code text (`code()`, never absent) and the code as written |
| Terminal and internal main-tier bullet | `IndexedUtterance::terminal_bullet`, `internal_bullets` | `TimedBullet`: its source text and its admitted `MediaTiming` |
| First written main-tier bullet | `IndexedUtterance::first_written_media_bullet` | The earliest `TimedBullet` in document order, including nested bullets |
| The bullet that times the utterance | `IndexedUtterance::selected_media` | a `TimedBullet` with its role, `SelectedMedia::Terminal` or `Internal` |

Every span is a `SourceText` (a `Span` and the `&str` it covers) with no
`Option`: absence of a span was refused at the boundary, so no reader has an
arm for it. A `SourceText` is made only where its span is checked, from the
text that check returned, so reading one cannot fail. A freecode's code
text is admitted the same way: the model's `Freecode::text` is an `Option`
because a recovered freecode has none, and the index refuses that case
(`Recovered`) rather than default it, so `IndexedFreecode::code` returns a
`&str`.

### Three standings, one owner, one index

What the index promises is a fact about the parse (it recorded no
recovery, every indexed construct has a span, every main-tier bullet parsed
and is positive), not about validity. Its readers include tools that hold a
file that parses cleanly but is not (yet) valid: a merge tool's inputs,
admitted with their timing requirements deferred, the drafts it assembles
and reads back, and a release reader of parsed files. So the index is
offered at every standing a source-bound parse can have.

There is one owner, `SourceChat<'s, S: Standing>`: the source bytes (a
`Cow<'s, str>`, borrowed until `into_owned`) and a standing `S`, the proof
the parse has reached. `Standing` is sealed (its supertrait is private to
the transform crate), so the three standings below are the only ones, and
each is a proof made by a transition, never a type a caller supplies. The
old names are aliases:

| Alias | Standing `S` | Made by | Standing of the model |
| --- | --- | --- | --- |
| `ErrorFreeSourceChat` | `ErrorFreeChatFile<SourceChatFile>` | `ParsedSourceChat::admit_error_free` | error-free parse (no Error-severity diagnostic, no recovery node), not validated |
| `DeferredTimingSourceChat` | `DeferredTimingChatFile` | `ErrorFreeSourceChat::admit_deferring_timing` | validated, save for the timing requirements it carries as `DeferredTiming` |
| `AdmittedSourceChat` | `ValidChatFile` | `ErrorFreeSourceChat::admit` (what `ParsedSourceChat::admit` runs), or `AdmittedSourceChat::from_preservation` | completely validated |

```mermaid
stateDiagram-v2
    [*] --> Parsed: parse_source_with_parser
    Parsed --> ErrorFree: admit_error_free
    ErrorFree --> Admitted: admit
    ErrorFree --> Deferred: admit_deferring_timing
    ErrorFree --> Indexed: index
    Deferred --> Indexed: index
    Admitted --> Indexed: index
```

What every standing shares is written once on `SourceChat<'_, S>`:
`source()`, `document()` (read through the sealed trait), `index()`,
`into_owned()` and `into_source()`. What only one standing has stays in its
own `impl` block: `warnings`, `admit` and `admit_deferring_timing` on the
error-free parse; `deferred` and `into_deferred` on the deferred one;
`from_preservation` and `into_valid_file` on the valid one. Because
`index()` is one method over one private walk, the three indexes of one
parse are identical by construction (a test also compares them on both
parser backends).

`parse_validated_with_parser` runs the same sequence: it parses with
`parse_source_with_parser`, admits error-free, then aligns and validates
under the caller's rules through the error-free owner's crate-private
`admit_with_rules`, and releases only the `ValidChatFile`. `admit` is
`admit_with_rules` under the default rules; the caller-rules form stays
crate-private because an `AdmittedSourceChat` is unchanged-output
authority, which no caller may reach under a weaker policy.

#### What binds a source to its model, and what does not

The proof of "no recovery" is the error-free parse itself
(`ErrorFreeChatFile<SourceChatFile>`), made only by admitting the parser's
result for those bytes, and carried forward by the consuming transitions.
The owner's fields are private and no constructor takes a source and a
model separately, so no caller can pair them through the owner.

That pairing is exact for Chatter's own parsers, and only for them.
`parse_source_with_parser` accepts any `&impl DocumentParser`, and
`DocumentParser` is an open trait: a caller-written parser can return a
model it built from other bytes, and the owner will hold that model beside
this source. The index then checks only that each span it reads lies inside
the source on character boundaries (`OutsideSource`); a span that fits
but covers the wrong text is not caught. Closing that is the parser-trait
seal in the follow-ups.

The deferred-timing owner is the source-bound counterpart of
`ChatFile::validate_construction_deferring_timing`: it runs the same
deferral (`ErrorFreeChatFile<AlignedChatFile>::validate_deferring_timing`)
over the parse, keeping its parser provenance and its source's end exactly
as complete validation of a parse does. The merge reads it through
`DeferredTimingSourceChat::deferred`, a `DeferredTimingChatFile`.

The view carries no marker of which standing made it. Every guarantee it
offers holds on all three; a consumer that needs validity holds the owner
that proves it.

### Document order

`IndexedSourceChat` stores one sequence, one entry per line of the model in
its order. `lines()` yields it as `IndexedLine` values, and the n-th line is
line n of `ChatFile::lines` (a recovered line is refused, so none is
skipped). Each header and utterance entry also carries that position as a
`ModelLineIdx` (`IndexedHeader::line`, `IndexedUtterance::line`,
`IndexedLine::line`), computed by the walk that builds it, so a reader of
`utterances()` or `header_lines()` knows the model line without counting
and a reader of `lines()` needs no `enumerate`. `header_lines()` and `utterances()` are filtered readings of the
same sequence rather than lists of their own, so no two orderings exist to
disagree. They are plain iterators: an exact length for each would need a
per-kind count kept beside the sequence, a second fact for nothing to
check.

### Every entry holds its own node

The first version of the index was an owning value: a list of spans per
construct, read back by zipping it with a second walk of the document. The
pairing was correct only because both walks happened to visit the same
things in the same order, a fact a comment asserted and nothing checked; a
divergence would have truncated the zip silently. Its first consumer showed
the cost from the other side: given bare freecode spans, it had to zip them
against its own walk to find each freecode's text, re-deriving Chatter's
traversal order, which is exactly how two identical freecodes on one line,
one inside a retrace, get told apart wrongly.

The view borrows the admitted parse instead, so each entry holds the node it
locates and nothing pairs two sequences. No consumer needed the index to
outlive the parse (the consumer holds the `AdmittedSourceChat` and reads
spans), so the owning form, its refusal that handed the parse back, and its
conversion to an owned source were removed rather than kept beside it.

### Retrace nesting

`ContentNesting::TopLevel` records an item of the main tier's own content
list. For retraces this covers both spellings, bare (`RetraceRef::Bare`) and annotated
(`RetraceRef::Annotated`, `<a b> [/] [* p:w]`). An annotated retrace is one
retrace; its inner `Retrace` node is the top-level one and is not listed
twice. `Nested` is a retrace reached by descending into a container: an
angle group, a quotation, a phonological or sign group, or another retrace's
content. The walk decides it from where it met the node (the structural walk
visits each top-level item before what it encloses), so a consumer that reads
only top-level retraces filters on the tag rather than matching content
nodes.

The model's structural walker visits each content node once and supplies
its nesting with the original payload. Retraces, freecodes and internal
bullets share that pass. A retrace refusal stops the walk immediately.
The builder retains the first freecode and internal-bullet refusals
separately, then resolves freecodes before internal bullets before admitting
the terminal bullet. This preserves construct precedence when errors
occur in a different written order.

```mermaid
flowchart TD
    source[Main tier and original source] --> walk[One structural walk with nesting]
    walk --> retraces[Retrace entries]
    walk --> refused[Stop on first retrace refusal]
    walk --> freecodes[Freecode entries or first refusal]
    walk --> internal[Internal bullets and first direct bullet or first refusal]
    retraces --> admission[Resolve freecode and then internal bullet results]
    freecodes --> admission
    internal --> admission
    admission --> terminal[Admit terminal bullet]
    terminal --> index[Indexed utterance with selected media]
```

### Which bullets, and which one times the utterance

`internal_bullets()` lists the bullets directly in the tier's content and
those inside groups, quotations and retraces, in written order. E362 and
the media timing search cover this same set of internal positions.

`first_written_media_bullet()` reads the first internal entry or, when the
list is empty, the terminal entry. `selected_media()` applies utterance
timing priority to the admitted terminal and first direct internal entries.
The authored example with a nested bullet before a direct bullet exercises
both queries on the same tier. Both parsers also exercise a tier with only a
nested bullet, which has a written position and no utterance timing.

### What the index refuses, and why each arm is reachable or not

Every standing returns the same `SourceIndexRefusal`; which arms it can
reach depends on the standing:

| Arm | `ErrorFreeSourceChat` | `DeferredTimingSourceChat`, `AdmittedSourceChat` |
| --- | --- | --- |
| `NonPositiveBullet` | reachable | unreachable |
| `Unlocated`, `OutsideSource` | parser defect | parser defect |
| `Recovered` | admission defect | admission defect |

- `NonPositiveBullet`: a parsed main-tier bullet that is empty or backward.
  Validation reports every such bullet, terminal or internal (E362), and
  deferral defers only E362's document order, E701 and E704, never the
  interval check on one bullet, so only the unvalidated standing reaches it.
- `Unlocated` and `OutsideSource`: a construct the parse produced without a
  location, or with one that does not lie inside the source. Both are
  defects of a parser backend, not facts about the CHAT; they are refused
  rather than assumed away.
- `Recovered`: a line kept from parser recovery (an unreadable line, a
  parser's record), a bullet kept as rejected source, or a freecode with no
  code text. Error-free admission refuses every one of these structurally
  (`first_recovery` walks the main tier for unparsed bullets and codeless
  freecodes as it does for unreadable stretches), whether or not the parser
  reported an error, so no standing reaches the arm: meeting it would be a
  defect of that admission check, as `Unlocated` is of a parser.

Until this change the bullet and the freecode were refused only through the
parser's own Error report (and later by validation, E360 for the bullet),
so a parser that kept one without reporting it reached `Recovered` on the
error-free standing. No verdict changed: every such file was already
refused, by its parse diagnostics or by validation; the refusal now also
comes from the structural check, which a JSON import and an edit share.

`Recovered` was kept, not deleted. The structural check does not make these
states unrepresentable in Rust's types: the model's `Line`, `BulletState`
and `Freecode` keep their recovery variants, so the walk still meets the
arms, and the only alternatives to refusing are a panic or silently
skipping a line or inventing a code. Deleting the arm needs a model type
for an unrecovered document whose lines, bullets and freecodes have no
recovery variants (see the follow-ups).

Every refusal names the line it is about as a `ModelLineIdx`, a position
in `ChatFile::lines` that only the index walk makes.

### What validation proves, and the index re-admits

Validation checks `start < end` (E362) for every main-tier bullet,
terminal and internal, and for a `%wor` word. Until this change an
internal main-tier bullet was not checked: `*MOT: ready •500_100• now .
•600_900•` was valid to Chatter while CLAN CHECK reports error 82 for it.
Writing the index found that false acceptance, and validation now refuses
it, so the `NonPositiveBullet` arm is unreachable for a valid file. The
type split itself changes no verdict; this extension of E362 does. The
index still admits each bullet itself because validation's proof is not
carried on the admitted parse (see the follow-ups).

### One sequence of main-tier bullets

`TierContent::try_for_each_media_bullet` visits a tier's media bullets in
document order, each a `MainTierBullet` (`Internal` or `Terminal`). It
reads internal bullets through `TierContent::try_walk_structure`, which
enters every container, then reads the terminal slot.
E362's main-tier check, the search for the file's first parsed bullet,
`has_unparsed_bullets` and `TierContent::first_written_media_bullet` use
that sequence. The first-written query stops at the first occupied position.
Its `MainTierBullet` retains the written position's parsed or unreadable state.

Error-free admission checks the ending and terminal slot, then uses the
same structural walk to detect unreadable leaves, rejected internal bullets
and codeless freecodes together. Split plans carry the resulting
`ErrorFreeUtterance` through slot projection and child construction.

The source index walks freecodes and internal bullets together. It retains
admitted internal bullets in document order and remembers the first direct
internal bullet during the same walk. It admits the terminal slot once.
Both readers obtain their answer from those retained records. The model and
index share `SelectedMedia::from_ordered_positions`, which works with
written states and admitted values alike. E770 has a
separate requirement to inspect the words and events between bullet
positions, so it walks the content itself.

```mermaid
flowchart TD
    Content["Main-tier content"] --> Walk["Structural walk in written order"]
    Walk --> Clean["Error-free admission checks content leaves"]
    Walk --> BulletQuery["Model bullet queries"]
    TerminalSlot["Terminal slot and ending"] --> Clean
    TerminalSlot --> BulletQuery
    Walk --> Internal["Admit ordered internal bullets"]
    Walk --> Codes["Admit freecode spans and text"]
    Internal --> Direct["Remember first direct internal bullet"]
    Terminal["Admit terminal slot once"] --> First["First written: first internal, then terminal"]
    Internal --> First
    Terminal --> Selected["Utterance timing: terminal, then first direct internal"]
    Direct --> Selected
```

## What was removed

- `MediaTiming`'s public fields and its `Default` (the invisible `0_0`).
- The duplicate positive-interval type in rediarization and its subtraction
  comment; it is `MediaTiming`.
- The `saturating_sub` in `OverlapMarkerInfo::estimate_onset_ms`, and the
  two separate `u64` parameters that could be passed in either order.
- The `saturating_sub` on a diarization turn's length
  (`TimeSpanMs::duration_ms`, whose constructor already refused an inverted
  span).
- The gem-exterior policy's order check on a donor's interval, and a
  receipt test's fabricated `0_0` source position, which can no longer be
  built.
- For consumers of `IndexedSourceChat`: every `Option` on a span, every
  start-before-end re-check and every duration clamp on main-tier bullets,
  the walk that found retraces and freecodes, the zip against their own walk
  to find each one's node, the match on content nodes to tell a top-level
  retrace, and the separate lookup of the timing bullet.
- For consumers of a file that parses cleanly but is not valid: building
  their own index or validating twice to reach one; for freecodes, the
  `Option` on the code text and the `expect` that unwrapped it; for
  document order, a merge of `header_lines()` and `utterances()` by span.
- In the index itself: the second stored list (headers and utterances were
  two vectors; now one document-ordered sequence), the separate walk body
  that only `AdmittedSourceChat` could reach (one builder serves three
  owners), and in `ParsedSourceChat::admit` its own copy of the error-free
  then validated sequence (it is now the two transitions).
- The three owner structs, now one `SourceChat<'s, S>`: three `source()`,
  three `document()` and three `index()` methods became one each, three
  forgery doctests one, and the `&str` versus `Cow` drift between them
  (only the valid owner could be owned) is gone, so `into_owned` and
  `into_source` serve every standing.
- `admit_source`, the private copy of "error-free admission, then align,
  then validate" behind `parse_validated_with_parser`; that function now
  runs the owner's transitions.
- For readers of `utterances()` and `header_lines()`: counting lines to
  learn a model line, and for readers of `lines()`, the `enumerate`.
- In the bullet body corpus test: the per-backend split between a JSON
  refused by recorded recovery and one refused by validation, and the
  hand-built product that only re2c's missing record let through to
  utterance splitting. Both backends are now refused by the one structural
  check.
- In the index's first form: the two `zip`s pairing its span lists with a second
  walk of the document, `RefusedIndex` and its `Box`, both `into_admitted`,
  `into_owned`, the private `SourceIndex`, `AdmittedSpan` and
  `AdmittedBullet` types and the slicing helper whose indexing could panic.
- Four walks of a main tier's bullets (E362's internal arm and terminal arm,
  the media timing search, `has_unparsed_bullets`), now one sequence.
- In the merge: the parallel `previous_end` and `next_end` options and the
  pending section's `previous_start` beside `previous_end`;
  `GemExteriorPlacement`'s public `RangeInclusive` fields, the receipt test
  that built one by hand, and the `.ok()` that turned a non-positive gem row
  into "untimed".
- The backward-capable union in `join_retrace`, the `.ok()` in
  `TrackOwnership::of` that turned a non-positive bullet into "no
  overlapping turn", and the throwaway `Bullet` word attribution built to
  call it.
- The second positivity check in speaker attribution and its unreachable
  `NonPositiveWord` refusal. Attribution now passes the complete `%wor`
  slot's `MediaTiming` directly to `TrackOwnership::of`.
- The donor selection's two temporary utterance lists and its line-sized
  following-bullet table. The synchronized selection walk admits each
  original terminal interval once and carries a classified bracket per run
  of body headers into assembly.

## Follow-ups not taken here

- **Seal the parser traits.** `parse_source_with_parser` takes any
  `DocumentParser`, an open trait, so the source-to-model pairing above is
  exact only for Chatter's parsers. A seal must keep the in-tree
  implementors compiling. Census: `DocumentParser` is implemented by the
  blanket `impl<P: ChatParser> DocumentParser for P` (Tree-sitter and re2c,
  through the public `ParserBackend` and `ChatParser`'s blanket impl, so
  `ParserBackend` needs the same seal), by `ParserDispatch` in
  `talkbank-transform` (`validation_runner/worker.rs`), and by three
  test doubles in that crate: `FaultingParser` (`pipeline/validated.rs`),
  `DiagnosedReparse` and `AlteredReparse` (`validation_runner/roundtrip.rs`).
  So the seal must live where `talkbank-transform` can reach it (a
  crate-visible capability the model crate grants it, as `InCrate` does
  for `AdmittedDocument`), or the doubles move to a parser crate. Medium;
  no validity change.
- **Structural evidence in transform consumers.** Utterance splitting carries
  `ErrorFreeUtterance` through partitioning. Merge source ordering, donor
  selection and gem admission read `ErrorFreeLines`, so their branches deal
  with admitted headers and utterances. Rediarization still reads raw bullet
  slots. Retrace joining accepts editable documents and checks their written
  bullet states before joining.

- **Carry validation's proof instead of re-admitting.** Validation runs
  E362 on every main-tier bullet but records nothing, so the merge's source
  walk, its gem policy, its donor selection, rediarization and this index
  each admit the same bullets
  again, and `MergeError::NonPositiveTiming`,
  `FlagReason::NonPositiveBullet` and the index's `NonPositiveBullet` name a
  case a valid input cannot reach. A per-utterance table of admitted
  intervals on `ValidChatFile`, read by all of them, would remove those
  re-admissions and those variants. Medium; no validity change.
- **An unrecovered document type.** `SourceIndexRefusal::Recovered`
  survives because the model's `Line`, `BulletState` and `Freecode` keep
  recovery variants after error-free admission has ruled them out
  structurally. A model view of an error-free document whose line, bullet
  and code types have no recovery variant would delete that arm, the
  index's three refusal sites and the consumers' unreachable arms above.
  Large; no validity change.
- **One retrace walker.** The index walks retraces with
  `ContentStructure::walk` beside the model's crate-private
  `visit_every_retrace`; a public walker yielding `RetraceRef` would leave
  one owner. A single walk for retraces, freecodes and bullets needs
  `LeafContent` to carry the freecode and bullet payloads.

## Where the code lives

- `crates/talkbank-model/src/model/time.rs`: `WrittenTiming`, `MediaTiming`,
  `NonPositiveTiming`.
- `crates/talkbank-model/src/model/content/tier_content.rs`:
  `MainTierBullet` and `TierContent::try_for_each_media_bullet`.
- `crates/talkbank-model/src/model/file/utterance/accessors.rs`:
  `SelectedMedia::from_ordered_positions`, shared with
  `Utterance::selected_media_position`.
- `crates/talkbank-transform/src/pipeline/indexed.rs`: `IndexedSourceChat`,
  `IndexedLine`, its entries and refusals, and `SourceChat::index`.
- `crates/talkbank-transform/src/pipeline/validated.rs`: `ParsedSourceChat`,
  the owner `SourceChat` with its sealed `Standing` and the three aliases,
  and the transitions.
- `crates/talkbank-transform/src/pipeline/admission.rs`:
  `parse_validated_with_parser` over those transitions, and the shared
  error-free admission step.
- `crates/talkbank-model/src/parser_api/error_free.rs`: `first_recovery`,
  the structural recovery check every error-free owner passed, with
  `MainTier::holds_parser_recovery` for the main tier.
- `crates/talkbank-transform/src/transcript_merge/`: `ordered/source.rs` (the
  source walk and its anchors), `gem_exterior.rs` (the gem policy and
  `GemExteriorPlacement`).

[`WrittenTiming`]: #written-timing-and-admitted-timing
[`MediaTiming`]: #written-timing-and-admitted-timing
[`IndexedSourceChat`]: #the-indexed-source-parse
