# Merge Pipeline, Domain Types

**Status:** Current
**Last modified:** {{git-dates:page}}

This page describes shipped boundaries, not proposed Rust declarations.
The exact APIs live in `talkbank-transform`; the underlying CHAT vocabulary
comes from `talkbank-model`. See [Merge Architecture](merge-architecture.md)
for ownership and the [speaker-id guide](../chatter/user-guide/speaker-id.md)
for command usage.

## Where the types live

Structural merge types live in
`crates/talkbank-transform/src/transcript_merge.rs` and its submodules.
Speaker evidence, mappings and override records live in
`crates/talkbank-transform/src/speaker_id/`.
They reuse `ChatFile`, `SpeakerCode`, `ParticipantRole` and the model's
header types; they do not redefine those values.

The default donor strip policy removes `%wor`, `%mor`, `%gra` and `%pho`,
including the Phon companions `%phosyl`, `%phoaln` and `%phoint` that require
the removed `%pho` source. It preserves model-only `%mod` and `%modsyl`.
Explicit custom strip selections remain explicit: the `MergeDraft` to `Merged`
validation transition refuses an orphaned companion rather than certifying an
inconsistent output. The inserted utterance's receipt counts every tier
actually removed (`DependentTierPreservation::Stripped`).

## Designed vs shipped (quick map)

Older design names are not APIs:

| Earlier design name | Current representation |
| --- | --- |
| `RetainSet` | Merge entry points accept `&[SpeakerCode]` |
| `InsertedRole` | Override records use `InsertedRoleSpec` |
| `MappingAction` | Override records use `SpeakerAction` |
| `DecisionMode` | Override records use `OverrideMode` |
| Single shared inserted role | Schema-v2 `adult_roles` carries per-speaker roles |
| Two-state `Margin` | `ConfidenceMargin` also represents no information |
| Typed `MergeFlag` | Override flags remain `Vec<String>` |
| Universal session/operator newtypes | Override keys and operator fields remain strings |

A type with a similar name in the judgment submodule does not make every
override-file field validated through it.

## Structural merge states

`ReferenceIdx` and `DonorIdx` distinguish source utterance ordinals.
`MergeOrigin` identifies each emitted utterance's source; source fates also
account for utterances that were not emitted. Neither is a recording identity.

`SourceBoundDonorSelection` binds selection to its donor and to the reference
it will be merged into, once, in `bind(reference, original, selected,
parents)`. Its relative-order, timed gem-exterior and flagged-draft-order
attachments take no document: each describes coordinates of that bound
reference, and the merge functions read the reference from the selection, so
a policy cannot meet a reference it was not established for. The
selected-source API should retain these relationships rather than serialize
bare ordinals and reuse them with another document.

`SourceBoundDonorSelection::bind` takes each input as a
`DeferredTimingDocument`: a valid document (deferring nothing) or a
`DeferredTimingChatFile` from `ChatFile::validate_construction_deferring_timing`
(or `InvalidModel::into_deferred_timing` for a refusal in hand), valid
save for the untimed `@Media` and speaker timing findings it carries as
obligations. Its media obligation is a `DeferredMedia`: `UntimedLinked`
(E544's condition) or `LinkagePending` (an `unlinked` declaration whose
linkage the merged draft's timing decides: untimed, valid on its own, or
already timed by the merge tool, E552 on its own). The reference's and the selection's obligations travel into
the draft; the original's do not, since none of its content is output.

`MergeDraft` owns an assembled but unvalidated model and its inputs'
obligations: `pending_media_obligations()` (each a `MediaObligation` naming
its `MergeInput` and its `DeferredMedia`) and `timing_obligations()` (each
a `TimingObligation`: the input, its finding in input positions, and an
`ObligationPlacement`, either `Draft { previous, current }` in `OutputIdx`
or `LeftOut(turn)` when a turn is not in the output). `settle_media()`
discharges the media obligations by the declaration rule of
`media_timing::reconcile_media_timing` and records a `MediaSettlement`
whose `outcome()` is a `MediaSettlementOutcome`: `Linked { before,
evidence }` for a timed draft (its declaration linked; `evidence` is the
first timing bullet) or `StaysUnlinked` for an untimed draft whose
declaration is `unlinked`. `before()` and `after()` give both linkages as a
`MediaLinkage`, and `discharged()` the obligations. An untimed draft with an
`UntimedLinked` obligation pending or a linked declaration, or a
declaration that is not one usable `@Media` (`MediaLinkError`), is refused
and the obligations stand. Its other
edits are to an output utterance's end-of-line bullet, and every bullet edit
requires an existing parsed terminal bullet. An edit is a `TerminalEdit`: `Replace(bullet)`
records the assembled timing beside `TerminalBulletOutcome::Replaced` with the
new timing, and restoring the assembled timing removes that edit record;
`Withdraw` removes the bullet, for timing that cannot be repaired (a final
bullet past the end of the measured media, for example). The utterance's line
and words stay. The record keeps the assembled timing, even after an earlier
replacement, beside `TerminalBulletOutcome::Withdrawn`. A withdrawn bullet
cannot be set or withdrawn again: a draft edit never gives an utterance timing
it does not have. There are two routes:

