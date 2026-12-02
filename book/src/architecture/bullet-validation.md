# Bullet Validation

**Status:** Current
**Last updated:** {{git-dates:page}}

Media bullets link transcript positions to unsigned millisecond offsets.
The visible `•start_end•` notation in this chapter stands for actual U+0015
delimiters. Parsing, interval validation, document ordering and acoustic
accuracy are separate questions. This chapter describes Chatter's current
checks, not a claim that its timing matches the recording.

## Current policy by timing surface

Bullets encode unsigned millisecond offsets between U+0015 delimiters; `•` is
the visible notation used in this chapter. Parsing a bullet is not proof that
its interval is valid, nor that it matches the recording.

| Surface or relationship | Current validation contract |
| --- | --- |
| Individual main-tier bullet | Positive duration: `start < end`; otherwise E362 |
| Individual `%wor` word bullet | Positive duration: `start < end`; zero or reversed duration is E362 |
| Consecutive utterance-final main bullets, in document order | Starts must be nondecreasing, regardless of speaker; otherwise E362 |
| Successive selected utterance bullets for one speaker | Starts must be nondecreasing (E701); self-overlap greater than 500 ms is E704 |
| Cross-speaker utterance end overlap | Not itself an error; E729 is not implemented |
| Adjacent words within `%wor` | Positive intervals may overlap or start out of order; no word-sequence rejection rule |
| Word timing versus the main-tier envelope | No general requirement that each word interval lie inside the main bullet |
| Missing word bullet | Legal partial timing, not a zero-duration substitute |

Equal starts pass the start-order check; touching intervals and gaps are not
errors. Exactly 500 ms of same-speaker utterance overlap passes E704. The
word-level policy does not inherit that utterance-level tolerance: it has no
adjacent-word overlap test at all. For example, `%wor` intervals `100_300`
and `200_400` are both positive and allowed, as are `300_400` followed by
`100_200`. These are structural permissions, not acoustic endorsements.

**Important scope distinction:** the global E362 check in
`ChatFile::run_validation_checks` still runs alongside the per-speaker E701
check. Thus a cross-speaker backward start can pass E701 but fail complete
validation with E362. Statements below about E701's per-speaker scope must
not be read as permission for global backward starts. Start ordering and end overlap are different relationships; permitting
conversational overlap does not disable the start-order requirement.

`%wor` has no trailing tier-level bullet. Its timing belongs to individual
words; its main tier owns the utterance span. See
[`%wor` Timing Semantics](wor-timing.md) for membership, lexical corroboration,
complete timing admission, and source-bound replacement. Zero-duration word
bullets are now invalid even in older data; this rule does not rewrite it.
The special `0_0` spelling can already fail parsing as E360, before interval
validation; it is not an accepted exception to positive duration.

### Media linkage and evidence

An utterance-final bullet, an internal main-tier bullet (including nested
content), or an actual `%wor` word bullet supplies timing evidence. A `%wor`
tier containing only untimed words does not. Timing presence does not depend
on lexical alignment or matching word counts.

One observation serves all three media-linkage rules. It looks for the first
parsed main-tier bullet in document order, including nested content, and
consults `%wor` only if the main tiers supply no parsed timing. The observation
also distinguishes an absent bullet from rejected main-tier source. A rejected
bullet retains source evidence. E544 requires an absent timing surface.
Regeneration planning borrows the same first parsed evidence from the exact
transcript.

- E752: timing exists but no `@Media` header declares the indexed media.
- E552: `@Media` says `unlinked` but timing exists, including `%wor`-only timing.
- E544: an expected recording is declared without a status qualifier, but
  no timing exists. A declaration of missing media is not a linkage promise.

Replacement admission may carry an E544 regeneration obligation while a
designated timing tier is removed. It must be discharged before complete
output admission; removing bad timing is not proof of successful regeneration.
None of these checks opens audio to certify recording length or acoustic
placement. Validation reports faults; it does not manufacture durations or
normalize overlapping words.

```mermaid
flowchart TD
    headers[Observe the located media declarations] --> policy[Select applicable media rules]
    main[Observe the main tiers for the first parsed bullet] --> evidence[Retain main-tier timing, word timing, rejection or absence]
    main -->|No parsed main-tier timing| wor[Look up the first parsed word bullet]
    wor --> evidence
    policy --> assess[Admit the media timing outcome]
    evidence --> assess
    assess -->|Required timing is absent| phase[Report E544 or return a regeneration obligation]
    assess -->|Parsed timing contradicts an unlinked declaration| e552[Report E552]
    assess -->|Parsed timing has no media declaration| e752[Report E752]
```

## Which bullet does each check use?

The global E362 sequence consists only of explicit utterance-final bullets,
in document order. Untimed utterances are skipped; the comparison is between
successive entries in that selected sequence, even if another utterance lies
between them. The validator streams this sequence and retains the preceding
selected bullet, including after a backward start, so later violations are
still reported against their immediate predecessors.

The temporal E701/E704 sequence uses `Utterance::selected_media_bullet()`,
the selection `Utterance::media_bullet()` also returns. It first selects the
written bullet state, which `Utterance::selected_media_position()` returns. An
occupied terminal slot takes priority, including when parsing rejected its
contents. With an empty terminal slot, the selection uses the first top-level
`InternalBullet`. Only a parsed selection contributes numeric timing:
`selected_media_bullet()` is that position read as timing, and `None` when
it could not be read. The priority rule is one private function, generic in
what a slot holds, so whether a bullet was read cannot change which slot is
chosen. The public `select_media_bullet`, for a caller holding only timings,
applies the same function and then reads the chosen slot. Each speaker's successive entries
are compared independently, including across intervening speakers.

