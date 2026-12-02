# Overlap Pairing

**Status:** Current
**Last modified:** {{git-dates:page}}

A CA overlap point (`⌈` `⌉` `⌊` `⌋`, optionally indexed `⌈2`) is a lexical
fact about one marker; [Overlap Marker Binding](overlap-binding.md) covers how
the parser attaches it to the text. Which bottom opening answers which top
opening, and which end closes which region, is a fact about the whole file.
`talkbank_model::model::overlaps::FileOverlaps` is that relation. Validation
(E347, W347, E348) and `chatter inspect overlaps` each use `FileOverlaps::of`
to derive it for the transcript they process.

## The type graph

```mermaid
flowchart TD
    CF["&ChatFile"] -->|"Observe each utterance once"| Seen{"Any overlap point?"}
    Seen -->|"None"| Empty["Empty FileOverlaps"]
    Seen -->|"At least one"| TG["TurnsGrouped: point arenas, event sequence, turn timeline"]
    TG --> Indexed["Numbered openings: one live source turn per index"]
    TG --> Unindexed["Unnumbered openings: bounded turn search"]
    TG --> Ends["Speaker-local bare slot and numbered openings per side"]
    Indexed -->|"Retire a reused index with its observed evidence"| FO["FileOverlaps"]
    Unindexed --> FO
    Ends -->|"Consume an exact match or retain open regions with refusal evidence"| FO
    FO --> T["Top: TopOpening + TopStatus"]
    FO --> B["Bottom: BottomOpening + BottomStatus"]
    FO --> R["Region: Closed(ClosedRegion) or OnsetOnly(OpeningId)"]
    FO --> S["StrayEnd: Closing + EndFault"]
    T --> TS["TopStatus: Settled(OverlapSet) | Proposed(NonEmptyVec ProposedAnswer) | Unresolved(UnresolvedTop)"]
    TS --> OS["OverlapSet: NonEmptyVec SettledAnswer (1:N) + proposed extras"]
    B --> BS["BottomStatus: Settled{TopId, PairingEvidence} | Proposed{TopId, PreferenceRule} | Unresolved(UnresolvedBottom)"]
    BS --> EV["PairingEvidence: Indexed(OverlapIndex) | Rule(StrictRule)"]
    R --> CR["ClosedRegion: Top{TopId, TopEnd} | Bottom{BottomId, BottomEnd}"]
    FO -->|"findings()"| OF["OverlapFinding: UnresolvedIndexed | UnresolvedUnindexed | StrayEnd"]
    OF -->|"check_overlaps"| DG["E347 indexed unresolved (error), W347 unindexed unresolved (warning), E348 stray end (error)"]
    FO -->|"inspect overlaps"| RP["file, start and stray_end records"]
```

`FileOverlaps::openings()` yields every opening with its id and status
(`Opening::Top` or `Opening::Bottom`), tops and bottoms merged in document
order without sorting, since each arena is already in that order. The
unresolved openings validation reports and the unindexed openings a
converter still owes an index are both filters of it. Every opening begins
exactly one region and regions are kept in the order of their openings, so
`region_of` finds an opening's region by binary search.

What each type rules out:

- **Phases.** `TurnsGrouped::collect` observes points and turns of one
  transcript in one pass. The turn timeline starts at the first point and
  borrows each speaker from that transcript. Every retained utterance carries
  its range of top openings and whether it carried a bottom mark. `pair`
  consumes this observation and uses those ranges directly. A file with no
  points builds no turn timeline.
- **Numbered turns.** Each number has one live source turn. A new turn with
  the same number replaces it and records the old turn's unresolved
  evidence. Earlier tops are visited once in point order and answers
  search only the live turn's siblings. Closing a speaker's region is
  independent of this cross-speaker relation.
- **Sides.** `TopOpening` and `BottomOpening` are distinct types in two
  arenas; `TopId` indexes only the first and `BottomId` only the second. A
  bottom answering a bottom, or a top answering a top, has no representation.
  The old matcher kept both in one struct told apart by a runtime kind and
  four `match` guards.
- **1:N.** A settled top holds `NonEmptyVec<SettledAnswer>`; an empty set
  cannot exist, so the old "group with no bottoms" versus "orphaned top"
  split by `is_empty()` is gone.
- **Evidence.** `PairingEvidence` is `Indexed` or `Rule`. A pairing that only
  a preference supports is a proposal (`PreferenceRule`), never evidence: the
  data can contradict it, and only an index settles it.
