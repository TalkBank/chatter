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
| Merge entry points and input preflight | `talkbank-transform/src/transcript_merge.rs` |
| Merge refusals, ordinals, and input fates | `transcript_merge/errors.rs`, `transcript_merge/provenance.rs` |
| Source admission and timing brackets | `transcript_merge/ordered/source.rs` |
| Frontier decisions, emission, and output receipts | `transcript_merge/ordered/assembly.rs` |
| Draft admission and validation | `transcript_merge/lifecycle.rs` |
| Terminal edits and validated results | `transcript_merge/lifecycle/bullet_edit.rs`, `transcript_merge/lifecycle/result.rs` |
| Source-bound donor selection | `transcript_merge/selection.rs` |
| Participant reconciliation and donor ID selection | `transcript_merge/participants.rs` |
| Input obligation placement and speaker timing | `transcript_merge/lifecycle/obligation.rs` |
| Draft media state and settlement receipts | `transcript_merge/lifecycle/media.rs` |
| Admission with deferred timing | `talkbank-model/src/validation/state/timing.rs` |
| Lexical identification and relabeling | `speaker_id/identify.rs`, `mapping.rs`, `apply.rs` |
| Override-file representation and I/O | `speaker_id/override_file.rs` |

Paths beginning with `transcript_merge/` or `speaker_id/` are relative to
`crates/talkbank-transform/src/`. These modules use the shared CHAT model types.

## Assembly, validation and reporting

```mermaid
flowchart LR
    Inputs["Source-bound inputs and placement policy"] --> Admission["Admit ordered sources and timing brackets"]
    Admission --> Assembly["Emit lines and receipts together"]
    Assembly --> Draft["MergeDraft owns edits and obligations"]
    Draft -->|Consume and validate| Merged["Merged"]
    Merged -->|Offer notices| Reported["Reported"]
    Reported --> Model["Borrow validated model or consume into editable CHAT"]
```

Pending source events belong to source admission. Output positions belong to
assembly. Terminal edits and media settlement are children of the draft
lifecycle and can pair model mutations with its private receipt. Reporting
owns the constructor that grants access to the merged file.

The ordinary `merge_chat_files` and `merge_chat_files_by_source_order`
entry points assemble and validate before returning `Merged`.
The selected-donor draft API exposes the intermediate state when the caller
needs to inspect unresolved order reviews or make recorded terminal-bullet edits.

`MergeDraft::validate` applies model validation including tier alignment.
Failure returns `MergeError::InvalidOutput`, not a reportable success.

## Participant reconciliation

Each input supplies its admitted `@Participants` declaration. One walk of
the reference builds the set of speakers who actually talk and classifies the
retained speech for the placement policy. Donor speech is checked in source
order, so the first ambiguous speaker is reported. The same reference set
then distinguishes active declarations from vestigial ones while the donor
declaration is reconciled.

```mermaid
flowchart LR
    Ref["Reference speech and admitted declaration"] --> Reconcile["Reconcile participant codes in donor declaration order"]
    Donor["Donor speech and admitted declaration"] --> Reconcile
    Reconcile --> Refusal["Refuse competing speech or conflicting metadata"]
    Reconcile --> Additions["Admitted participant additions and shared codes"]
    Additions --> IDs["Select opening IDs from the bound donor source"]
    IDs --> Assembly["Move the new entries into the reference declaration"]
```

## Inputs with deferred timing

A merge input is judged standalone, but three of its requirements belong
to the merged output rather than to the input: a linked `@Media` needs
timing evidence (E544), which the other input may bring; an untimed
`unlinked` `@Media`, valid on its own, must not stay `unlinked` once the
other input brings timing (E552); and the speaker timing rules (E362
document order, E701, E704) concern bullets the draft can repair.
`ChatFile::validate_construction_deferring_timing` admits every input once,
with those requirements as obligations. If complete validation already
refused the same immutable model, `InvalidModel::into_deferred_timing`
consumes that refusal and reuses its report under the same rules and name.
It moves speaker timing observations out of their diagnostics, restores
their file order, and uses the retained media disposition. This skips a
second alignment, rule pass and timing walk. Every other finding stays in
its original order.

