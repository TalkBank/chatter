# Removed commands: `merge`, `pipeline`, and `batch`

**Last modified:** {{git-dates:page}}

The experimental `chatter merge`, `chatter pipeline`, and `chatter batch`
commands have been removed from the CLI.
Earlier releases exposed structural interleaving of two CHAT transcripts under
this name. That operation assumed the caller had already resolved which speech
events and speakers to retain. It did not match uncertain transcriptions to
recorded speech, reconcile different segmentation, or correct speaker attribution.
The command name encouraged a broader interpretation than the operation supported.

There is no drop-in CLI replacement for fuzzy transcript-to-recording matching.
The former `pipeline` and `batch` commands composed speaker mapping and
structural assembly; they did not supply that missing event-matching step.

For applications that have already resolved correspondence and source selection,
the typed structural APIs remain in `talkbank_transform::transcript_merge`.
They preserve their validated input, draft, and reported-output transitions.
Removing this CLI does not remove or change those library contracts.

## Explicit review drafts in the library

Structural assembly normally refuses unresolved cross-source ordering. A caller
can explicitly opt in through
`SourceBoundDonorSelection::with_flagged_draft_order`, which applies to the
reference the selection was bound to. This uses reference-first serialization at unresolved
frontiers and preserves both source sequences. Uncertainty is returned only as
structured records; no generated review `@Comment` lines are inserted.
Contributor comments remain unchanged. Callers present review information
outside the transcript, from the draft before validation or the merged result
afterward.

Competing utterances are an `OrderGuess` in the later (donor) utterance's
`order_decisions()` (see `utterances()`), naming the reference utterance (its
output position is `reference_output()`, not the holder's) and, for an
untimed utterance, the timed utterances bounding its untimed run and the run's
length. Section placements are `draft_order_reviews()`: each carries an
`OutputUtteranceBoundary`, not a CHAT line index. Its `utterances_before()`
count excludes all headers and comments; zero means before the first
utterance. The reason distinguishes a section against an utterance from
competing sections. Optional section navigation bounds are milliseconds from
neighboring recorded speech, not inferred section times.

That convention does **not** establish chronology or task membership. It does
not authorize speech deletion, invented timestamps, or overriding contradictory
timing evidence. Model validation remains a separate required transition;
validation success does not adjudicate the recorded ordering uncertainties.
The canonical untimed conversation and disjoint-timing reference tests exercise
these distinctions without changing their source transcripts.

## Inputs whose timing the merge supplies or repairs

A selected-donor merge input may be refused standalone only for timing that
belongs to the merged output: a linked `@Media` with no timing evidence
(E544), when the other input brings the bullets, or its own speaker timing
findings (E362, E701, E704), which the draft can repair.
`ChatFile::validate_construction_deferring_timing` admits such an input with those
requirements as obligations; any other finding still refuses it. It also
keeps an untimed `unlinked` `@Media` as a pending linkage: the input is
valid, but if the other input brings timing the merged output must be
linked (E552), and if it brings none the output stays `unlinked`. The draft
must discharge each obligation (`settle_media` for the `@Media`, a repair
edit for a timing finding) before it validates, and the merged output is
then held to complete validation, so it is never less valid than a merge of
valid inputs. See the [merge architecture](../../architecture/merge-architecture.md#inputs-with-deferred-timing).