- **Reasons.** An unresolved opening carries `UnresolvedTop` or
  `UnresolvedBottom`, each variant with the opening the reason rests on (the
  answered top of a repeated bottom, the nearest out-of-reach partner, the
  candidates of an ambiguous one). `UnresolvedReason` is the closed set
  reports and messages name: no partner, repeated, same speaker, out of
  reach, ambiguous.
- **Closings.** Within each side, a speaker has a bare slot and a map from
  explicit indices to live openings. `ClosedRegion` is
  `Top { begin: TopId, end: TopEnd }` or `Bottom { .. }`, so a top region
  closed by a bottom end is unrepresentable; such an end is a `StrayEnd` with
  `EndFault::WrongSide`.

## The matching rule

Bottoms are decided in document order, each against the state the earlier
ones left.

**Numbered openings** stay available regardless of distance. A numbered
bottom considers the latest preceding source turn to use that number. A
**turn** is a maximal run of one speaker's consecutive utterances. The
bottom settles on the first sibling top the speaker has yet to answer in
that turn. A different speaker can answer the same top. Reuse in a later
turn retires the older source turn. If the live top is the bottom speaker's
own, the bottom is unresolved and cannot reach back to a retired turn.

**Unnumbered openings** follow the bounded inference:

1. A bottom looks back at most `OVERLAP_REACH` (30) utterances for tops
   without a number that its speaker has not already answered. Candidates
   from different speakers are grouped by turn.
2. The look-back stops at an earlier turn of its own
   speaker, unless that utterance carries bottom marks (a continuing answer).
   The bottom speaker's own current turn is passed through.
3. A speaker's successive bottoms answer tops in document order: a top before
   the one the speaker last answered is out of reach.
4. The outcome:
   - one candidate turn whose first top this speaker has not answered is
     also the first nobody has: settled, `SoleTurnNextOpen`; one candidate
     turn all of whose tops are answered: settled,
     `FurtherAnswerInSoleTurn` (a further speaker, 1:N);
   - otherwise a preference proposes: `SkipAnsweredTop` (one turn, skip an
     answered top for an open one), `OnlyTurnWithOpenTop`, or
     `FurtherAnswerToNearestTurn`;
   - two or more turns with an open top: unresolved, `Ambiguous`; the
     matching proceeds tentatively with the nearest so later bottoms see the
     state INDENT's sequential matcher would;
   - no candidate: `Repeated` if the speaker already answered every top in
     reach, else `SameSpeaker` if only the speaker's own top is in reach,
     else `OutOfReach` if a top lies beyond the reach, behind the speaker's
     own turn or before the speaker's last answer, else `NoPartner`.
5. A top is settled by its settled answers, else proposed by its proposals,
   else unresolved: `Ambiguous` if a bottom chose among it and others or
   another speaker's bottom of its index is within reach, `SameSpeaker` if
   only its own speaker's bottoms follow within reach, `OutOfReach` if the
   nearest other-speaker bottom is 31-60 utterances later, else `NoPartner`.

Closing is per speaker across that speaker's utterances. A numbered end
consumes the live opening of its side and exact index. A bare end consumes
the bare slot. When only numbered openings are live on that side, the bare
end is rejected. The refusal retains a unique numbered opening when one
exists, or records that the author must disambiguate. Later exact closes
can still consume the openings. Reusing an active number or the bare slot
leaves the earlier region onset-only, which is legal.

The E347 and W347 specifications cover settled matches, proposals,
onset-only regions, long-distance numbered pairings, and number reuse.

## What CLAN CHECK establishes

Command-line CLAN CHECK (18-Nov-2026) accepted the authored controls below.
Both Chatter backends produce the listed results. The inputs are in
`spec/rules/E347/` and `spec/rules/E348/`.

| Authored control | Chatter result |
| --- | --- |
| Matching numbered partners, a bare close with a bare opening, and numbered pairs 30 or 31 utterances apart | Valid |
| Numbered opening without a partner, different numbers on the two openings, or reuse that leaves an older top and a same-speaker bottom unpaired | E347 |
| End with nothing open, end on a different speaker, wrong side, wrong number, and a bare close with only numbered openings | E348 |