Both routes yield a `DeferredMedia` declaration (`UntimedLinked`, or
`LinkagePending` for an `unlinked` one) and the speaker timing findings
as obligations. An `unlinked` declaration is pending whether the input is untimed or
already carries timing a merge tool placed on it (a listening window, a
placed slot): on its own that second case is E552, but the declaration
describes the untimed source, and the merged draft's timing decides the
linkage either way. Timing with no `@Media` at all (E752) has nothing to
settle and still refuses. A `missing` or `notrans` declaration makes no
obligation. Every other
finding still refuses. The result, `DeferredTimingChatFile`, is
no `ErrorFreeDocument`: no writer or other transform accepts it.

```mermaid
flowchart LR
    I["each merge input"] -->|validate_construction_deferring_timing| D["deferring admission"]
    S["Completed invalid model with its report"] -->|into_deferred_timing| B["Reclassify retained media and speaker timing"]
    D -->|other findings| X["refused, as before"]
    B -->|remaining errors| X
    D --> F["DeferredTimingChatFile: obligations"]
    B -->|only timing requirements| F
    F -->|SourceBoundDonorSelection::bind| M["MergeDraft: obligations placed at OutputIdx"]
    M -->|repair_terminal_bullet| T["timing finding no longer held"]
    M -->|settle_media| E["MediaSettlement: Linked with evidence, or StaysUnlinked"]
    T --> V{"Admit media state"}
    E --> V
    V -->|Pending obligations| P["Refuse, including any held timing obligations"]
    V -->|Media admitted| C["Complete validation"]
    C -->|Accepted| R["Merged: settlement and obligations in the receipt"]
    C -->|Refused| H["Use recorded timing findings for obligations and repair claims"]
```

The selected-donor merge reads its reference and selection through
`DeferredTimingDocument`, which every valid document implements with nothing
deferred, so valid inputs merge exactly as before. A timing obligation is
placed at its two turns' output positions; it is discharged when the draft
no longer holds a finding of the same rule between them, which is what a
repair edit achieves, and one whose turn is not in the output (a speaker not
retained) is discharged by assembly. Every media obligation is discharged
by `MergeDraft::settle_media`, which settles the draft's `@Media` from the
draft's own timing evidence (the evidence E544 and E552 read) by the rule
`media_timing::reconcile_media_timing` already applies, sharing its
declaration rule (`link_sole_declaration`, and its read-only twin
`sole_declaration_linkage`): exactly one audio or video declaration, linked
or `unlinked`; no declaration, several, an unusable type or a `missing` or
`notrans` status is refused (`MediaLinkError`).

| draft | pending obligations | settlement |
| --- | --- | --- |
| timed | any | `Linked { before, evidence }`: `unlinked` is removed |
| untimed | only `LinkagePending`, declaration `unlinked` | `StaysUnlinked`: before and after `unlinked`, no evidence |
| untimed | an `UntimedLinked` one | refused, `MediaSettleError::UntimedLinkedInput { input }` |
| untimed | only `LinkagePending`, declaration linked | refused, `MediaSettleError::UntimedLinkedDraft` |

A draft owns either pending media obligations or the receipt that discharged
them. Repeated calls to `settle_media` on an unchanged draft return the
stored outcome. A successful bullet edit marks the timing evidence for
refresh. A successful refresh replaces the timing observation and keeps
the first linkage and the discharged obligations. The last successful
receipt remains available after an edit or a failed refresh.

```mermaid
stateDiagram-v2
    [*] --> Pending
    Pending --> Current: Settle and record discharged obligations
    Current --> Current: Return the stored outcome
    Current --> Edited: Edit terminal timing
    Edited --> Current: Refresh timing evidence successfully
    Edited --> Edited: Refresh refuses and earlier receipt remains
```

