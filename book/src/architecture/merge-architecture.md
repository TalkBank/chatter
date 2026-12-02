# Merge Pipeline, Crate Architecture

**Status:** Current
**Last modified:** {{git-dates:page}}

The current structural merge is a library in `talkbank-transform`.
`chatter merge`, `chatter pipeline` and `chatter batch` are not CLI commands.
See the [merge user guide](../chatter/user-guide/merge.md) for that boundary.

Speaker identification, adjudication and sanity scanning are related tools,
not proof that a pair of recordings is admissible for merging. This chapter
describes library ownership and transitions, not a corpus execution workflow.

## Ownership

| Responsibility | Source owner |
| --- | --- |
| CHAT values and validation | `talkbank-model` |
| Parsing CHAT source | `talkbank-parser` and the chosen backend |
| Structural assembly, origins and fates | `talkbank-transform/src/transcript_merge.rs` |
| Ordered-source event placement | `transcript_merge/ordered.rs` |
| Source-bound donor selection | `transcript_merge/selection.rs` |
| Lexical identification and relabeling | `speaker_id/identify.rs`, `mapping.rs`, `apply.rs` |
| Override-file representation and I/O | `speaker_id/override_file.rs` |

Paths in the final five rows are relative to `crates/talkbank-transform/src/`
where not already qualified. These modules reuse model types; there is no
separate `talkbank-model::merge` type hierarchy.

## Assembly, validation and reporting

```text
source-bound inputs and explicit placement policy
    -> MergeDraft
    -> validate (consumes draft)
    -> Merged
    -> report (offers notices to caller's sink)
    -> Reported
    -> borrowed model or consumed editable ChatFile
```

The ordinary `merge_chat_files` and `merge_chat_files_by_source_order`
entry points assemble and validate before returning `Merged`.
The selected-donor draft API exposes the intermediate state when the caller
needs to inspect unresolved order reviews or make recorded terminal-bullet edits.

`MergeDraft::validate` applies model validation including tier alignment.
Failure returns `MergeError::InvalidOutput`, not a reportable success.
`Merged` retains one `OutputUtterance` receipt per output utterance, the
per-input source fates and the section placement reviews. `report` makes
notices available to the caller; it cannot prove that a human read them or
that the sink retained them.

## Receipts

The draft and the validated result share one receipt, moved whole by
validation. Per-output facts live in `OutputUtterance`, in output order;
per-input facts (`ReferenceFate`, `DonorFate`) stay keyed by input because
they also cover inputs that produced no output.

```mermaid
flowchart LR
    O["OutputUtterance (one per output, output order)"] --> G["origin: MergeOrigin"]
    O --> P["Preservation"]
    P --> T["dependent tiers: Verbatim or Stripped"]
    P --> B["terminal bullet: Source or Edited(BulletEdit)"]
    B --> R["reasons: Repairs(finding) or Caller(R)"]
    O --> D["order decisions"]
    D --> X["GemExterior: decided by rule"]
    D --> Q["Guess: no evidence ordered the pair"]
```

Preservation is stated by construction, not checked afterwards: assembly
clones a retained utterance whole and removes only `strip_tiers` kinds from
a donor utterance, and a draft's only edits are to the end-of-line bullet.
Those are the two variants; the main tier is always the source's.

A bullet edit carries a `BulletEditReason`. `Repairs(finding)` is admitted
only when the finding holds in the draft at that moment and names the edited
utterance; `validate` refuses with `MergeError::UnrepairedTimingFinding` when
a finding of the same rule between the same two turns still holds. Full
validation would refuse it too (all three speaker timing rules are
invalidities), so a validated `Repairs` is a proof, and the typed refusal
says which repair failed. `Caller(R)` is the caller's own reason type,
stored and returned unread; the merge entry points that never edit use the
uninhabited `NoCallerReason`.

Every rule, reason and decision kind has a `stored_name()` for a caller
that writes receipts to a database; the names are pinned by a wire test.

Each source is admitted in its own coordinate space (`ReferenceIdx`,
`DonorIdx`), so a frontier comparison holds one of each and its records name
both by type.

`Reported::into_file` returns an editable model, not an irrevocable validity
certificate. Subsequent edits require fresh validation.

## Source order, not a flattened global sort

The merge preserves source event structure. Reference headers and selected
utterances remain related to their original source order; donor metadata has
its own admission rules. Header placement is not interchangeable with sorting
all utterances by start time and adding headers afterward.

The source-order entry point uses recorded anchors to determine cross-source
placement without adding bullets to untimed speech. Incomparable frontiers
refuse. Equal recorded starts use reference-first serialization, not a claim
of acoustic precedence; missing starts are not time ties.

Two placements are guesses rather than outcomes of evidence, and each is
recorded as an `OrderGuess` on the later output utterance, which is always
the donor utterance because both serialize the reference first:

- Equal recorded starts (`GuessBasis::EqualStart`), under either entry point.
- Under the flagged draft policy, an utterance pair whose timing bounds
  overlap (`GuessBasis::UnresolvedBounds`). Each side's `SourcePosition` is
  its own start, or the untimed run it sits in: the timed utterances bounding
  the run and the run's length. This is the case of a donor line among
  untimed reference lines whose anchors straddle it.

An untimed line whose run anchors do order it against the other source is
placed by rule and records nothing; strict merges refuse the unresolved case.
Section placements made under the flagged policy are `DraftOrderReview`
records, because a marker is not an output utterance. None of these records
are generated transcript comments, and successful model validation does not
settle their ordering. See the [user guide](../chatter/user-guide/merge.md)
for this distinction.

```mermaid
flowchart LR
    Frontier["Compare admitted source frontiers"]
    Frontier --> Ordered["Known ordering"] --> Emit["Advance the selected source"]
    Frontier --> Ambiguous["Unresolved utterance or section order"]
    Ambiguous --> Draft["Flagged draft records a guess or a section review"] --> Emit
    Ambiguous --> Strict["Strict merge returns an ordering error"]
    Frontier --> Conflict["Conflicting evidence returns an error"]
```

Only ordering ambiguities reach the policy. A conflict between explicit
correspondence and timing takes the fatal frontier route for both policies.
The flagged route advances the reference source and records the ambiguity:
an utterance pair as a guess held for the donor frontier utterance until it
is emitted, a section as a `DraftOrderReason` at the current output utterance
boundary.

## Admission and selection

Declared donor languages must be a subset of the reference declarations.
The ordinary merge requires retained reference speech; the selected-donor API
also supports its explicitly admitted header-only reference case.
Conflicting speaker/header situations return typed errors rather than silently
choosing a version.

`SourceBoundDonorSelection` ties selection and placement evidence to source
documents. Do not transfer an ordinal or review result to an unrelated source
because its numbers happen to fit. The source-bound interfaces are described
in [Domain Types](merge-domain-types.md).

Tier stripping is explicit policy. The library's default list contains
`wor`, `mor`, `gra` and `pho`; callers must choose the appropriate list for
their application rather than assume that default is a corpus rule.

## Limits and verification

These operations do not establish common recording identity, source authority,
speaker identity, acoustic alignment or permission to publish. Those decisions
remain outside structural assembly.

See [Test Plan](merge-test-plan.md) for actual test owners and evidence limits,
and [Domain Types](merge-domain-types.md) for the current vocabulary. Do not
restore removed CLI orchestration from examples in older design history.