- `repair_terminal_bullet(finding, turn, edit)` repairs a
  `SpeakerTimingFinding` of the draft by editing its `turn`
  (`FindingTurn::Previous` or `Current`); the target is that turn's output
  position, so a repair cannot touch an utterance its finding does not name.
  Target admission checks for an existing parsed bullet before the timeline
  walk. The walk stops at the finding's current turn and keeps the bound
  target for commit. A refused edit preserves the draft's parse evidence.
- `set_terminal_bullet(output, bullet, reason)` and
  `withdraw_terminal_bullet(output, reason)` edit output position `output`
  (an `OutputIdx`) for the caller's own reason.

Each record lives in its utterance's `OutputUtterance` receipt, with every
reason given since the assembled timing; `bullet_edits()` lists them in
output order, so a caller comparing the merge with its sources can explain
each timing the merge did not assemble, and why. This is not an acoustic
aligner.

`validate` consumes the draft. It refuses with
`MergeError::UndischargedObligations` (a `NonEmptyVec` of
`UndischargedObligation::Media` or `SpeakerTiming`) while an input obligation
is undischarged, and returns `Merged` only after model policy, including tier
alignment, accepts it. `Merged::media_settlement()` and
`Merged::timing_obligations()` keep the record. `Merged::report` yields `Reported`
after offering notices to the caller's sink. Consuming `Reported` into an
editable `ChatFile` relinquishes the validity boundary for future edits.
An unresolved draft-order review remains a review obligation even if the
assembled model passes validation.

## Lexical evidence and confidence

`JaccardScore` is derived internally from admitted multiset counts; it does
not expose the old proposed fallible scalar constructor.
Its display value is not a speaker-identity certificate.

`ConfidenceMargin` has three distinct states:

| Leading scores | State | Threshold outcome |
| --- | --- | --- |
| Both zero | `NoInformation` | Never meets the threshold |
| Both positive | `Finite` | Compare the ratio with the threshold |
| Positive winner, zero runner-up | `Unbounded` | Meets an admitted threshold |

`ConfidenceThreshold::new` admits finite values at least one; the default
is two. These rules avoid NaN/infinity sentinels and distinguish absence of
evidence from an uncontested positive match.

Identification requires anchor utterances in the reference and at least two
distinct donor utterance speakers. Stable score ordering preserves document
order for ties. Low confidence retains the report rather than discarding
the observed evidence. Absolute lexical support and input-admission failures
must remain distinct from a successful match report.

## Mapping syntax is not output admission

`MappingSpec` maps source speaker codes to `SpeakerAssignment::Drop` or
`Rename`; each rename carries its target and role information.
`parse_mapping_spec` rejects malformed entries and repeated source keys.
That does not establish full source coverage or unique target identities.

Currently, `apply_mapping_chat` passes speakers absent from the map through
unchanged, rewrites participant/ID headers, and serializes a newly assembled
model. It does not return a validated-output typestate. The string entry point
`apply_mapping` parses and validates its input first; that must not be confused
with a fresh validation of the transformed output.

## 6. Schema versioning policy: strict refuse with clear error

The override module's `CURRENT_SCHEMA_VERSION` is two.
`OverrideFile::read_or_default` returns a default document for a missing path,
rejects other I/O or TOML failures, and refuses unsupported schema versions.
That helper's missing-file behavior is not a universal CLI replay policy.

Schema-v2 rename entries need their own `adult_roles` entry when converted
to an in-memory mapping. Override score fields remain scalar wire values:
they are not automatically the checked `JaccardScore` type.

`OverrideFile::write` serializes to a sibling `.toml.tmp` path and renames it.
This is not a multi-writer transaction or a promise of crash-durable storage.
Session entries use a `BTreeMap` for deterministic key order.
The public record still has separate engine and optional judgment fields;
their documented coupling is not enforced by an enum at this boundary.

## Evidence limits

Reference-corpus controls and boundary tests exercise finite lexical, mapping
and serialization cases. Deterministic preparation tests do not exercise an
external judgment provider. Authored context labels do not establish participant
facts or consent, and header age fallback does not choose the intended child
in a multi-age session.

See [Test Plan](merge-test-plan.md) for test ownership. No type or local test in
this chapter establishes common-media provenance, corpus acceptance or
publication authority.
