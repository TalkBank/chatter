# Migrating to Chatter 0.35

**Last modified:** {{git-dates:page}}

This guide covers changes from 0.34.0 to 0.35.0. Check the
[release page](https://github.com/TalkBank/chatter/releases) for published
artifacts. If upgrading from an earlier version, apply the
[0.34 migration guide](migration-0.34.md) first. Pin one exact tag or commit
across the CHAT library crates and rebuild dependent applications.

The release has one theme: the four Phon companion tiers follow the
[Phon CHAT tier specification 1.0 draft at c9fc8966](https://github.com/speechmetrics/phon-chat-tiers/blob/c9fc896612fe251e4b147e32e1a8c97904335f83/spec/phon-chat-tiers.md),
under their canonical names only. The [Phon Tiers](../chat-format/phon-tiers.md)
chapter is the reference for the rules, the rule to code table, the per-file
verdicts on the specification's examples and the
[known differences from the specification](../chat-format/phon-tiers.md#known-differences-from-the-specification).
This page lists what to change.

## Linked omissions

A linkage such as `how_(about)` may contain a wholly omitted component
when at least one component is pronounced. `Word::parts()` reports that
component as `PartMaterial::Omitted(text)`. Update exhaustive matches on
`PartMaterial`. Use `spelling_of_word()` to retain written text and the
material variant to distinguish components that contributed no sound.
Use `0how_about` for a fully omitted linkage in standard CHAT.

`PartMaterial` now takes the type of its spelling instead of a lifetime:
`WordPart::material()` returns `PartMaterial<&str>`. Replace
`PartMaterial<'a>` in your own signatures with `PartMaterial<&'a str>`;
the variants and patterns are unchanged, and `is_pronounced()` answers for
`Spoken` and `Repeated`.

`Word::parts()` returns `Result<WordParts, WordPartsRefusal>` (was
`EmptyWordPart`). Match `WordPartsRefusal::EmptyPart(empty)` where you read
`empty.part()`, and handle `WordPartsRefusal::NothingPronounced`: a linkage
whose every component is omitted, such as `(how)_(about)`, is refused
there. A `WordParts` therefore always holds at least one pronounced part,
and code that checked for one after calling `parts()` can drop the check.

## Retaining parse and validation evidence

`ErrorFreeChatFile::validated` and
`talkbank_transform::parse_error_free_validated` return
`ErrorFreeChatFile<ValidChatFile>`. Read the retained validation record through
`validation()`, including its policy, transcript name and findings. Parsing
warnings remain available through `warnings()`.

The optional-validation entry points `parse_and_validate`,
`parse_and_validate_with_parser`, `parse_and_validate_named` and
`parse_file_and_validate` return `ParsedChatFile`. Match its `Parsed` and
`Validated` variants when a consumer needs phase-specific capabilities, or use
its shared read-only accessors. `validation()` returns the retained record when
validation was requested.

Admitted owners expose read-only access. `document_mut` and `DerefMut` are
removed from `ErrorFreeChatFile`. Consume `into_editable()` to obtain
`ChatFileEdit`, or use `edit_copy()` for an independent candidate that copies
the model and input parse warnings.

The in-place language-switch, language-retagging and retrace-joining functions
take `&mut ChatFileEdit`. Complete mutations through `edit.admit()` before
calling a sealed reader or writer. This returns
`ErrorFreeChatFile<EditedChatFile>`, or a `RefusedChatEdit` that retains the
candidate and its first recovery site. `into_editable()` on a refusal permits
correction and another admission attempt.

`media_timing::reconcile_media_timing` consumes a `ChatFileEdit` too, and
completes it. A timing transform's result cannot be validated before the
transition, since fresh timing beside `@Media: ..., unlinked` is the
contradiction (E552) the transition removes, so the transition takes the edit
in progress, not an admitted owner:

```rust,ignore
let mut edit = valid.into_editable();           // or `owner.edit_copy()`
add_timing(&mut edit);                           // `&mut ChatFileEdit` derefs to `&mut ChatFile`
let state = reconcile_media_timing(edit)?;       // `unlinked` consumed when timing exists
let written = state.validate(rules, &errors, name)?;
```

`MediaTimingState::validate` is the completed edit's construction validation.
A refusal is a `MediaTimingError`; its new `UnreadableContent` variant names a
line the edit left that did not parse. That refusal happens at run time. A
recovered parse cannot open an edit, since only an admitted owner can, but
`ChatFileEdit` lends `&mut ChatFile` (`DerefMut`, `document_mut()`), so a
mutation can put an unreadable line into the edit, and an edit reopened
from a `RefusedChatEdit` already holds one. `ChatFileEdit::admit` is the
check that refuses it; no type rules it out before then. Open the edit with
`ValidChatFile::into_editable()` (new), `ErrorFreeChatFile::into_editable()` or
`edit_copy()`, or `PendingTimingChatFile::edit_copy()` (new: an independent
plain edit for a producer that attempts the timing more than once; it
completes through complete validation, never through the snapshot's
obligation). A raw `ChatFile` released by `into_unchecked()` or built with
`ChatFile::new` reaches an edit only by validating first, which a timed result
still marked `unlinked` cannot do; keep the edit owner through the transform.

Completed edit admission withdraws source parse health, alignment metadata and
diagnostics. `validated(policy, sink, name)` on the
edited payload performs construction validation and retains the resulting
`ValidChatFile`. Consumers that require computed relationships use that record.
The original parser's warnings remain input observations across these phases.

CHAT/JSON writers, rewrite admission, merge, speaker mapping and rediarization
borrow the sealed `ErrorFreeDocument` capability from admitted owners. Draft
models provide low-level editing and observation access. The
[pipeline graph](../architecture/transform-pipeline.md#parse--validate) shows
completion, refusal, repair and construction validation.

### Rejected records and source-method fixtures

`ValidationFailure::into_unchecked` withdraws runtime evidence before raw
mutation. `into_rejection` returns `RejectedChatFile` or the retained intrinsic
tool failure. Read `validation_failure()` before consuming `plan` against the
original model and findings. The resulting `PlannedChatRepair<Plan>` owns the
matching draft. Consume `apply` to edit and complete recovery admission.
The tuple-returning repair exit is removed. Planner and application errors
abort their local attempt. `ReplacementFailure::Edit` retains a refused
completed repair. The edited
owner supports model-only `validate_with_policy` and
`validate_for_timing_regeneration`, both using construction preparation.

A refusal that showed only invalidity, such as a linked transcript with no
timing (E544), is consumed straight into timing regeneration admission:
`ValidationFailure::classify` splits a refusal by reason, and only its
`ClassifiedFailure::Invalid(InvalidModel)` arm has
`InvalidModel::into_timing_regeneration`, which keeps the observed parse
provenance and never releases an unchecked `ChatFile`. An incomplete parse or
a tool failure is the other arms, so the transition cannot be called on
them. Prefer it to the older
`into_unchecked()` then `ChatFile::validate_for_timing_regeneration` sequence.
That sequence still admits (the generic route now checks an unknown-provenance
utterance as a construction, as `validate_construction` does), and a recorded
parser recovery still refuses on both.

`ValidationFailure::into_shared` retains an immutable shared rejection record.
`SharedValidationRecord<State>` supplies common read access for accepted and
rejected states through their distinct aliases. Consumers borrow retained
findings and computed relationships.

For raw producer-method tests, `ChatFile::review_with_policy` returns
`ModelReview` or a retained internal failure. `into_uncomputed` returns the same
raw input with validation computations withdrawn. It retains the original
source health and coordinates. `into_diagnostics` consumes only the findings
and avoids an extra model traversal. The shared fixture harness uses these
transitions to eliminate its second parse.

### Diagnostic observations and raw release

Use `file.observe_validation(policy, sink, name)` to retain a source model
through either validation outcome. The returned
`ErrorFreeChatFile<ValidationAttempt>` exposes `validation_result()` and can be
consumed through `into_validation_result()`. Its accepted branch contains
`ValidChatFile`; its rejected branch contains `ValidationFailure`. Both retain
input parse warnings and immutable model access.

The default parse owner's `into_document()` and `ValidChatFile::into_unchecked()`
withdraw source parse health, alignment metadata and findings. Keep the immutable owner for source-based
diagnostics. Use construction validation after editing a released raw candidate.

### Async model-validation input

With the `async` feature, `validate_async` and `validate_with_rules_async`
consume `ValidationInput`. Pass `file.into()` from either a raw `ChatFile` or
an immutable default parse owner. The opaque input permits only validation
operations and transfers the existing model into the blocking task without
copying it. These model-only operations retain model findings. Consumers needing
input parse warnings keep that separate record before transfer.

Pending timing input is immutable. Replace mutation of a
`PendingTimingChatFile` and its timing-only `discharge` call with a consuming
`into_editable` transition. Modify `TimingRegenerationEdit::document_mut`, then
call `complete(&sink)`. The operation retains the original transcript name,
completes recovery admission and runs construction validation. Match complete
or fresh pending admission on success and `TimingRegenerationFailure` on
refusal. The library-usage chapter illustrates all outcomes.

## Constructing GRA tiers

`GraTier::new_gra(location, relations)` takes
`NonEmptyVec<GrammaticalRelation>`. Use `NonEmptyVec::new(first, remaining)`
with an available first relation, or `NonEmptyVec::try_from(relations)` at
an input boundary. Read the number of relations through `relation_count()`.
Both parser backends start `GraLowering` with the first relation's outcome
and record the remaining outcomes before finishing.

JSON keeps the existing relation array and requires at least one item.
An empty array is refused during import. A malformed CHAT tier still
follows the source-preserving recovery path.

## Constructing SIN tiers

`SinTier::new` takes `NonEmptyVec<SinItem>`. A `SinGroupGestures` takes
`NonEmptyVec<SinToken>`. Give `NonEmptyVec::new` its first member and the
remaining members, or admit an existing vector with `NonEmptyVec::try_from`.
Use `SinGroupGestures::into_tokens()` to move the nonempty token sequence.
Read the tier population with `SinTier::item_count()` and iterate its
`items` normally. Model JSON uses the same arrays and requires at least
one item per tier and at least one gesture token per group.

## Reading supplied word timing

A `%wor` entry for a canonical `xxx`, `yyy` or `www` is the optional slot
of an untranscribed stretch, and is no longer a word anywhere in the
model. All three markers are one class: none is a word slot, none is
offered to an aligner, and each binds only a written marker of its own
kind.

The names in the first column existed only in development builds of 0.35.
Replace each with the second column:

| Old name | New name |
| --- | --- |
| `WorItem::Unintelligible { bullet, location }` | `WorItem::Untranscribed(stretch)`, an `UntranscribedStretch<Box<Word>>`: `stretch.bullet()`, `stretch.word().location`, `stretch.kind()` |
| `WorTier::unintelligible_stretches()` | `WorTier::untranscribed_stretches()` |
| `CorroboratedWorTimings::unintelligible_stretches()`, `CompleteWorTimings::unintelligible_stretches()` | `untranscribed_stretches()` on both |
| `WorUnintelligibleStretch` | `WorUntranscribedStretch`, with a new `kind()` |
| `WorSlotMembershipPolicy::is_unintelligible_stretch(word)` | `WorSlotMembershipPolicy::is_untranscribed_stretch(word)`, true for `xxx`, `yyy` and `www`. The old name is removed, not kept as a narrower answer. For one kind, read `untranscribed_stretch(word)` and match its `kind()` |
| `WorSlotMembershipPolicy::unintelligible_stretch(word)` | `WorSlotMembershipPolicy::untranscribed_stretch(word)`, returning `Option<UntranscribedStretch<&Word>>` |
| `WorUnintelligiblePlacement` | `WorUntranscribedPlacement` |
| `WorTimingDrift::unintelligible_placement()` | `WorTimingDrift::untranscribed_placement()` |
| `WorTimingSidecar::UnplacedUnintelligible` | `WorTimingSidecar::UnplacedUntranscribed` |
| JSON item `"kind": "unintelligible"` | `"kind": "untranscribed"`. Import still reads the old kind |
| JSON alignment `"kind": "unplaced_unintelligible"` | `"kind": "unplaced_untranscribed"` |

- `WorItem` has a third variant, `Untranscribed(stretch)`, holding an
  `UntranscribedStretch<Box<Word>>`: the marker as written, read with
  `stretch.word()` and `stretch.bullet()`. `stretch.kind()` is the closed
  `UntranscribedStatus`: `Unintelligible` (`xxx`), `Phonetic` (`yyy`) or
  `Untranscribed` (`www`). A form or language marker or a part-of-speech
  tag on the marker (`xxx@s:spa`, `yyy$n`) stays on that word and does not
  make it a lexical word. Add an arm to every exhaustive match.
  `WorTier::words()` and `word_count()` return lexical words only, so code
  that read a written `xxx`, `yyy` or `www` there must read
  `WorTier::untranscribed_stretches()`, which yields each stretch's
  `Option<&Bullet>`, or match the variant for its kind.
- `WorItem::Word` holds a `WorWord` (was `Box<Word>`). Read the word
  through it as before: `WorWord` dereferences to `Word`, so
  `word.cleaned_text()` and `word.inline_bullet` are unchanged, and
  `WorItem::as_word()` and `WorTier::words()` still return `&Word`. Take
  the word out with `WorWord::into_word()`. A `WorWord` cannot be built or
  changed directly: replace `WorItem::Word(Box::new(word))` with
  `WorItem::from_word(word)`, and replace mutation through
  `&mut WorItem::Word` with `WorTier::rewrite_words(|word| ...)`, which
  takes each lexical word and admits what the closure returns.
- Build tier items from words with `WorItem::from_word(word)` or
  `WorTier::from_words`; both file an `xxx`, `yyy` or `www` as the
  stretch. Model JSON writes it as `{"kind": "untranscribed", ...}` with
  the same fields a `word` entry has (its time is `inline_bullet`, its
  kind the word's `untranscribed` field). Import still reads an older
  `{"kind": "word"}` entry holding a marker as the stretch, and refuses an
  `untranscribed` entry whose word is not one of the three markers.
- `CorroboratedWorTimings::slots()` and `CompleteWorTimings::slots()` are
  word slots only. A bound stretch is read from
  `untranscribed_stretches() -> &[WorUntranscribedStretch]`, whose
  `interval()` is the time of that stretch, whose `kind()` is the marker
  and whose `main_word()` is the main-tier marker. A stretch has no slot
  index and is in no adjacency or hull, and an untimed one does not reject
  complete word timing.
- `CountMatchedWorTimings::pairs()`, `main_display_texts()`,
  `main_display_words()` and `slot_count()` cover words only.
- Positional alignment metadata counts words. `Positional { count }` and
  the `main_wor` and `wor` unit inventories are the same whether the
  sidecar writes a marker's slot or omits it.
- `WorSlotMembershipPolicy::untranscribed_stretch(word)` returns the
  proof, `Option<UntranscribedStretch<&Word>>`, for the main-tier words
  that have this slot, and `is_untranscribed_stretch(word)` the plain
  answer; `admits(word)` stays false for them. The proof is made by
  `UntranscribedStretch::admit`, the same function that decides a `%wor`
  item, so a word is a stretch on both tiers or on neither.
- To write a time for a stretch, set `Word::inline_bullet` on the
  main-tier `xxx`, `yyy` or `www` before `MainTier::generate_wor_tier()`.
  The generated tier carries the bare marker of that kind and that
  bullet. A marker with no time generates no slot, so output for files
  that time none is unchanged.
- A written marker binds only a main-tier marker of its own kind. `xxx`
  written where the main tier has `yyy` is `unplaced_untranscribed` with
  reason `unmatched`; the tier stays valid.
- A `%wor` tier that writes `yyy` or `www` as an item used to count it as
  a word, so its counts drifted from the main tier's. It now binds as a
  stretch and the tier is positional. `yyy` and `www` were never word
  slots on the main tier, so no word timing changes.

Consumers of alignment JSON should handle `unplaced_untranscribed` with
`reason: "ambiguous"` or `"unmatched"`. This outcome preserves the
original sidecar and grants no timing slots.

## Reading gem transitions

`GemEvent::Opened(begin)` now holds both prior same-label and simultaneous
range evidence. Migrate a former `NestedBegin` match to
`begin.prior_same_label()`. A call to `begin.overlap()` supplies the two
still-open locations behind E555. The `Closed(GemPair)` event still owns
each matching begin and end.

## Constructing WOR separators

Construct `WorItem::Separator { marker, location }` with a `WorSeparator`
from `model::dependent_tier::wor`. Its variants are `Comma`, `Tag`, and
`Vocative`. Call `marker.as_str()` for the written glyph.

Valid JSON retains the `text` key and the same glyph strings (comma,
`„`, and `‡`). JSON import refuses all other separator strings. re2c now
reports E316 for main-tier-only separators in a `%wor` body.

## Source-coordinate library APIs

`FragmentSource::coordinates_at(input_start)` admits a reusable
`FragmentCoordinates` value. Retain it for synthetic model rebasing through
`coordinates.rebase(model)` and clipped diagnostic projection through
`coordinates.project_span(span)`. These replace `rebase_from` and
`project_span_from`. Producer-range overflow is reported during coordinate
admission as `FragmentCoordinateError`. Model rebasing reports
`FragmentRebaseError::OutsideInput`.

The native `talkbank_parser_re2c::parser` helpers `parse_chat_file`,
`parse_chat_file_streaming`, `parse_chat_file_to_model` and
`parse_participants_header` now return `ParseOutcome`. Match `Parsed` or
`Rejected` before reading the result. The shared `ChatParser` entry points
carry this outcome through their existing interface. A lexer coordinate
failure rejects before model lowering and reports an internal diagnostic
through reporting entry points.

## Files that use the x-prefixed tier names

0.34.0 accepted `%xmodsyl`, `%xphosyl`, `%xphoaln` and `%xphoint` as aliases
of the canonical names and wrote the x-prefixed spelling itself. 0.35.0
treats them as custom tiers.

| | 0.34.0 | 0.35.0 |
| --- | --- | --- |
| `%xphosyl` and the other three x-prefixed labels | Parsed and validated as Phon tiers | Custom tiers: text preserved, no Phon check, warning W111 on each |
| `%phosyl` and the other three canonical labels | Parsed and validated; written back with the x prefix | Parsed, validated and written back as written |

To migrate a file, rename the four labels (`%xmodsyl` to `%modsyl`,
`%xphosyl` to `%phosyl`, `%xphoaln` to `%phoaln`, `%xphoint` to `%phoint`)
and validate it. Nothing renames them automatically. A file that 0.34.0 wrote
back carries the x-prefixed labels even if its input did not. After the
rename the content is held to the pinned specification's rules, so expect the new
diagnostics in the next section. Phon's own checker still applies the rules
to the x-prefixed names; until a file is migrated the two tools report
different things for it.

## Diagnostics a validator will notice

The following historical comparison used the specification examples on 0.34.0
and an early 0.35.0 candidate. The 0.34.0 result for the one-sided pause is
recorded in [the specification update](https://github.com/speechmetrics/phon-chat-tiers/pull/18).
Current executable examples live in Chatter's authored specs and reference corpus.

| Example | 0.34.0 | 0.35.0 |
| --- | --- | --- |
| `valid-syl-intonation-group.cha` | E316 (four times), E600 | accepted |
| `valid-syl-tone-number.cha` | E740, E741 | accepted |
| `invalid-1-5-source-tier-missing.cha` | accepted | E771 |
| `invalid-1-6-pause-inside-group.cha` | accepted | E772 |
| `invalid-2-1-empty-side.cha` | E741 | E601 naming rule 2.1 |
| `invalid-2-1-mark-column.cha` | accepted | E601 naming rule 2.1 |
| `invalid-2-5-word-count.cha` | E727, E728 | E727 |
| `invalid-2-6-source-tier-missing.cha` | accepted | E771 |
| `invalid-2-7-pause-inside-group.cha` | accepted | E772 |
| `invalid-2-8-one-sided-pause.cha` | E734 | E774, E734 |
| `invalid-3-1-missing-bullet.cha` | E601, E600, E316 | E601 naming rule 3.1 |
| `invalid-3-4-two-ms-overlap.cha` | accepted | E743 |
| `invalid-3-7-source-tier-missing.cha` | accepted | E771 |
| `invalid-3-8-pause-inside-group.cha` | accepted | E772 |

In general:

- A companion tier without its source tier is E771; one whose source has a
  pause inside a phonetic group is E772. Either is the only Phon diagnostic
  for that tier.
- A `%phoaln` whose `%mod` and `%pho` hold a pause at different positions,
  or a pause on one of them only, is E774 (rule 2.8), and is then the only
  `%phoaln` diagnostic: E727, E740 and E741 are no longer reported for the
  slots after such a pause, and its alignment `status` is `refused`. 0.34.0
  gave such a pause a slot of its own and checked the words after it.
- A companion tier whose text does not match its grammar is one E601 from
  validation, with the rule number in the message, and nothing follows it.
- A source word that does not form phones under D8 is E773 on the source
  tier, once.
- When parse recovery or unknown parse provenance withholds trust in a
  companion tier or one of its sources, the comparisons with the source are
  skipped and one E600 warning per companion says so. `%phoint` now reports
  it, and all four tiers use one condition: the companion and every source
  tier it names are parsed. `%phoaln` beside a missing source is E771 alone.
- After parse recovery that warning names each recovered tier itself
  ("%pho tier", or "%mod tier and %pho tier") and marks that tier's line.
- A timed pause in minutes and seconds needs a dot: `(1:3.)` and `(1:3.5)`
  are pauses, `(1:3)` is not, on any tier. See
  [the Phon Tiers chapter](../chat-format/phon-tiers.md).
- A companion tier with no body at all is reported by its grammar rule
  (E735, E739, or E316 for `%phoint`) and by E756. E316 naming rule 3.1 has
  no other meaning.
- E728 no longer exists. Replace `--suppress E728` and any match on
  `ErrorCode::PhoalnPhoCountMismatch` with E727 and
  `ErrorCode::PhoalnSlotCountMismatch`.
- `%phoint` intervals may overlap the previous interval by 1 ms and no more,
  across group boundaries; gaps are allowed.
- The minor intonation-group mark `|` is accepted inside a word on `%mod` and
  `%pho` by both parser backends.
- With the default (Tree-sitter) backend, a malformed `%com`, other text
  tier or custom `%x` tier no longer silences the
  alignment checks of its utterance. 0.34.0 reported E316 for the line and
  E600 warnings saying the `%mor`, `%pho` (and other) comparisons were
  skipped; 0.35.0 reports E316 and runs them, so a count error that was
  hidden (E705, E715, E733 and the like) is now reported. The re2c backend
  already behaved this way.
- The E316 message for an unreadable `%mor`, `%gra`, `%pho`, `%mod`, `%sin`
  or `%wor` body reads `failed to parse %gra tier content` under both
  backends. Match on the code, not the message.
- **Unchanged:** a pause on `%mod` or `%pho` that the main line lacks is
  E734 or E715, as before; the specification now agrees that a pause belongs
  on the main line, `%mod` and `%pho` alike. See
  [the Phon Tiers chapter](../chat-format/phon-tiers.md#a-pause-on-every-tier-or-on-none).

## JSON

Use the current transcript envelope with `lines` as its sole root field.
A top-level participant cache, recovery field or other extra key is
malformed input. A file-level record inside the line sequence remains a
typed refusal.

- The code array of a mixed or ambiguous word-language marker has at least
  two elements. Valid markers retain the same array and authored order.
- `alignments.modsyl`, `alignments.phosyl` and `alignments.phoaln` are
  objects tagged by `status`. Read `status` first:

  | `status` | Other fields | Meaning |
  | --- | --- | --- |
  | (field omitted) | | No such tier in the utterance |
  | `skipped` | | The tier and every source tier it names are parsed, and parse recovery or unknown provenance withholds trust in one of them. Decided first: it holds even when the tier also breaks a rule |
  | `refused` | | Otherwise, a presence, group-pause, pause-position (`%phoaln`) or grammar rule stopped the tier (this includes a tier kept as raw text and a missing source tier) |
  | `source_unavailable` | | Otherwise, the tier is grammatical and a source tier is kept as raw text or holds a word that fails D8 |
  | `aligned` | `pairs`, `count_mismatch` | Otherwise. The pairing rows; `count_mismatch` is `null`, or `{"words": .., "source_words": ..}` (`modsyl`, `phosyl`) or `{"words": .., "source_slots": ..}` (`phoaln`) |

  A consumer that read `pairs` directly must go through `status == "aligned"`.
  A consumer that read `errors` reads `count_mismatch` for the two counts,
  and gets the diagnostic itself (E725, E726 or E727) from validation.
  A `%phoaln` surplus word is a row whose `source_index` and `target_index`
  are both null. For `modsyl` and `phosyl`, row `n` binds word `n` to source
  item `n`; a document with any other row there is rejected on input, as are
  equal counts in `count_mismatch` and counts that disagree with the rows.
  Absence is omission only: `{"status": "absent"}` is rejected on input, and
  so is any key an outcome object does not define.
- `UnparsedModsyl`, `UnparsedPhosyl`, `UnparsedPhoaln` and `UnparsedPhoint`
  reject, on input, a `source` line that does not carry their own tier's
  label, and a `source` holding a line break that is not a CHAT continuation
  (a line break followed by a tab). Their schema definitions are
  `RetainedModsylLine`, `RetainedPhosylLine`, `RetainedPhoalnLine` and
  `RetainedPhointLine`.
- A `%pho` or `%mod` word that is empty or holds a space, a tab, a line
  break, a group delimiter or the bullet delimiter is rejected on input.
- `PhoalnTier`, `PhointTier`, `WordAlignment`, `PhointGroup` and
  `PhoneInterval` objects reject unknown keys on input.
- The text-tier recovery variant `UnparsedText` (`{"label", "raw"}`) is
  removed; an unreadable free-text tier is `{"type": "UnreadableText",
  "data": {"label": "com"}}`, with no text. 0.34.0 JSON holding an
  `UnparsedText` is rejected on input; regenerate it from the CHAT file
  after repairing the tier.
- `chatter convert from-json`, and any reader of `ErrorFreeChatFile`, rejects
  a document holding an unparsed header or structured tier or an
  `UnreadableText` marker, naming the first (`lines[6].dependent_tiers[0]
  (%mor) did not parse`). A refused Phon companion is accepted and written
  back unchanged.
- The schema definition `SylTier` is now `ModsylTier` and `PhosylTier`, of
  the same shape.
- `PhoTier` and `SylTier` objects no longer carry `tier_type`; the enclosing
  dependent-tier variant is the identity, and a redundant `tier_type` is
  rejected on input.
- The interval tier's tag is `Phoint`. JSON written by 0.34.0 with `Xphoint`
  is rejected; regenerate it from the CHAT file.
- An alignment pair side that is empty, holds a space, a line break, a mark
  or a group delimiter, or mixes `∅` with other text is rejected on input.
  The schema names the side `AlignmentSegment`.
- A phonological group of `%pho` or `%mod` with no word (an empty array
  among a tier's `items`) is rejected on input. Chatter never wrote one.
- Phon tier bodies no CHAT line can produce are rejected on input: an empty
  or space-holding `%modsyl` or `%phosyl` word, a `%phoaln` word with no
  pairs, a `%phoint` group with no phones, and a `%phoint` timed-element
  text that is empty, holds a space or the bullet delimiter, or is `/`.
- An underline marker's payload is one shape, an empty object, in a word
  (`underline_begin`, `underline_end`) and at main-tier level; the schema
  definition is `UnderlineMarker`. The `++` linker's tag is
  `{"type": "other_completion"}`; `quick_uptake` is rejected on input.
  Regenerate JSON that used an earlier spelling of either from the CHAT file.
- In a speaker-identification attempt record, the input failure kind
  `unparsed_id` is removed, because an error-free input holds no unparsed
  `@ID`, and `unreported_recovery` is added. A reader that matches the kinds
  drops the first and adds the second.
- The schema's `$id` is unchanged (`v0.1`) although these shapes changed;
  do not use the `$id` to tell 0.34 documents from 0.35 documents.

## Files with parse errors

A file whose parse reports an error can still be validated and inspected,
but nothing writes from it any more: every command that writes a
transcript, model JSON or a report computed from one refuses it with a
message saying it has parse errors and must be fixed first. `format` and
`convert to-json` already did; `experimental transform redact`,
`language-runs`, `retag-language`, `join-retrace`, `inspect overlaps`,
`inspect linkers`, the language server's formatting and
`talkbank/filterDocument` now do too. `fix` still repairs a clean utterance
in such a file: it splices the source and never writes a model. A script
that ran one of these over damaged files must repair the files first (the
validator lists the errors).

A free-text tier (`%com`, `%eng`, the other standard text tiers, `%x`
tiers) whose body holds a U+0015 that opens no media bullet (or, on `%com`,
no `%pic` reference) is reported once, as E316 at that character, by both
backends; E330 is no longer reported for such a body. Match on E316.

## Rust API

### Whole-file parsing and editing

`ChatParser::parse_chat_file` returns `ParseOutcome<LenientChatFile>`.
The parsed owner exposes a `ReadOnlyChatFile` view, including recovery
records. Consume `LenientChatFile::into_editable()` to obtain a `ChatFile`
when the parse has no recorded recovery. Handle the returned refusal when
source repair and a fresh parse are required. Existing admitted parse and
validation owners retain their phase-specific editing transitions.

Read a file's lines through `lines()` and edit an editable file through
`lines_mut()`. A rebuild of the whole list uses `edit_lines`; `map_lines`,
`try_map_lines`, `flat_map_lines`, `try_flat_map_utterances` and
`with_lines_where` are removed. A header line is
`Line::Header(HeaderLine)` with `header()` and `location()` accessors.
Handle `Line::Unreadable` and `Line::Record` when matching all line variants.

To show a person a model that no validation accepted (a recovered parse, a
draft, a refused edit), call `unvalidated_text()`. It is on `ChatFile` and
on every `ReadChatFile` owner, a parse's `ReadOnlyChatFile` view included,
and returns `UnvalidatedChatText`: the text of the model's lines, typed as
diagnostic text.

```rust,ignore
let text: String = file.unvalidated_text().into_unvalidated_string();
file.unvalidated_text().write_unvalidated(&mut formatter)?;     // any `fmt::Write`
```

`UnvalidatedChatText` has those two named routes out and no other. It does
not implement `Display` (so there is no `to_string()` and no
`format!("{}")`), `WriteChat`, `Deref<Target = str>`, `AsRef<str>` or
`Into<String>`, so it cannot become text, or be passed where valid CHAT is
expected, without one of those names at the call. Use it
in place of a loop over `lines()` calling `Line::write_file_line`. It is not
a writer: a file-level recovery record has no text and is not shown, and a
valid transcript is still written by `ValidChatFile`'s `WriteChat`.

Custom parser implementations implement `ParserBackend`. The shared
`ChatParser` implementation admits every fragment through `FragmentFindings`.
Application callers use `ChatParser` for the file and fragment entry points.
Whole-file lowering emits `DocumentLines` into `ParseFindings::parse`. The
funnel finishes CA omission normalization and retains it in the parsed file.
Custom backends consume the `SingleUtterance` from
`FragmentFindings::single_utterance` with `interpret_omissions`. It combines
document options with the caller's context and returns either the turn or
the location that needs CA context. Use `map_tier_container_spans` when the
backend needs to project the turn's container extents.

### Morphology construction

`PosCategory::new` and `MorStem::new` return admission results.
`MorWord::new` takes the admitted values. Build the complete feature sequence
with `MorFeatures::from_written` and pass it to `with_features`.
`MorWord::with_feature` is removed. The feature list owns its ordering rule,
including the final position of a keyed feature. Handle a refused sequence
before constructing the word. These are the currently implemented format
rules, described in the morphology chapter.

### Borrowing word content

Use `word.content()` or `contents.as_slice()` to borrow the ordered leaves.
`WordContents` dereferences to `[WordContent]`; the owned value yields its
leaves through `IntoIterator`.

### Word language markers

`WordLanguages::languages()` returns `&[LanguageCode]` borrowed from the
assignment. Iterate the slice directly. Collect references explicitly when
an owned container is needed.

`WordLanguageMarker::Multiple` and `Ambiguous` take
`MultipleLanguageCodes`. Use `MultipleLanguageCodes::try_from(codes)` when
you hold a vector of codes. Use `WordLanguageMarker::from_explicit_payload`
for the text following `@s:`, or construct `WordLanguageMarker::Explicit`
from an admitted `LanguageCode`. A resolved word and its metadata use the
same immutable ordered list.
For a code-switch span, read its own `CodeSwitchSpan` variant or get the
resolved assignment from `Utterance::resolve_languages`. The span-to-word
conversion is removed.

### Diagnostics and merge edits

Diagnostic severity comes from the diagnostic code's registry kind.
Construct a `ParseError` with its code, location, and context using the
current constructor signature. Call `severity()` to inspect its derived
severity. Presentation settings control which findings are shown.

`BulletEdit::outcome()` replaces `replacement()`. Match
`TerminalBulletOutcome::Replaced(timing)` for the new timing and
`TerminalBulletOutcome::Withdrawn` for a removed terminal bullet. In both
cases `BulletEdit::assembled()` returns the timing originally assembled for
the utterance, even if the bullet was replaced before it was withdrawn.

Call `MergeDraft::withdraw_terminal_bullet(output)` with the output utterance
ordinal to remove its terminal bullet. Handle the returned
`BulletEditError` for refused edits. The merge receipt exposes the
completed operations through `bullet_edits()`.
The output line keeps its origin and embedded timings when its terminal
bullet is withdrawn.

### Overlap closure

Every `ClosedRegion` now carries a matched opening and closing with the same
index. Its `Closure` field is removed. A bare close of a numbered opening is
represented by `EndFault::MissingIndex`; `RequiredCloseIndex` carries a
unique numbered candidate or reports ambiguity. In `inspect overlaps`, count
these in `stray_ends.missing_index`. The `open` field identifies the candidate
only when it is unique.

### Alignment and Phon APIs

Each field of `AlignmentUnits` is an `AlignmentUnitSequence`. Use `len()`,
`is_empty()` or `iter()` to read it. Its iterator yields each `AlignmentUnit`
by value. Resolve geometry against the producing tier when needed. JSON keeps
the existing arrays of index values. The parser assembles complete
`AlignmentSet` results directly.


| 0.34.0 | 0.35.0 |
| --- | --- |
| `AlignmentSet::modsyl`, `phosyl`, `phoaln` as optional alignments | `AlignmentSet::phon.modsyl`, `.phosyl`, `.phoaln`, each an `Option<PhonAlignmentOutcome<_>>`. `None` means the companion is absent. Use `aligned()` on a present outcome for the binding, or match `Skipped {}`, `Refused {}` and `SourceUnavailable {}` for the reasons binding stopped. |
| `%modsyl` and `%phosyl` rows as `AlignmentPair<MainWordIndex, PhoItemIndex>` | `SylBindings<ModItemIndex>` and `SylBindings<PhoItemIndex>`: `source_of(SylWordIndex)`, `bound_words()`, `count_mismatch()` (an `Option<SylCountMismatch>`: two counts, no diagnostic) |
| `%phoaln` rows as `AlignmentPair<MainWordIndex, PhoItemIndex>` | `PhoalnBindings`: `row(PhoalnWordIndex)` or `rows()` of `PhoalnRow` (read `model()` and `actual()`), `bound()` for the slots of the bound words, `words()`, `source_slots()`, `count_mismatch()` (an `Option<SlotCountMismatch>`) |
| `AlignmentSet::mod_` as `PhoAlignment` (targets `PhoItemIndex`) | `ModAlignment` (targets `ModItemIndex`); both are `PhonologyAlignment<I>`. The JSON is unchanged |
| `MorAlignment { pairs, errors }`, `new`, `Default`, `with_pair`, `with_error` and its `TierAlignmentAccumulator` implementation | Obtain the immutable result from `align_main_to_mor` or the utterance's completed metadata. Read `pairs()`, `pair_at(ordinal)`, `errors()` and role-specific `cardinality()` getters. JSON admission retains explicit imported rows and observes their populated-side counts once |
| `PhoAlignment { pairs, errors }` public fields, `PhoAlignment::new()`, `with_pair`, `with_error`, `Default` | `pairs()`, `errors()`, `into_errors()`, `target_of(MainWordIndex)`; only `align_main_to_pho` builds one |
| `TierAlignmentResult::push_pair`, `push_error`, `Default`, and `TierAlignmentAccumulator` | Immutable producer/wire results through `TierAlignmentResult`. Mutable accumulation is retired |
| `SinAlignment { pairs, errors }`, `new`, `Default`, `with_pair`, `with_error` | Read-only `pairs()` and `errors()` from native computation or explicit JSON admission |
| `PhonologyAlignment::pairs()` returning a slice | An owned-pair `ExactSizeIterator`, shared with MOR and SIN. Use model-owned `MainTierAlignment` for identity lookup. `target_of()` retains its ordinal-row semantics |
| `count_tier_positions_until(content, max_index, domain)` | Use `helpers::try_visit_mor_positions`, `try_visit_pho_positions` or `try_visit_sin_positions` to select a canonical borrowed position through `ControlFlow`. Its retained typed index belongs to that domain. Full `visit_*_positions` consumers retain unit callbacks |
| `PositionalAlignment<T>` and `positional_align()` | Use the actual tier's aligner or its utterance's completed relationship. Native count admission and compact row storage are internal |
| Implicit `AlignmentPair` index defaults and `AlignableTier::Source` | State both pair domains explicitly. Main-to-tier admission fixes its source as `MainWordIndex` and takes the tier's target domain |
| `PhonologyTierRef::Pho(&tier)`, `PhonologyTierRef::Mod(&tier)` | `Utterance::phonology_tier::<PhoSource>()` or `::<ModSource>()`, or `PhonologyTierRef::in_tier(&DependentTier)`; `align_main_to_pho` is generic over the tag |
| `Utterance::mod_tier()`, `pho_tier()` returning the first parsed tier of the kind | They return the first tier of the kind when it parsed, `None` when the first is kept as unparsed text. `Utterance::phonology_source::<S>()` is the one definition, shared with validation |
| `Utterance::pho()` and `sin()` cloned a complete tier | Borrow the stored tier with `pho_tier()` or `sin_tier()` |
| `Utterance::modsyl_tier()`, `phosyl_tier()`, `phoaln_tier()` returning the first parsed tier of the kind | They, and `phoint_tier()`, return the first tier of the kind when it parsed, `None` when the first was refused. `Utterance::phon_companion::<K>()` is the one definition, shared with the recorded outcome |
| Indexing `mod_tier().items` or `pho_tier().items` with a raw position | `Utterance::mod_item(ModItemIndex)`, `Utterance::pho_item(PhoItemIndex)`, `SylTier::word(SylWordIndex)` |
| A `%phoaln` row of two absent indices for a surplus authored word | `PhoalnRow::Surplus`; every other row is `PhoalnRow::Bound(PhoalnSlot)`, a slot being `Both`, or `ModelOnly` or `ActualOnly` for a word past the end of the other tier |
| `SylTier::words` and `PhoneInterval::phone` as `RecoveryText` | `SylWordText` and `PhointText`; `as_str()` is unchanged |
| `SylTier::words`, `PhoalnTier::words`, `PhointTier::groups` as `Vec` | `PhonTierBody<T>` (`Declared(NonEmptyVec<T>)` or `Empty`); read `items()` for a slice. The constructors still accept a `Vec` |
| `PhoWord::new(text)` infallible, `PhoWord::from(text)` | `PhoWord::new(text) -> Result<PhoWord, PhoWordError>`, or `PhoWord::try_from(text)` |
| `PhoGroupWords::new(Vec<PhoWord>)`, `From<Vec<PhoWord>>`, `is_empty()` (a `%pho`/`%mod` group `‹...›` could be built empty) | `PhoGroupWords::new(NonEmptyVec<PhoWord>)` or `PhoGroupWords::try_from(Vec<PhoWord>)`; read it through `words()`, the nonempty collection (it does not dereference to a slice). In JSON an empty group array is refused on read |
| `WordAlignment::pairs` and `PhointGroup::phones` as `Vec` | `NonEmptyVec`; read it as a slice, `into_vec()` to take the elements |
| `tokenize_syl_word`, `classify_syl_word`, `reconstruct_syl_word`, `is_pause_marker`, `SylToken`, `SyllableUnit`, `SylWordKind`, `SylPhone`, `PhonPause`, `SylWordError` | removed; the model keeps a syllabification word as text (`SylWordText`) |
| `SylTierType` | removed; the `DependentTier` variant states the kind |
| `AlignmentSet::collect_errors` returning Phon count errors and skipped warnings | `Utterance::validate` reports every Phon diagnostic; `collect_errors` returns none |
| `DependentTier::UnparsedPhoaln` and `UnparsedXphoint` holding an unparsed line | `DependentTier::Unparsed{Modsyl,Phosyl,Phoaln,Phoint}` holding `RefusedPhonTier<K>` (`K` is `ModsylRelation`, `PhosylRelation`, `PhoalnRelation` or `PhointRelation`); `raw()` is the line and `refusal()` says why |
| `parse_syl_content(&str) -> Vec<RecoveryText>` | `parse_syl_content(PhonBody) -> Result<NonEmptyVec<SylWordText>, SylContentError>` |
| `parse_phoaln_content(&str) -> Result<Vec<WordAlignment>, PhoalnParseError>` | `parse_phoaln_content(PhonBody) -> Result<NonEmptyVec<WordAlignment>, PhoalnParseError>` |
| `parse_xphoint_content(&str) -> Result<Vec<XphointGroup>, XphointParseError>` | `parse_phoint_content(PhonBody) -> Result<NonEmptyVec<PhointGroup>, PhointParseError>` |
| `PhoalnParseError::EmptyWord`, `EmptySegment` | removed; `Whitespace(PhonWhitespaceError)` and `InvalidSegment(AlignmentSegmentError)` |
| `XphointParseError::EmptyPhone` | removed; `PhointParseError::Whitespace`, `InvalidText`, `OffsetOutOfRange` are new |
| `AlignmentPair` (Phon) with public `source` and `target` strings | a closed enum; sides are `AlignmentSegment`, read through `source()` and `target()` |
| `ParseHealth` and `ParseHealthState` gates `can_align_modsyl_to_mod`, `can_align_phosyl_to_pho`, `can_align_phoaln`, `can_align_phoint_to_pho` | `ParseHealthState::can_bind_phon_companion(PhonTierKind)`; from a `ParseHealth`, ask `into_state()` first |
| Native CST `parse_pho_tier` returning `PhoTier` | `talkbank_parser::api::tiers::parse_pho_tier` returns `Result<PhoTier, PhoTierFailure>`. Document parsing also retains refused `%mod` lines. |
| Passing an owned `UnparsedTier` to `PhonTierKind::lower` | Pass an `ObservedTierLine` borrowed from the original source. `ObservedTierLine::for_parser` reports admission failures at the source location. |
| `ErrorCode::Xphoint*` | `ErrorCode::Phoint*` |
| `ErrorCode::PhoalnModCountMismatch`, `PhoalnPhoCountMismatch` | `ErrorCode::PhoalnSlotCountMismatch` |
| `XPHON_ERROR_CODES` | removed; `--suppress` has no groups, so nothing in Chatter needs the list. A caller that does builds it from the rule table: `PhonRule::phon_specific_codes()` is every code only a Phon check reports |
| `SylTier::prefix()` | removed with `SylTierType`; the `DependentTier` variant states the tier, and `PhonTierKind::prefix()` spells it |
| `UnparsedTier::new(location, source)` infallible | `UnparsedTier::new(location, source) -> Result<UnparsedTier, UnparsedTierError>`: one labelled tier line. A parser calls `UnparsedTier::retain(location, source, errors)` |
| `DependentTier::Unparsed{Mor,Gra,Pho,Mod,Sin,Wor}(UnparsedTier)` | the payload is `UnparsedStructuredTier<L>` (`MorLine`, `GraLine`, `PhoLine`, `ModLine`, `SinLine`, `WorLine`): build it with `UnparsedTier::try_into()` or `UnparsedStructuredTier::retain`; it dereferences to `UnparsedTier`, and `raw()` names the line |
| `DependentTier::UnparsedText(UnparsedTextTier)` holding the raw line of an unreadable text tier | `DependentTier::UnreadableText(UnreadableTextTier)`: `label()` and `location()`, no text. It writes no line |
| `ChatFile::validate_alignments()` | removed. Use `ChatFile::validate_with_alignment(errors, name)`, or `validate_with_policy` with `AlignmentValidation::IncludeTierAlignment`: full validation reports the same count errors (E705, E706, E714, E715, E718, E719, E720, E733, E734) and unknown-provenance warnings, with every other rule. Filter by code if only the counts matter |
| `SylTier` | `SylTier<R>`, `R` the sealed `SyllabifiedRelation` (`ModsylRelation`, `PhosylRelation`); aliases `ModsylTier`, `PhosylTier`. `DependentTier::Modsyl` holds a `ModsylTier`, `Phosyl` a `PhosylTier`; `kind()` and the written prefix come from `R` |
| writers taking `&ChatFile` or `ChatFile`: `serialize::to_chat_string`, `json::to_json_*`, `Rewrite::of`, `redact::sanitize`, `transcript_merge::merge_chat_files*`, `SourceBoundDonorSelection::bind`, `speaker_id::apply_mapping_chat`, `rediarize::rediarize` | the same functions taking `ErrorFreeChatFile`, or borrowing the sealed `ErrorFreeDocument` capability a valid owner lends (see [Retaining parse and validation evidence](#retaining-parse-and-validation-evidence)). Get one from `talkbank_transform::parse_and_validate` (and the other `parse_and_validate*` entry points, `parse_file_and_validate`, `parse::parse_strict`), from `ErrorFreeChatFile::admit(ParseProduct)`, or by deserializing model JSON. It dereferences to `ChatFile`. A recovered model has no route to a writer: report its diagnostics instead |
| in-place editors taking `&mut ChatFile` or `ChatFile`: `fix_s::rewrite_whole_utterance_language_switches`, `join_retrace::join_dangling_retraces`, `retag_language::retag_language`, `media_timing::reconcile_media_timing` | the first three take `&mut ChatFileEdit`; `reconcile_media_timing` consumes the `ChatFileEdit` and returns a `MediaTimingState` holding the completed edit. Open one with `into_editable()` or `edit_copy()` on an admitted owner |
| `UtteranceSplitPlan::for_morphology(&Utterance, ..)`, `for_word_timing`, `WordSpeakerSource::admit`, `WordSpeakerSplitPlan::admit` | the same taking `ErrorFreeUtterance`, from `ErrorFreeChatFile::error_free_utterances()`. To split an edited utterance, edit through `document_mut()` and take a fresh witness |
| `parse_and_validate*`, `parse_file_and_validate`, `parse::parse_strict` returning `ChatFile` | they retain immutable admission owners; raw release through `into_document()` withdraws source and computed runtime evidence |
| `SpeakerRewriteError::UnparsedID`, `RecordedInputFailureKind::UnparsedID` | removed: an error-free input holds no unparsed `@ID` |
| `ParseRefusal::Internal { product, failure }`, `ParseRefusal::ParseErrors(Box<ParseProduct>)` | `ErrorFreeChatFile::admit` produces `Internal(InternalRefusal)` and `ParseErrors(RefusedParse)`. Read the failed model through `InternalRefusal::document()` and its findings through `failure()`. `into_parts()` yields the optional boxed model and the original internal failure. `RefusedParse::into_product()` yields the completed parse product. |
| `ValidatedParseError::InternalFailure { product, failure }`, `Parse(Box<ParseProduct>)`, `UnreportedRecovery(RecoveredContent)` | Match `ValidatedParseError::Refused(ParseRefusal)` and inspect the sealed parse refusal. Its internal result exposes `document()` and `failure()`, its parse-error result reads as a `ParseProduct`, and its recovery result identifies the retained recovery. |
| `SourceBoundDonorSelection::bind(original, selected, parents)`, `with_relative_order(&reference, proposals)`, `with_timed_gem_exterior(&reference, label)`, `with_flagged_draft_order(&reference)`, `merge_chat_files_with_donor_selection(&reference, &selection, retain, strip)` and its `_draft` form | `bind(&reference, original, selected, parents)`, then `with_relative_order(proposals)`, `with_timed_gem_exterior(label)`, `with_flagged_draft_order()`, and `merge_chat_files_with_donor_selection(&selection, retain, strip)` (same for `_draft`). To merge one selection into two references, bind it twice |
| `redact::SourceSanitizationError::Unbuildable` | `ParseErrors`, for any parse error; new `UnreportedRecovery`. `PipelineError` also gains `UnreportedRecovery`; for `ValidatedParseError`, see the row above |
| `HolisticJudgment` with public fields and `adult_roles`, `SpeakerVerdict::Adult`, `judgment_to_pending -> Result<PendingEntry, ConsumeError>` | `SpeakerVerdict::Adult(AdultRole)`; read a judgment through `speaker_mapping()`, `sample_type()`, `merge_applicable()`, `confidence()`, `reasoning()`, and build one only by deserializing the response JSON (unchanged), which refuses inconsistent roles. `judgment_to_pending` returns `PendingEntry`; `ConsumeError` is removed |
| `TranscriptDescription { langs: Vec<String>, participants: Vec<ParticipantDesc>, .. }`, `ParticipantDesc::new(id, role, corpus: impl Into<String>)`, `BuildChatError::NoParticipants`, `NoLanguages`, `EmptyCorpus` | `langs: NonEmptyVec<LanguageCode>` (make each with `LanguageCode::new`), `participants: NonEmptyVec<ParticipantDesc>` (`NonEmptyVec::new(first, rest)` or `try_from(Vec)`), and `ParticipantDesc::new(id, role, StatedCorpus::new(name)?)`; `StatedCorpus::new` refuses blank names. The three error variants are removed: those descriptions cannot be built |
| `talkbank_parser_re2c::convert::dependent_tier_to_model(entry, errors, &mut health)` | `dependent_tier_to_model(entry, errors) -> Option<DependentTier>` |
| `Utterance::xphoint_tier` | `Utterance::phoint_tier` |
| `XphointTier` and the other `Xphoint` names | `PhointTier`, `parse_phoint_content` |
| `PhoTier`/`SylTier` constructors taking a tier kind | constructors without a kind; the `DependentTier` variant states it |
| `WorTimingSidecar::is_positional`, `positional_count` | removed |
| `talkbank_parser_re2c::Token::Word { prefix: Option<&str>, .. }` holding `"&-"`, `"&~"`, `"&+"` or `"0"` | `prefix: Option<token::WordPrefix>` (`Filler`, `Nonword`, `Fragment`, `Omission`); `category()` gives the model `WordCategory`, `as_str()` the spelling |
| `talkbank_parser_re2c::Token::PhoPlus` | removed; `PhoWord` includes an interior `+` |
| `talkbank_parser_re2c::ast::TextTierLabel` as a string newtype, and `DependentTierParsed::Text { label: TextTierLabel, .. }` | `TextTierLabel` keeps `as_str()` and its serialized form; `Text` carries `ast::TextBodyLabel`, whose `route()` is the closed `ast::TextTierRoute`. Match on the route instead of comparing the label |

`ErrorCode` also gains `PhonSourceMissing` (E771), `PhonGroupPause` (E772),
`PhonSourceMalformed` (E773), `PhoalnOneSidedPause` (E774) and
`CommentedStandardTier` (W111), and loses
the variants of the deprecated codes E208, E210, E213, E311, E312 and E313.

New in the Phon API, with no 0.34.0 counterpart: `PhonBody`,
`PhonWhitespaceError`, `SylContentError`, `PhonTokenError`,
`PhointTextError`, `AlignmentSegment`, `AlignmentSegmentError`,
`ConstituentCode`, `UnknownConstituentCode`, `PhonBareMark`, `PhonRule` with
`PhonRuleCitation`, `PhonRelation` and its four relations, `PhonBodyGrammar`
with `SylGrammar`, `PhoalnGrammar` and `PhointGrammar`, `PhonLineSyntax`,
`PhonRefusal` (`Grammar`, `NoSeparator`, `ReportedDamage`),
`PhonLabelMismatch`, `UnparsedTierError`, `UnparsedLabelMismatch`,
`UnparsedStructuredTier` with `StructuredTierLabel` and its six labels,
`PhonTierKind::lower` (total: it
returns a `DependentTier` and reports to the error sink it is given) with
`presence_rule`, `group_pause_rule`, `grammar_rule` and
`binding_health_tiers`, `PhonRule::ALL`, `PhonRule::codes`,
`PhonRule::GENERAL_CHAT_CODES`,
`PhonRule::phon_specific_codes`, `PhonRuleCitation::PREFIX`,
`PhonAlignmentOutcomes`, the sealed
`PhonBinding`, `SylCountMismatch`, `SlotCountMismatch`, `PhoalnRow`,
`PhoalnSlot`,
`ModItemIndex`, `PhoalnWordIndex`, `PhonItemIndex`, `ModAlignment`,
`PhonologyAlignment`, `PhonSource` with `ModSource` and `PhoSource`,
`SourceTier` (`parsed()`, `location()`) from
`DependentTier::phonology_source` and `Utterance::phonology_source`,
`PhonCompanion` from `DependentTier::phon_companion` and
`Utterance::phon_companion`, `PhonCompanionRole` from
`DependentTier::phon_companion_role`, `PhonCompanionTier`, `PhonTierBody`,
`PhoWordError` with `PhoWordForbidden`, `SinTier::item`, `MorTier::item`,
`ChatByteLen`, `SylWordIndex`, and `NonEmptyVec` with `EmptyCollection`.
Also new, for anything that maps a tier label to a tier:
`DependentTierLabelKind`, `StandardTierBody`, `PlainTextTierKind`,
`BulletTextTierKind`, and on `StandardDependentTierKind` the methods
`from_label`, `body`, `health_tier` and `unreadable_body_message`;
`ParseHealth::taint_dependent_tier` records one tier's parse damage in the
domain that reads it, and in none when no alignment reads the tier.
`ConstituentCode` has no public constructor: a code comes only from an
admitted `SylWordText`.
In JSON, every retained tier line (`Unparsed*`) must be one line carrying
its variant's label, and an `AlignmentPair` object refuses unknown keys; the
CHANGELOG states each refusal.
Exhaustive matches on `ErrorCode`, `DependentTier` and `PhonAlignmentOutcome`
need the new arms. The CHANGELOG lists the remaining API changes of this
release that do not concern Phon tiers (`UtteranceSplitPlan`, bullet text and
picture filename constructors and `normalize_chat`); the incremental API and
the removed obsolete items are under
[Removed and consolidated items](#removed-and-consolidated-items).

### Removed and consolidated items

Each of these is removed. The replacement is the one the CHANGELOG names.

| Removed | Do this |
| --- | --- |
| `chat_to_json_named`, `chat_to_json_with_schema_policy`, `chat_to_json_unvalidated`, `JsonSchemaPolicy` | Call `talkbank_transform::chat_to_json(content, name, layout)` with a `TranscriptName` and a `JsonLayout`. It always validates in full with alignment and returns `Result<String, JsonRefusal>`; read the diagnostics from `JsonRefusal::Invalid` or `JsonRefusal::InternalFailure`. It takes no `ParseValidateOptions` and does not check the emitted JSON against the schema; there is no unvalidated variant |
| `RedactError::EmptyWordContent` | Delete the match arm. Nothing constructed the variant |
| `SpanShift::shift_spans_after` | Call `SpanShift::try_map_spans` with a closure that moves each span; an edit-style shift is a closure over it. A hand-written `SpanShift` impl provides only `try_map_spans` |
| `GraDependencyError::InvalidChunkIndex` | Delete the match arm. The remaining variants are `MissingAlignmentPair` and `InvalidHeadIndex` |
| `MediaHeader::whitespace_before_comma`, `MediaHeader::with_whitespace_before_comma` | Delete the calls. The field held only the span E767 reported, and E767 is retired; build the header with `MediaHeader::new(filename, media_type)` |
| `UnifiedCache` | Use `CachePool` |
| `AgeValue::new` | Use `AgeValue::from_text` |
| Underline-marker aliases | Use `UnderlineMarker` |
| Tier-specific utterance appenders | Use `add_dependent_tier` with a `DependentTier` |
| Flat token-vector constructors | Construct from typed items |
| The offset-clipping sink | Delete the use; the CHANGELOG records it as unused and names no replacement |

`GraPairing` is obtained from `Utterance::gra_pairing()`, which borrows the
utterance's actual `%mor` and `%gra` tiers and the alignment computed for
them, and returns `GraPairingUnavailable` when a tier or that computation is
missing: it accepts native alignment evidence. Consume it with
`into_dependencies()` for the dependency graph or `into_table()` for rows. A transcript imported from JSON recomputes alignment from its decoded
tiers. A count mismatch still reports E720, and a dependency graph can
render the matched prefix when its heads resolve in the MOR inventory.

Incremental model reparsing goes through `ParsedRevision`; see
[Tree-sitter parser API on the generated runtime](#tree-sitter-parser-api-on-the-generated-runtime).
The raw-tree strict and streaming model adapters are removed; structural
CST queries remain separate.

## Syntax tree consumers

For users of the `tree-sitter-talkbank` grammar and its queries:

- Node kind `plus` is gone. `pho_word` is a single token that includes an
  interior `+`, and `pho_words` has exactly one `pho_word` child.
- `xphoint_dependent_tier` and `xphoint_tier_prefix` are
  `phoint_dependent_tier` and `phoint_tier_prefix`.

Rust CST clients import `talkbank_parser::generated_views`. Obtain the
producing `ParsedSource` from a parser call, then use its checked root,
children or descendants. A selected slice can be refined with
`SourceSlice::typed::<KindNode>()`. For grammar placement build the rule's
view from that kind wrapper: `rule::SourceView::of(typed)`.

Calls to the former `extract_*` functions move to the rule view's `body()`
and `walk()`. The body selects placed members. The walk retains listed
recovery in source order. For an actual native ERROR acting as a document,
admit the slice through `error()` and use `full_document::RecoveredView::from_error`.
The grammar library only needs its ordinary Tree-sitter export. The
[next section](#tree-sitter-parser-api-on-the-generated-runtime) lists every
name that changed.

## Tree-sitter parser API on the generated runtime

For Rust users of `talkbank-parser`. The generated views module now states
only the CHAT grammar and is built on a vendored runtime crate
(`vendor/tsgu-runtime`, with the verified kernel in `vendor/tsgu-kernel`),
which `talkbank_parser::generated_views` re-exports whole. A node, a source
slice and a kind wrapper each carry the grammar they were parsed with, so no
call passes a grammar handle and none can be given a node of another kind.

### Parsers

| Before | Now |
| --- | --- |
| `ParserInitError::SetLanguage(LanguageError)` | `ParserInitError::Grammar(GrammarError)`: the linked language is checked against the generated catalogue of node kinds when a parser is made |
| one `TreeSitterParser::new()` per thread | `parser.another()` makes a second parser of the same admission; `ParserSeed::new()` is one admission a pool shares, and `seed.parser()` gives each thread its own |
| `parse_source_incremental(input, None)` | `parse_source(input)` |
| `parse_source_incremental(input, Some(&old_tree))` | removed: a tree is reused only through `parse_chat_file_revision` |
| `parse_tree_incremental(input, old_tree) -> Tree` | removed: keep the `ParsedSource` and read `parsed.root_node().node()` |
| `ParsedSource::into_tree()` | removed |
| `ParsedSource::root_node() -> Node` | returns a `LanguageNode`; `.node()` is the Tree-sitter node |

### Editor revisions

`parse_chat_file_revision(source: String, previous: Option<ParsedRevision>,
errors)` takes the previous revision by value and returns
`(LenientChatFile, Result<ParsedRevision, RefusedRevision>)`. The revision
owns its text and tree together; the edit between the two texts is derived
for you. A text with syntax errors is still a revision. When the native
parser returns no tree, one diagnostic is reported, the model is empty, and
`RefusedRevision { previous, source }` hands back the previous revision,
unchanged, and the text.

```rust,ignore
let (file, revision) = parser.parse_chat_file_revision(text, previous.take(), &errors);
match revision {
    Ok(revision) => previous = Some(revision),
    Err(refused) => previous = refused.previous, // still usable
}
```

`ParsedRevision::tree()` is removed. `ParsedRevision::root_node()` borrows
the revision, and `ParsedRevision::lowering()` says whether the model was
lowered from that tree (`RevisionLowering::Ran`) or the tree held no
recognizable document (`Withheld`).

### Views and kinds

| Before | Now |
| --- | --- |
| `deterministic_grammar()?.rule(bound.source_slice())` | `generated_views::rule::SourceView::of(bound)`; it returns `Result<_, SourceBindingError>` |
| a view asked of a slice of unknown kind | classify first: `slice.typed::<rule::Node>()` is `None` for another kind |
| `rule::RecoveredView::from_error(grammar, error)` | `rule::RecoveredView::from_error(error)` |
| `ErrorSource::of(slice)` | `slice.error()` |
| `XNode::from_node(node)` on a raw node | `language_node.typed::<XNode>()`, or `slice.typed::<XNode>()` to keep the source |
| `XChoiceBoundView` and `.view()` | one enum: `XChoice<'t, Bound<'s>>`, matched directly. It has no `text()`: keep the slice you classified |
| bounds `SourceBoundKind + NamedKind + FromNodeKind` | `talkbank_parser::BoundKind<'tree>` |
| `XNode::KIND.name()` | `XNode::KIND.name` |
| `SourceWalk<'t, 's>` | `SourceWalk<'t, 's, rule::Rule>`; a recovered view's walk reports `Recovered`, not a `Verdict` |
| `CstFailure::DeterministicGrammarAdmission` | removed: a parser exists only for an admitted grammar |
| `ViewError` | removed |
| `DocumentRoot::classify(&parsed)` | unchanged |

### Building and regenerating

`talkbank-parser` depends on `tsgu-runtime` by path into `vendor/`, and no
longer names `vstd`. Building needs nothing new. Regenerating needs the
upstream Tree-sitter executable named by `TREE_SITTER_STOCK_CLI` (at the
release in `tree-sitter-version`, which replaces `tree-sitter-revision` and
`TREE_SITTER_DIR`) and the producer checkout named by `TSGU_DIR`;
`grammar/src/grammar-contract.json` is no longer generated. See the
[Grammar Workflow](grammar-workflow.md#3-regenerate-the-typed-traversal).

## Decision files

Pending-adjudication and override files are `schema_version = 3`. A file
from 0.34.0 or earlier is refused with a message naming its version; it is
not converted, because version 2 did not record the decision engine for
deterministic decisions and inventing one would fabricate provenance. Run the
adjudication again, or migrate a file by hand: set `schema_version = 3`, add
`engine` to every record and `merge_applicable` to every recorded judgment.
See [Merge Override File Format](../chatter/integrating/merge-overrides.md).

## Installers and building from source

- Use `talkbank-chatter-installer.sh` or `talkbank-chatter-installer.ps1`.
  Links to the old `chatter-installer.sh` and `.ps1` names stop resolving
  with this release, and `chatter update` does not accept a receipt written
  by an old installer; reinstall once with the current installer.
- The Tree-sitter runtime comes from crates.io (0.27.2). A source build needs
  no Git dependency. Regenerating the parser needs the pinned generator
  checkout; see [Grammar Workflow](grammar-workflow.md#generator-and-native-runtime-identities).

### Source indexes and completed language observations

`ChatFile::new(lines)` constructs the model. The former `line_map` field and
`with_line_map` constructor are retired. Diagnostic readers keep
`SourceIndex::new(source)` with the immutable source they actually display.

Replace mutation-based language computation and reads of `utterance_language`
or `language_metadata` with one `file.analyze_languages()` owner. Iterate its
`utterances()` to read `baseline()`, `metadata()` and the corresponding
`utterance()`. Keep that owner for repeated queries. Its document borrow prevents
header and tier edits while the results are in use. Complete validation applies
language rules without eagerly building unused word assignments.

For a fragment, use `utterance.resolve_languages(declaration)`, where declaration
is the actual admitted `DeclaredLanguagesRef` or `LanguageDeclarationError`.
The baseline default is derived from that declaration. The returned observation
has completed payloads and immutable access. `into_parts()` detaches owned result
values for export. Transcript JSON carries the authored language markers, while
explicit analysis values can be serialized independently.

`Utterance::compute_alignments()` and `AlignmentUnits::from_utterance(utterance)`
read only the utterance. Remove their old validation-context argument and replace
`compute_alignments_default()` with `compute_alignments()`. Validation itself
still receives its rule context.

### Frozen validation contexts

Configure file facts through `ValidationContext::builder()`, then consume
`build()` before validating a fragment. Use `with_languages` with the actual
`Result<DeclaredLanguages, LanguageDeclarationError>`, obtained from checked
list admission or an owned document-declaration observation. The default comes
from that same admitted primary.

`with_participant_ids`, `with_languages`, `with_conversation_mode` and
`with_rules` configure the builder. `ConversationMode` distinguishes Standard
and Ca, and `RuleSelection` carries quotation/linker policy. Scope-local
`with_tier_language`, span and diagnostic methods operate on the frozen context.
Read file facts through `shared()` and its immutable methods.

The independent default setter, raw declared-language setter, `from_shared`,
public shared fields and copy-on-write context setters are retired.
`SharedValidationData` exposes frozen observations. Alternate-language and
tertiary forwarding queries are retired. Effective word-language queries use
completed language analysis and the canonical resolver.

Call `whole_utterance_language_switch_target(declaration)` with one actual
`Result<DeclaredLanguagesRef, LanguageDeclarationError>`. Its former independent
default argument and raw-list forwarding variant are retired. Main-tier precodes
retain their narrower language scope.

## Source-bound rewrite and editor inputs

Use `utterance.language_switch_rewrite(declared)` to obtain an exclusive
`LanguageSwitchRewrite`, then consume it with `apply()`. Dropping the plan or
receiving `None` preserves the utterance's runtime metadata. The declaration
and utterance remain borrowed until application or drop.
`UnspannedSwitchTarget::language()` remains available for reporting.
Its arbitrary-word `governs` method is retired.

`LineIndex::new(source)` remains the standalone coordinate admission API.
Editor internals borrow revision-owned geometry. The semantic-token provider's
full/range methods now accept `&LineIndex`, which also supplies their source.
Linked-editing and references helpers are crate-internal source-bound syntax
consumers. Prepared rename and quick-fix outputs retain their producing revision
and observe current-session identity when consumed.

See [ownership and coordinate graphs](../architecture/memory-and-ownership.md#exclusive-whole-tier-language-rewrites)
for the declaration loan, metadata withdrawal and retained-table lifecycle.

## Diagnostic and inlay projection ownership

Use `talkbank_transform::render_text_diagnostics` for an iterator of console
text. `render_text_and_ansi_diagnostics` yields the same text, forced ANSI and
the source projection from which both were rendered. These functions replace
`render_diagnostics`, `RenderMode` and the miette helpers that took a separate
source. `SourceDiagnostic::into_original` releases the original finding for
a consumer that has finished with its presentation.

Use `FileDiagnostics::errors()` and `source()` to borrow the findings and
the producing CHAT. Use `display()` on `FileDiagnostics` or
`ShownDiagnostics` to project display labels from the retained source
index. The worker's positioned JSON and display readers share the same
source owner.
The renderer functions now take the display iterator.

Consume `FileStatus::into_shown` when the output needs to own its input.
Use `into_display()` to move findings through rendering, then
`into_source()` on the iterator to take the producing source.
Use `into_positioned()` to transfer absolute findings to an audit writer.

The public `backend::features::generate_alignment_hints` raw-model/index helper
is retired. Inlay hints are projected from the editor's producing analysis
through the LSP request path. A model and unrelated source index cannot be
supplied to that internal feature operation.

Internal diagnostic projection now consumes the completed native producer's
URI, model and findings. The former optional-context batch converters are
retired. Source-line completion uses private `LineCursor` and `CompleteLine`
capabilities. Their constructors carry actual row and UTF-16 column admission.
See the [producer graph](../architecture/memory-and-ownership.md#diagnostic-projection-retains-its-completed-producer).