Media-linkage checks use a broader timing-evidence view, including nested
main-tier and word-tier timing. Each view retains its own selection rule.

One walk over the utterances handles document and speaker order. It yields
each violation as a typed `SpeakerTimingFinding`: the rule that fired, a
`TimingRule` (`BackwardDocumentStart`, `BackwardStart`, `ExcessOverlap`),
and both utterances by `UtteranceIdx` with their speakers and selected
intervals. A finding's `key()` is its identity, a `FindingKey` of the rule's
payload-free `TimingRuleKind` and the two positions: the same violation
before and after an edit that changed its timings but did not remove it.
Two readers consume that one
walk: `ChatFile::speaker_timing_findings()` (also on every `ReadChatFile`)
hands the findings to library callers, and validation turns each into its
diagnostic and attaches it (`ParseError::speaker_timing()`, the
`speaker_timing` object in JSON output). Neither reader decides anything, so
they cannot disagree. Each comparison is a public predicate over two
`&WrittenTiming` values (`starts_before`, which E701 reads on a speaker's
timeline and E362 on the document's, and `same_speaker_overlap`), the only
copy of the rule. Validation reports document order inversions as the pass
ends, then, after the media linkage and precode findings, the same-speaker
findings: every backward start, then every overlap, each in file order. The owners are
`model/file/chat_file/validate.rs`, `model/file/utterance/accessors.rs` and
`validation/temporal.rs` in `talkbank-model`.

```mermaid
flowchart TD
    F["Observe the utterance once"] --> P["Admit speaker, position and selected interval together"]
    P -->|"parsed terminal"| G["Replace the preceding terminal interval"]
    G --> C["Replace the speaker's preceding interval"]
    C -->|"the terminal start decreased"| E362["Report E362"]
    P -->|"parsed internal"| C
    P -->|"absent or rejected"| N["Skip timing comparisons"]
    C -->|"a previous interval exists"| pair["Compare both relationships using that pair"]
    pair -->|"current start is earlier"| E701["Retain backward-start finding"]
    pair -->|"prior end minus current start exceeds 500 ms"| E704["Retain overlap finding"]
    E701 --> report["After media and language checks, report E701 then E704"]
    E704 --> report
```

The scan retains one previous terminal interval for the document and one
previous selected interval per speaker. Each selected bullet advances its
applicable sequence even if a comparison reports a violation. The retained
speaker findings report in utterance order within each diagnostic code. E362, E701 and E704 can coexist on one input.

Every selected interval participates, including utterances containing only
`www`, `xxx` or `yyy`. `@Options: CA` does not bypass these checks.
The separate lexical-content predicate is not a timing exemption.

## E704 is the timed self-overlap check

Timed self-overlap compares the current selected bullet's start against the
same speaker's previous selected bullet's end. More than 500 ms reports E704;
exactly 500 ms does not. The E704 examples have equal starts and differ by
one millisecond in the first interval's end. E701's authored predecessor
example also witnesses that a reported interval advances its sequences,
including over the next untimed turn. This is a comparison with the most recent selected
interval, not every earlier interval or a maximum-end envelope.

Until 2026-11-19 a second, marker producer also reported E704 (adjacent
same-speaker utterances, a paired top region then a paired bottom region).
That case now belongs to the file's overlap relation, which reports a
speaker answering their own top as W347 (E347 when indexed); see
[Overlap Pairing](overlap-pairing.md). E704 therefore always names the
timing relationship.

## CHECK comparison: use the retained contract

The [generated CHECK assessment](errors-and-validation/check-parity-audit.md)
comes from the checked parity manifest and its retained fixtures. Its finite
claims are the comparison authority:

| CHECK case | Retained Chatter disposition |
| --- | --- |
| 82: end not after begin | E362 interval check |
| 83: begin before the previous tier's begin | E362 global start-order check |
| 133: same-speaker timed self-overlap | E704 temporal check |
| 84/85/110 with `+c0` | Recorded deliberate divergences; no strict continuity mode in Chatter |

E701 is an additional per-speaker start-order diagnostic; a numeric mapping
to CHECK 83 does not make their scopes identical. The manifest also records
fixture-specific CHECK behavior, including the three-tier witness needed for
83. Do not infer general diagnostic counts or intent from those observations.

E729 (cross-speaker overlap), E730 and E732 remain reserved and unimplemented,
not implemented checks waiting for an option. E731 does not add a second
zero-tolerance self-overlap rule; the E704 timing check owns that relationship.
The E729 and E731 specs retain default-mode overlap and exact-500-ms controls.

This chapter does not claim a current CLAN source audit, identical recovery,
identical diagnostic counts, or an implementation fault in another validator.

## Reviewing a timing finding

1. Identify the surface: final main-tier interval, fallback internal interval,
   word interval, or overlap-marker relationship.
2. Read the diagnostic message. E362 covers both individual intervals and
   global start order; E704 covers the timing relationship.
3. Compare against the appropriate predecessor and source span, not merely
   the preceding printed line.
4. Review the recording and transcription intent before editing. Do not sort
   turns, clamp times or remove bullets simply to silence a diagnostic.
5. Validate the reviewed result. Passing checks establish the stated structural
   rules, not acoustic correctness, complete word timing or media provenance.

For consumers needing complete positive word intervals and a timing hull, use
the checked transitions in [`%wor` Timing Semantics](wor-timing.md).
Ordinary validation permits partially timed word tiers and does not grant that
stronger capability.