CHECK recognizes the CA glyphs during word checking. Its acceptance of
these examples gives no evidence that the openings pair or the ends close
compatible regions. CLAN **INDENT** is a separate alignment command. On
the distance controls it accepted the pair at 30 utterances and reported
an unmatched opening at 31. Its search bound concerns locating an
opening on another speaker's tier. Chatter's E348 concerns the region
opened and closed by one speaker.

The authored reference journey reads the admitted models from both parsers
for the indexed siblings case. It checks the exact relation before comparing
the expected turn assignments, same-line sibling order and retained timing.
The timed-onset and plain-conversation references check timing provenance and
the empty relation.

## What validation reports

| Finding | Code | Severity |
|---|---|---|
| Indexed opening unresolved (any reason) | E347 | Error |
| Unindexed opening unresolved (any reason) | W347 | Warning |
| End that closes nothing (no open region, wrong side, wrong index, missing index) | E348 | Error |
| Onset-only region | none | legal |
| Pairing proposed by preference only | none | listed by `inspect overlaps` |

Diagnostics point at the marker. `@Options: CA` gates none of this: the
markers mean the same in every file that uses them. E704 no longer reads
overlap markers; a speaker answering their own top is W347 or E347.

## Asking how a file would pair

A converter that writes CHAT from another format (where overlaps are
numbered or timed) writes unindexed marks, then needs to know which of its
sets Chatter would misread and whether an index fixes that without creating
a finding. It asks the relation instead of re-deriving the matching rule:

```mermaid
flowchart LR
    F["&D: OverlapDocument (ChatFile, AdmittedSourceChat)"] -->|"OverlapQuery::of"| Q["OverlapQuery over D: the document + its FileOverlaps"]
    Q -->|"overlaps().unsettled_unindexed()"| U["unindexed openings not settled (W347 or preference only)"]
    Q -->|"IndexProposals::new(query, (OpeningId, OverlapIndex)...)"| P["IndexProposals: each an unindexed opening of this file"]
    P -->|"pair()"| A["PairingAnswer: the proposals + FileOverlaps with the indices written in + findings()"]
    A -->|"sound()"| S["SoundPairing: no E347, no E348"]
    A -->|"sound()"| X["UnsoundPairing: errors(), implication()"]
    X -->|"implication()"| I["Implication: Proposals(ids) | WrittenMarkBroken | FileAsWritten"]
```