A refusal leaves every obligation standing, so the merge never invents a
status. `validate` first consumes the media state. Pending media comes back
as a nonempty obligation list. The draft walks its timing only if there are
placed timing obligations to include in that refusal. With media admitted,
complete validation checks E544, E552, E701, E704 and E362. On refusal, the
same validation record supplies the timing findings for held obligations and
unrepaired claims. Claim selection uses the position of the finding in the
transcript, since diagnostic order groups different turns by rule.
An `unlinked` input passed as a valid document
(not through the deferring admission) defers nothing; complete validation
then reports E552 on a timed, unsettled draft.
`Merged` retains one `OutputUtterance` receipt per output utterance, the
per-input source fates and the section placement reviews. `report` makes
notices available to the caller; it cannot prove that a human read them or
that the sink retained them.

## Timed gem exterior

Gem admission locates the unique opening and closing lines in the bound
reference. The marker scan also records the first enclosed utterance’s
ordinal for timing refusals. The interval hull is built from every enclosed
utterance. The two original lines carry their admitted roles into assembly,
where the frontier uses those roles and the donor’s admitted interval.
Endpoint equality gives no exterior placement evidence.

```mermaid
flowchart LR
    Pair["Unique marker pair and fully timed interior"] --> Gem["Timed gem with exact source lines and interval hull"]
    Gem --> Open["Opening admits a strictly earlier donor"]
    Gem --> Close["Closing admits a strictly later donor"]
    Open --> Receipt["Placement records both intervals and the boundary role"]
    Close --> Receipt
```

## Receipts

The draft and the validated result share one receipt, moved whole by
validation. Per-output facts live in `OutputUtterance`, in output order;
per-input facts (`ReferenceFate`, `DonorFate`) stay keyed by input because
they also cover inputs that produced no output.

```mermaid
flowchart LR
    O["OutputUtterance (one per output, output order)"] --> RT["Retained(RetainedUtterance)"]
    O --> IN["Inserted(InsertedUtterance)"]
    RT --> RI["reference: ReferenceIdx"]
    RT --> B["terminal bullet: Source or Edited(BulletEdit)"]
    IN --> DI["donor: DonorIdx"]
    IN --> T["dependent tiers: Verbatim or Stripped"]
    IN --> B
    IN --> D["order decisions"]
    B --> R["reasons: Repairs(finding) or Caller(R)"]
    D --> X["GemExterior: decided by rule"]
    D --> Q["Guess: no evidence ordered the pair"]
```

Preservation is stated by construction, not checked afterwards: assembly
clones a retained utterance whole and removes only `strip_tiers` kinds from
a donor utterance, and a draft's only edits are to the end-of-line bullet
and, through `settle_media`, the `@Media` linkage status.
The receipt is split by origin, so each difference lives only on the variant
it can happen to: a retained utterance records its bullet alone, and an
inserted one adds its stripped tier record and the order decisions about its
place (every decision concerns the donor frontier). An order decision or a
tier record on a retained utterance cannot be built. The main tier is always
the source's.

A bullet edit carries a `BulletEditReason`. `Repairs(finding)` is made only
by `MergeDraft::repair_terminal_bullet(finding, turn, edit)`, which edits one
of the finding's own two turns (`FindingTurn::Previous` or `Current`), so the
edited output is derived from the finding rather than passed beside it. The
edit is admitted while the finding holds in the draft by its `FindingKey`
(rule kind and the two turns' positions), not by equality of the whole
finding: a repair that moves a turn but not far enough changes the finding's
timings and overlap without removing it, and a second repair may still cite
the finding as first observed. `validate` validates first; only when
validation refuses does it look for a claimed key that still holds, and then
refuses with `MergeError::UnrepairedTimingFinding` naming that edit. All
three speaker timing rules are invalidities, so a validated `Repairs` is a
proof, and the typed refusal says which repair failed. `Caller(R)` is the
caller's own reason type, passed straight to `set_terminal_bullet` or
`withdraw_terminal_bullet`, stored and returned unread; the merge entry points
that never edit use the uninhabited `NoCallerReason`. Output positions are
`OutputIdx`, a third coordinate space beside `ReferenceIdx` and `DonorIdx`.

```mermaid
flowchart LR
    I["OutputIdx"] --> B["Bind exact utterance and receipt"]
    B -->|Missing terminal timing| F["Refuse with runtime evidence intact"]
    B -->|Caller edit| A["Consume target and update timing and receipt"]
    B -->|Repair| C["Check finding through its current turn"]
    C -->|Finding gone| F
    C -->|Finding still holds| A
```

Binding splits the draft around the target utterance. A repair borrows the
surrounding lines and the target in file order to check its finding, then
consumes the existing target to apply the edit. Only commit withdraws the
utterance's parse and alignment evidence.

Every rule, reason and decision kind has a `stored_name()` for a caller
that writes receipts to a database; the names are pinned by a wire test.
A reason's is a `StoredReason`, `Repairs(name)` or `Caller(name)`, so a
caller's names and the rule names cannot be mistaken for each other.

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
  its own admitted timing, or the untimed run it sits in: the timed utterances
  bounding the run and the run's length. The guess names the reference
  utterance; the donor utterance is the `InsertedUtterance` holding it. This is the case of a donor line among
  untimed reference lines whose anchors straddle it.

A guess records the reference utterance's File 1 ordinal and output position.
When the comparison chooses the reference-first convention, the frontier
consumes that exact reference row through `emit_retained`. This returns one
`EmittedReference` containing both coordinates.
`OrderGuess::placed` requires that result, so a section marker, a donor row or
two independently chosen ordinals cannot create a guess. The donor holds the
guess when it is later emitted. A donor tied with several reference utterances
holds one guess for each.

```mermaid
flowchart LR
    Pair["Reference row and donor row"] --> Compare{"Compare source order and timing"}
    Compare -->|Reference first by convention| Row["Consume the typed reference row"]
    Row --> Emitted["EmittedReference with source and output ordinals"]
    Emitted --> Guess["OrderGuess retained for the donor"]
    Compare -->|Donor advances| Hold["Keep the same reference event at its frontier"]
```

An untimed line whose run anchors do order it against the other source is
placed by rule and records nothing; strict merges refuse the unresolved case.
Section placements made under the flagged policy are `DraftOrderReview`
records, because a marker is not an output utterance. None of these records
are generated transcript comments, and successful model validation does not
settle their ordering. See the [user guide](../chatter/user-guide/merge.md)
for this distinction.

A selected donor is bound by walking the original and selected lines in
step. Each original utterance consumes the selected children naming that
parent. Each original header consumes the matching selected header at that
same boundary. Body headers between the same timed utterances share one
stored bracket. A following timed utterance resolves the pending run, or the
end of the original resolves it with no following start.

Selection, timed gem admission and source ordering borrow `ErrorFreeLines`
from their source documents. A row carries an `ErrorFreeUtterance`, and a
header carries its original `HeaderLine` borrow. The merge can identify the
exact gem markers and distinguish an empty terminal slot from a written
interval before it copies the row. A retained reference row copies every
tier. A donor row copies the same main tier and records any stripped
dependent tiers. The copy, origin and admitted interval travel together
into source ordering.

```mermaid
flowchart LR
    Input["DeferredTimingChatRef"] --> Lines["ErrorFreeLines"]
    Lines --> Header["Original header identity"]
    Lines --> Row["ErrorFreeUtterance"]
    Row --> Timing["Admit terminal interval or observe empty slot"]
    Timing --> Copy["Copy row and attach origin and timing"]
    Copy --> Frontier["Order using the retained interval or untimed run"]
    Header --> Frontier
```

Timed ordering can use a forward bracket, including one with a missing endpoint.
A reversed bracket retains both observed timestamps for the review. The
source-order policy uses the preceding utterance's start and the same retained
following start. It can still run when the timed bracket is reversed.

```mermaid
flowchart LR
    Original["Original rows and admitted intervals"] --> Bind["Bind selected rows and headers at each parent boundary"]
    Selected["Selected rows and parent coordinates"] --> Bind
    Bind --> Pending["Queue body headers sharing the preceding interval"]
    Pending --> Resolve["Resolve the run at the next timed row or end of source"]
    Resolve --> Bounds{"Previous end after following start?"}
    Bounds -->|Yes| Reversed["Retain reversed bracket for review"]
    Bounds -->|No| Forward["Retain forward bracket with available endpoints"]
    Reversed --> Frontier["Compare admitted source frontiers"]
    Forward --> Frontier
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