- The query is generic over the document it was built from
  (`OverlapDocument`, implemented by `ChatFile` and, in
  `talkbank-transform`, by `AdmittedSourceChat`). It reads the document's
  file once, when built, and keeps the document, so whatever the document
  holds besides the model (an admitted transcript's source text) travels
  with the relation built from it.
- `IndexProposals::new` admits each proposal against the queried file: an
  id that names no opening of it (`UnknownOpening`), an opening that already
  has an index (`AlreadyIndexed`) or one proposed twice (`Duplicate`) is
  refused. A proposal numbers the opening's region: when the region is
  closed, its bare end carries the same index, as the closing rule requires.
- `pair` consumes the proposals and collects the file's points once more,
  giving each proposed point its index as it is collected (the collection
  looks the point's place up in the proposals), and runs the one `pair`.
  The map it looks up (`ProposedMarks`) holds, for each point a proposal
  numbers, the index and which mark of which proposal the point is
  (`ProposalMark::Opening(id)` or `Closing(id)`, `id` the proposal's
  opening). The relation and that map are built together
  (`ProposedRelation::collect`, the only route to a relation with proposed
  marks), and the answer keeps both, so the map is always the one the
  relation was collected from.
  With `IndexProposals::none` the answer is the relation as written. A
  converter trying several proposal sets builds proposals and pairs once
  per set.
- `PairingAnswer::findings` is `FileOverlaps::findings`, the classification
  `check_overlaps` reports from, so the answer and validation of the written
  result cannot disagree. The answer's ids are the queried file's (proposals
  add no point); its locations are the unwritten file's.
- `PairingAnswer::sound` is the consuming transition to a `SoundPairing`,
  made only when no finding is an error (no E347, no E348; a W347 warning
  does not count). Otherwise it returns an `UnsoundPairing`, whose
  `errors()` are the findings that refuse it and which gives the answer
  back. An error finding has its own type, `OverlapErrorFinding` (E347 or
  E348), made once by `OverlapFinding::error`, so code that handles errors
  has no W347 arm to reach. `attributed_errors()` pairs each error with the
  mark it is on, a `FindingMark`: `Proposed(mark)` when the finding's point
  (the unresolved opening of an E347, the stray end of an E348) is in the
  pairing's map, or `Written` when no proposal numbered it. The attribution
  is the pairing's own map, keyed by the point's place in the collection,
  never a comparison of locations.
- `UnsoundPairing::implication()` is the converter's next step, a closed
  `Implication`:
  - `Proposals(ids)`: some error is on a proposed mark. `ids` are those
    proposals' openings, each once, in document order: a proposed opening
    left unresolved, and a proposal whose digit on its region's end makes
    that end close nothing. Withdraw exactly those and ask again.
  - `WrittenMarkBroken`: every error is on a written mark, and at least one
    is not an error of the file as written. The proposals broke a mark none
    of them numbered (an inner numbered top that loses its answer to a newly
    numbered outer one); no single proposal is named.
  - `FileAsWritten`: every error is one the file as written already has.
    No set of proposals can be sound; stop.

  "As written" is the query's own relation, which is the answer to
  `IndexProposals::none`. Ids and points are the queried file's, and a
  point is an opening (E347) or an end (E348), so comparing points decides
  whether an error is the file's own.

### Writing the indices

`talkbank_transform::overlap_indices` builds the query over the admitted
transcript itself: `AdmittedOverlapQuery::of(&admitted)` is an
`OverlapQuery<AdmittedSourceChat>`. Proposals and answers built from it
carry the transcript, so `splice_overlap_indices(sound_pairing, &parser,
name, &errors)` takes nothing but the `SoundPairing` and reaches the source
it writes into through the types: proposals made for another transcript,
and proposals whose result would have E347 or E348, cannot be handed in.
For each proposal it inserts the digit right after the opening mark and
after its region's bare end, through the splice engine
(`mapped_edit_sites(..).apply_verified()`), which checks that every other
byte is the input's. It still refuses a mark whose bytes are not its bare
glyph at its location (`NotAnUnindexedMark`) or that has no location
(`Unlocated`): Chatter's parsers locate every mark at exactly its glyph,
but `DocumentParser` is an open trait, and a transcript admitted through
another implementation need not. A result that does not pass parsing and
full validation again is refused (`Readmission`). It returns the new
admitted transcript with its `FileOverlaps` built again from it: the sound
pairing's relation has the same pairing, but the input's byte locations,
which every inserted digit shifts. Canonical rewriting is a separate pass;
nothing here re-serializes the model.

### Reading a region's words

`OverlapQuery::region_content(opening)` returns the spoken content of the
region an opening begins (`RegionContent`), as the model's words and
events (`RegionItem::Word`, `Event`, `OtherSpokenEvent`), so a converter
compares those with its source instead of slicing CHAT text. A closed
region runs from its opening mark to its closing mark, across the speaker's
own utterances when it continues onto a later line (other speakers' lines
in between are not part of it), `RegionExtent::ClosingMark`; an onset-only
region runs to the end of its utterance, `RegionExtent::UtteranceEnd`. A
word holding either mark (`butt⌈er⌉`) is part of the region, a replaced
word contributes its spoken word, and retraced material is included.

The reader finds the marks without source locations. One shared walk
(`collect::walk_utterance`) numbers every point within its utterance as it
yields it (`PointWithin`), a point inside a word included; collection
records that number in each point's facts, and the reader compares each
point's `(UtteranceIdx, PointWithin)` with the opening's and the closing
end's. Neither counts points itself, so they cannot disagree about which
mark is which. The reader's state is a phase (before the opening, inside the
region, past its end), not a flag.

## `chatter inspect overlaps`

Prints one tab-separated summary line per file with overlap points, and,
with `--database PATH`, writes JSON lines: one `file` record (counts by
evidence, preference, reason, region closure and fault), one `start` record
per opening (position, speaker, index, status, partners or the evidence its
reason rests on), and one `stray_end` record per end that closes nothing.
A `missing_index` fault points to its candidate opening when it is unique.
Proposed pairings are the owed work the validator does not report.

## Bracket overlaps

The bracket annotations `[>]` and `[<]` are a separate, display-only
convention and are counted, not paired. Their model variants are named by
role: `ContentAnnotation::OverlapFollows` is written `[>]` (this speech is
overlapped by what follows) and `OverlapPrecedes` is written `[<]` (this
speech overlaps what precedes). JSON uses the same role vocabulary,
`overlap_follows` and `overlap_precedes`. CA boundary tags belong to
the separate Unicode overlap representation.
