# Migrating through Chatter 0.41.0

**Last modified:** {{git-dates:page}}

This guide covers library API changes made after 0.35.0. Apply the
[0.35 migration guide](migration-0.35.md) first. Most changes below make a
value that used to be representable, and then written out as different or
broken CHAT, impossible to build. Code that built only legal values needs
the mechanical edits listed; code that built an illegal value now gets a
refusal where it used to get a wrong file. The re2c lexer moved to its own
crate with renamed token types, and the speaker timing rules gained public
functions; neither changes a verdict.

## Upgrading from 0.40

### Validation output

Plain text and the terminal UI show errors and skipped checks (W600).
For media spelling, language markers and unnumbered overlap findings,
add `--warnings`. Use `--quiet` for errors only. Combining the two flags
is a usage error (exit 2).

Scripts that previously read warnings from stderr should use
`chatter validate --format json PATH`. JSON and audit records retain
warnings unless explicitly suppressed. For invalid files, inspect each
diagnostic's severity in the `errors` array. Validation rules, the cache
and exit statuses for existing invocations are unchanged.

### Speaker identification

If you enabled trace logging for model requests with an earlier CLI,
treat any retained logs as sensitive. Rotate exposed keys and review access
to logged transcript content. Library users should follow the
[logging guidance](https://github.com/TalkBank/chatter/blob/main/crates/talkbank-llm/README.md).
An unusable cached completion can now trigger a fresh request on the next
model-assisted run. Check endpoint permissions and cost before rerunning.

- Build a `talkbank_llm::ApiKey` with `ApiKey::new(key)`; its field is private.
- An `HttpProviderConfig` written as a struct literal needs `notify`, a
  `fn(&ProviderNotice)`. `HttpProviderConfig::new` fills it in.
- An OpenAI-compatible endpoint must send `finish_reason` `"stop"` with a whole
  reply. `HttpJudgmentProvider` refuses any other reason, and a missing one.

## Upgrading from 0.39

- Update JSON consumers to [schema v0.3](../chatter/integrating/json-schema.md).
  The [ending migration](#a-tiers-terminator-and-postcodes-are-one-ending)
  covers both Rust and JSON. Regenerate serialized models from CHAT when
  possible. The previous sibling fields are rejected.
- Keep a single `NamedSource` with each input. Render findings with its
  display iterator and use `SourceIndex::position_of` for offsets.
  [Diagnostic ownership](../architecture/errors-and-validation/diagnostics-hold-no-source.md)
  lists changed signatures. LSP integrations should reuse the document index.
- Match `AnnotationWithoutHost` (E759) and `CodeGluedToNeighbour` (E757)
  in place of `AnnotationAtUtteranceStart` and `CodeGluedToFollowingContent`.
  Run validation after parsing. A clean Tree-sitter tree can contain a
  misplaced replacement, ending or group mark (E781 through E784).
  A postcode requires a preceding terminator even under CA.
- Check timing admission before splitting. A successful validation does
  not establish exact word timing. Handle [timing refusals](#a-wor-tier-that-does-not-fit-names-its-misfit)
  at the operation that needs those timings.

## Check enforcement is a property of the code

`ErrorCode::check_status()` returns `CheckStatus` directly. Library callers
that used `ErrorCode::planned()` or `ErrorCode::opt_in()` can filter
`ErrorCode::iter()` by that status. Other registries declared with
`#[error_code_enum]` expose the same method with their own
`<Enum>CheckStatus` type.

## Repair application requires admitted edits

`SelectedRepairs::admit()` returns `RepairAdmission`. Call
`into_parts()` to obtain health refusals and an optional `AdmittedRepairs`
plan. Report the refusals even when the plan is absent. A present plan
owns at least one edit and exposes `edits()` for reporting before
`apply_verified()` consumes it. A caller that previously checked
`SelectedRepairs::is_empty()` can go directly to admission.

## Span shifting is in place

A hand-written `SpanShift` implementation now supplies
`shift_spans(&mut self, map, pass: SpanShiftPass<'_>) -> Result<(), E>`,
which changes each span where it lies and passes `pass` to every field it
shifts, propagating errors with `?`. `try_map_spans` is no longer written
by implementations: it is the trait's provided method and still the one
way to start a shift, with the same signature and result. Derived
implementations need no change.

## The laugh and yawn marks are new characters

Two CA marks changed character. The old ones were Greek capitals, so a
Greek transcript could not write those letters.

| Mark | Was | Is now |
| --- | --- | --- |
| Laugh inside a word (`CAElementType::LaughInWord`) | `Ἡ` U+1F29 | `⍨` U+2368 |
| Yawn delimiter (`CADelimiterType::Yawn`) | `Ϋ` U+03AB | `⍥` U+2365 |

- **Convert transcripts that use the old marks.** Replace U+1F29 with
  U+2368 and U+03AB with U+2365 wherever they were written as notation
  (`lauἩgh` becomes `lau⍨gh`, `ΫyawnΫ` becomes `⍥yawn⍥`). Leave them
  where they are Greek text. Nothing flags an unconverted mark: the old
  characters are ordinary letters now, so `ΫyawnΫ` reads as one plain word
  with no yawn in the model.
- The variant names and their JSON spellings (`laugh_in_word`, `yawn`) are
  unchanged. `CAElementType::from_char('\u{1F29}')` and
  `CADelimiterType::from_char('\u{3AB}')` now return `None`; the new
  characters return the variants, and `to_symbol()` returns them.
- Model JSON written before the change keeps the old characters in each
  word's written text (`raw_text`); regenerate it from the converted
  transcript.

## Word text holds only word-segment characters

`WordText::new`, `WrittenWordText::new`, `word_text!` and JSON import admit
exactly the characters both parsers lex word text by (the registry's
word-segment class). Text holding `[`, `]`, `<`, `>`, `.`, `?`, `!`, `,`,
`:`, `&`, a CA mark such as `⌈`, a quotation mark, a space or a control is
refused, where it used to be admitted and written out as other syntax.

- `WordTextRefusal::Delimiter(char)` and `WordTextRefusal::Backslash` are
  replaced by `WordTextRefusal::Reserved(char)`; `Empty` and `Join(Join)`
  are unchanged. Update exhaustive matches.
- Text whose first character is `0` is refused with the new
  `WordTextRefusal::Start(char)`: no word segment begins with the omission
  prefix, so `0ab` read back as the omission of `ab`. Build an omitted word
  as a word of category `WordCategory::Omission` with text `ab`. Add the
  `Start` arm to exhaustive matches.
- `LexicalPart` and `LexicalPartRefusal` are removed: `Word::joined` takes
  `WrittenWordText` parts, which now refuse everything `LexicalPart` did.
- A `@u` word's phonetic text (`tʃɛ:`) is `WordContent::Phonetic`, never
  `WordText`. Build it with `WordPhonetic`.
- Split multi-word text into words before building (`"F B I"` is three
  words, or one word `F_B_I`), and turn punctuation into its own construct
  (a terminator, a separator, a group).

## A word cannot hold a leaf its written form would absorb

A lengthening is now a run (`LeafRun::Lengthening`): two adjacent
lengthenings are refused with `AdjacentRunLeaves`; state one with
`WordLengthening::with_count`. Text or a phonetic form beginning with `1` to
`9` directly after an unindexed overlap point is refused with
`IndexDigitAfterPoint` by the word's constructors, which know how the word's
category writes its text (a CA omission writes its body in parentheses). A
CA omission's leaves must be what one pair of parentheses writes: text and
linkage inside, only non-lexical marks beside (`CaOmissionNotOneSpan`).
Give the point its index (`⌈2` then `er`) or put a letter first.

| Before | After |
| --- | --- |
| `Word::from_content(loc, c)`, `Word::from_marked_content(..)` | `...?`, refusing `WrittenWordRefusal` (`IndexDigitAfterPoint`, or `CaOmissionNotOneSpan` for a CA omission that is not one parenthesized shortening body with only non-lexical marks beside it) |
| `word.with_content(c)`, `word.replace_content(c)` | `...?`, refusing `WrittenWordRefusal` as the word's own category writes `c` |
| `Word::from_written_body(loc, body, Some(WordCategory::Filler), ..)` | `Some(PrefixCategory::Filler)`: a prefix category, never a CA omission; `WordCategory::from` converts |
| `WordContents::as_written(leaves)` | `WordContents::as_written(leaves)?`, refusing two adjacent lengthenings (`AdjacentRunLeaves`) |
| `content.map_runs(\|t\| WordText::from(..), \|p\| WordPhonetic::from(..), ..)` then `word.replace_content(..)` | closures return `AsciiLowercaseText`; the result is `GlueFreeContents`, put into the word with `word.replace_glue_free(..)` |
| `matched.main_display_words()` then `word.replace_content(display.contents())` | `matched.main_display_spellings()` then `word.replace_glue_free(spelling)` |
| `builder.push_text(text)`, `builder.push_lengthening(l)` | `...?` (`IndexDigitAfterPoint`, `AdjacentRunLeaves`) |
| exhaustive `match` on `LeafRun` or `WordRefusal` | add `LeafRun::Lengthening`, `WordRefusal::IndexDigitAfterOverlap` and `AdjacentLengthenings` |

Word JSON carrying such a sequence is refused; the refusal is the
deserialization error's message.

## A bracketed construct encloses at least one item

`BracketedContent::new` takes a `NonEmptyVec<BracketedItem>`. Build one item
with `NonEmptyVec::new(item, [])`, several with `NonEmptyVec::new(first,
rest)`, and a run of unknown length with `NonEmptyVec::try_from(items)`,
handling `EmptyCollection` where your code could produce nothing to enclose
(that is the empty group CHAT does not allow). Map a run with
`NonEmptyVec::map` or `map_ref`, which keep it nonempty.

- `BracketedItems::take` and `retain` are gone; rebuild the run and replace
  it, or edit items in place through `as_mut_slice`.
- `is_empty` is gone from `BracketedContent`, `BracketedItems`, `Group`,
  `PhoGroup`, `SinGroup` and `Quotation`; `len` returns `NonZeroUsize` (call
  `.get()` for a `usize`). Code that tested for an empty group can drop the
  test.
- `BracketedItems::first()` returns the first item directly, and `rest()`
  the others. `NonEmptyVec` has the same pair: `first()` and `rest()`.

## A retrace's angle brackets are its content's shape

`Retrace.is_group` and `Retrace::as_group()` are gone. Build the content as
one of the two forms CHAT writes and pass it to `Retrace::new`:

- `dog [/]`: `RetraceContent::Single(item)`, exactly one item, no brackets
  of the retrace's own.
- `<a b> [/]` or `<dog> [/]`: `RetraceContent::Group(BracketedContent::new(
  items))`.

A multi-item retrace built without `.as_group()` used to be written as a
retrace of its last item; that value no longer exists. Read the items with
`retrace.content.items()` (a slice), `first()` and `rest()`, or match the two
variants where the brackets matter; replace `retrace.is_group` with
`matches!(retrace.content, RetraceContent::Group(_))`.
`ContentStructure::enclosed()` now returns `&[BracketedItem]` for groups and
retraces alike, and `ContainerMut::Retrace` holds `&mut RetraceContent`. The
JSON shape is unchanged.

## Scoped annotation text is admitted

The payloads of `[= text]`, `[=! text]`, `[=? text]` and `[% text]` and the
code of `[* code]` are `ScopedText`, behind private fields:

```rust,ignore
ContentAnnotation::Explanation(ScopedExplanation::new(ScopedText::new("probably ball")?));
ContentAnnotation::Error(ScopedError::new(Some(ScopedText::new("m:+ed")?)));
ContentAnnotation::Error(ScopedError::new(None)); // [*]
```

Read with `explanation.text()` (a `&ScopedText`, which reads as `&str`
through `as_str`, `Deref`, `AsRef<str>` and `Display`, and writes itself as
CHAT through `WriteChat`) and `error.code()`. `ScopedText::new` refuses empty text, `]`, a line break, and
a space or tab at either end, the characters that would end the annotation
or that the parsers read as its separator; handle `ScopedTextRefusal` where
your text comes from outside.

## Speaker timing findings

These additions change no verdict, code or message. Code that re-derived
E701, E704 or the E362 document order rule can use them instead.

- `ChatFile::speaker_timing_findings()`, also on every `ReadChatFile`,
  yields a `SpeakerTimingFinding` per violation. `rule()` is a
  `TimingRule`: `BackwardStart` (E701), `ExcessOverlap(SpeakerOverlap)`
  (E704) or `BackwardDocumentStart` (E362), and `code()` is its code.
  `previous()` and `current()` are `TimedTurn` values: `idx()` (the 0-based
  `UtteranceIdx`), `speaker()` and `selection()` (`SelectedMedia::Terminal`
  or `Internal` with its `WrittenTiming`). "Previous" is the immediately
  previous timed turn of the same speaker, or for `BackwardDocumentStart`
  the immediately previous terminal bullet of any speaker, never the latest
  end seen so far. The fields are private, so only validation's walk makes
  a finding; match `rule()` exhaustively. `key()` is the finding's identity,
  a `FindingKey` (`kind()`, a payload-free `TimingRuleKind`, and the
  `previous()` and `current()` positions); compare keys, not whole findings,
  to ask whether a violation still holds after an edit. A rule's stored name
  is `rule().kind().stored_name()`.
- `ParseError::speaker_timing()` returns the finding a diagnostic carries,
  and the JSON outputs write it as `speaker_timing`; see the
  [diagnostic contract](../chatter/integrating/diagnostic-contract.md#speaker-timing-findings).
- To compare intervals you hold yourself, call
  `talkbank_model::validation::{starts_before, same_speaker_overlap}` with
  two `&WrittenTiming` values. `starts_before` is the one start-order rule:
  E701 reads it on a speaker's timeline, E362 on the document's. The overlap
  tolerance is `SPEAKER_OVERLAP_TOLERANCE_MS` and is not a parameter.
- To choose a time rather than judge one, read the bounds
  `same_speaker_start_floor(&previous)` (a `StartFloor`) and
  `same_speaker_end_ceiling(&current)` (an `EndCeiling`) instead of
  restating the rules; `milliseconds()` gives the number to clamp to.
- To choose the bullet that times an utterance from timings you read
  yourself, call `select_media_bullet(terminal, internal)` with
  `BulletSlot::Parsed` values (and `BulletSlot::Rejected` for bullet text
  that did not read as timing); it is the rule
  `Utterance::selected_media_bullet()` uses.

## The re2c lexer is its own crate

The generated lexer and its tokens are `talkbank-lexer-re2c`, which depends
on no workspace crate. `talkbank_parser_re2c` re-exports `lexer`, `token`,
`lex` and `lex_line` at their old paths. Code that reads tokens directly
needs these renames:

- `HeaderPrefixFamily` carries a `GemMarker` (`Bg`, `Eg`, `G`) in place of
  `GemKind`, and a `ColonTab` in place of `WrittenSeparator`.
- `SeparatedPrefixToken::written_separator` is `colon_tab`;
  `participant_gap` is `label_gap`, a `LabelGap` (`Whitespace`, or `Glued`
  with a `ByteRange`).
- `PauseLexeme::span` is `extent`, a `ByteRange`.
- `WordPrefix::category` is removed; the variants are named for their
  spelling: `AmpersandDash` (`&-`), `AmpersandTilde` (`&~`),
  `AmpersandPlus` (`&+`) and `Zero` (`0`).

## File replacement names its target before staging

`talkbank_transform::file_replacement::FileReplacement` takes its target
instead of a `NamedTempFile` you staged yourself, and the target's type
decides how the bytes are published. `FileReplacement::prepare` is removed.

- A file that must not exist yet: `NewFile::new(path, Visibility::Ordinary)`
  (or `Visibility::OwnerPrivate` for owner-only permissions where the
  platform has them). `publish` links it without clobbering a file that
  appeared meanwhile and returns a `Published`, whose `into_parts` gives the
  path and the still-open file.
- A name that may be vacant or hold a file you admitted:
  `Admitted::Vacant(NewFile::new(..))`, or
  `Admitted::Existing(ExistingFile::admit(path, file)?)` with the file you
  opened from `path`. `publish` replaces an existing file only while its name
  still directly holds it, and otherwise returns
  `ReplacementError::Changed`.
- A file you replace unconditionally: `Overwrite::new(path)`.

Start with `FileReplacement::begin(target)` and write through `Write` or
`file()`, or pass the whole content to `FileReplacement::with_contents`.

## A structural merge returns one receipt per output utterance

`talkbank_transform::transcript_merge` replaces the parallel per-output
vectors of `Merged` and `MergeDraft` with one `Vec<OutputUtterance>` in
output order. `utterances()[n]` describes output utterance `n`.

- `origins()` returns an iterator: write `origins().collect::<Vec<_>>()`
  where a slice was compared, `origins().next()` for `origins()[0]`.
- Output positions are `OutputIdx` (`OutputIdx::new(UtteranceIdx)`,
  `utterance()`), a space of their own beside `ReferenceIdx` and `DonorIdx`.
  `bullet_edits()` yields `(OutputIdx, &BulletEdit)` in output order on both
  the draft and the result. `BulletEdit::output()` is gone (the pair carries
  it), and `BulletEdit` is no longer `Copy`; clone it to keep one.
- `gem_exterior_placements()` returns an iterator; collect it to index.
- Each `OutputUtterance` is `Retained(RetainedUtterance)` (`reference()`,
  `terminal_bullet()`) or `Inserted(InsertedUtterance)` (`donor()`,
  `dependent_tiers()`, `terminal_bullet()`, `order_decisions()`). On the
  enum, `origin()`, `terminal_bullet()`, `bullet_edit()`, `is_verbatim()` and
  `order_decisions()` (empty for a retained utterance) read either.
  `Preservation` is gone.
- `DonorFate::Inserted` is a unit variant. The stripped tier count is the
  `InsertedUtterance::dependent_tiers()` of the output utterance whose origin
  is that donor: `Verbatim` or `Stripped { count }`, and
  `DependentTierPreservation::removed(n)` maps a count to it.
- A repair of a speaker timing finding is
  `repair_terminal_bullet(&finding, turn, edit)`, with a finding from
  `draft.file().speaker_timing_findings()`, `FindingTurn::Previous` or
  `Current`, and `TerminalEdit::Replace(bullet)` or `Withdraw`. The edited
  output is the finding's turn. It is admitted while the finding holds by its
  key, so two edits (say, the earlier turn's end, then the later turn's start)
  may cite one finding as first observed; citing a finding no longer held is
  `BulletEditError::RepairNotHeld`. A draft whose claimed repair still holds
  fails validation with `MergeError::UnrepairedTimingFinding`, naming the
  edit's `OutputIdx`.
- `set_terminal_bullet(output, bullet, reason)` and
  `withdraw_terminal_bullet(output, reason)` take an `OutputIdx` and your own
  reason `R` directly (a type implementing `CallerEditReason`). Each edit's
  reason is kept in `BulletEdit::reasons()` as a `BulletEditReason`
  (`Repairs(finding)` or `Caller(r)`), and its `stored_name()` is a
  `StoredReason` (`Repairs(name)` or `Caller(name)`), so your names need not
  avoid the rule names.
- `Merged` and `MergeDraft` take the reason type as a parameter defaulting to
  `NoCallerReason`. `merge_chat_files_with_donor_selection_draft` is generic
  over it: it is inferred from your edits, and a caller that makes none
  writes `merge_chat_files_with_donor_selection_draft::<NoCallerReason>(..)`.
- An ambiguous utterance pair under `with_flagged_draft_order` is no longer a
  `DraftOrderReview`: it is an `OrderDecision::Guess(OrderGuess)` in the later
  (donor) utterance's `order_decisions()`, naming the reference utterance
  (`reference()`; the donor is the `InsertedUtterance` holding it) and the
  `GuessBasis::UnresolvedBounds` positions (a timed utterance's
  `SourcePosition::Timed(MediaTiming)`, or an untimed run's anchors and
  length). `DraftOrderReason::Utterances` is removed; section reviews are
  unchanged. Equal recorded starts are now recorded the same way, as
  `GuessBasis::EqualStart`.
- A pair guess sits on the inserted (donor) line, but the reference line it
  was ordered against is a different, earlier output. Read its output
  position from `OrderGuess::reference_output()` (an `OutputIdx`), not from
  the position of the utterance holding the guess, and do not search the
  receipts for the `Retained` output whose `reference()` matches: the output
  at `reference_output()` is always that retained reference line. The two
  need not be adjacent, and one donor line can hold guesses against several
  reference lines, each with its own `reference_output()`.
- `MergeError::AmbiguousUtteranceOrder` holds `ReferenceIdx` and `DonorIdx`
  instead of two `MergeOrigin` values.
- A receipt you re-proved by comparing each output utterance with its source
  can read the receipt instead: the main tier is always the source's, and
  `is_verbatim()` says when nothing else changed either.

## A merge input may defer its timing to the merge

`talkbank_transform::transcript_merge` adds one `MergeError` variant,
`UndischargedObligations { obligations }`; an exhaustive match on
`MergeError` needs an arm for it. Nothing else changes for a merge of valid
inputs: `SourceBoundDonorSelection::bind` now takes each input as
`impl talkbank_model::validation::DeferredTimingDocument`, which every
`ErrorFreeDocument` implements, so existing calls compile as they are. A
helper of yours that forwards a generic input to `bind` can keep its
`ErrorFreeDocument` bound, or widen it to `DeferredTimingDocument` to accept
deferred inputs too.

To merge an input that standalone validation refuses only for timing the
merge will supply or repair, replace what you did around the merge:

- Instead of marking the lab's `@Media` `unlinked` (or otherwise hiding
  E544) before the merge and comparing headers afterwards, admit the input
  with `ChatFile::validate_construction_deferring_timing(rules, &sink,
  name)` (or, holding a refusal already, `ClassifiedFailure::Invalid(model)
  => model.into_deferred_timing(&sink)`), bind the `DeferredTimingChatFile`,
  and call `draft.settle_media()` before `validate()`. It links the draft's
  `@Media` when the draft is timed (an `unlinked` status is removed) and
  refuses an untimed draft. The settlement (`before()`, `after()` as a
  `MediaLinkage`, and `evidence()`) is in `Merged::media_settlement()`.
- Instead of clamping the lab's bullets before the merge and keeping your own
  record of the clamps, defer the same way, then repair each placed
  obligation in the draft: `draft.timing_obligations()` names its input,
  its finding (input positions) and its `ObligationPlacement::Draft {
  previous, current }` (output positions); repair the draft's finding at
  those positions from `draft.file().speaker_timing_findings()` with
  `repair_terminal_bullet(&finding, FindingTurn::.., TerminalEdit::..)`. The
  repair is the output's `BulletEdit` with `BulletEditReason::Repairs`, and
  the output's `origin()` names the lab line.
- `validate()` refuses while an obligation is undischarged, naming each
  (`UndischargedObligation::Media` or `SpeakerTiming`), then runs complete
  validation as before. The strict `merge_chat_files_with_donor_selection`
  validates at once, so a deferred input with a pending obligation is refused
  there with the same error; use the draft entry point.

## An unlinked merge input's linkage is a merge obligation

The deferring admission now also keeps an untimed `unlinked` `@Media` (valid
on its own) as an obligation, since timing the other input brings would make
the merged output E552. The media obligation is a closed set:

- `DeferredTiming::media()` returns `Option<&DeferredMedia>` instead of
  `Option<&MediaTimingObligation>`. Match `DeferredMedia::UntimedLinked(o)`
  (E544's condition, the old value) and `DeferredMedia::LinkagePending(o)`;
  both hold a `MediaTimingObligation` (the declaration's location), and the
  variant says which requirement it is. `is_some()` checks now also see a
  pending linkage. A `missing` or `notrans` declaration still defers nothing.
- `MediaObligation::declaration()` returns `&DeferredMedia`.
- `MediaSettlement::evidence()` is gone: the settlement's `outcome()` is a
  `MediaSettlementOutcome`, either `Linked { before, evidence }` (a timed
  draft, its declaration linked) or `StaysUnlinked` (an untimed draft keeps
  its `unlinked` declaration). `before()` and `after()` still give both
  linkages.
- `settle_media()` on an untimed draft now succeeds when every pending
  obligation is a pending linkage and the draft's declaration is
  `unlinked`, recording `StaysUnlinked`. Its untimed refusal is split by
  cause: `MediaSettleError::Untimed` becomes `UntimedLinkedInput { input }`
  when an input's untimed linked declaration is pending, and
  `UntimedLinkedDraft` when the draft's own declaration is linked.
- `settle_media()` returns the `MediaSettlementOutcome` by value. Read the
  receipt and its discharged obligations through `draft.media_settlement()`
  or `merged.media_settlement()`. A repeat call reuses a current outcome.
  Call again after a terminal-bullet edit to refresh the timing observation.

If you predicted the merge's timing and cleared `unlinked` yourself before
merging, admit the input with `validate_construction_deferring_timing`
instead, call `draft.settle_media()` after the bullet edits, and read the
outcome from `Merged::media_settlement()`. An input admitted that way with a
pending linkage is refused by `validate()` (and by the strict
`merge_chat_files_with_donor_selection`) until it is settled. An unlinked
input passed as a valid document defers nothing, as before; complete
validation of the output reports E552 if the draft is timed and unsettled.

## An unsound overlap pairing says what its errors imply

`UnsoundPairing::implication()` returns an `Implication`, the decision a
converter makes next:

- `Proposals(ids)`: the openings of the proposals whose marks the error
  findings are on, each once, in document order (a proposed opening with an
  E347, or the end whose proposed digit closes nothing, E348). Withdraw
  exactly those proposals and ask again, instead of matching finding
  locations against your proposals.
- `WrittenMarkBroken`: every error is on a mark no proposal numbered, and
  the proposals caused at least one of them.
- `FileAsWritten`: every error is one the file as written already has; no
  proposal set can be sound.

`UnsoundPairing::attributed_errors()` yields each error finding with its
`FindingMark`: `Proposed(ProposalMark)` (`Opening(id)` or `Closing(id)`),
`NamesProposal(id)` (an E348 on a written end whose fault, a bare end with
one numbered candidate or a numbered end of another index, names an
opening a proposal numbered; it implicates that proposal), or `Written`.
`FindingMark::proposal()` gives the proposal a finding is tied to, if any;
use it instead of matching the variants.

What an unsound answer can imply depends on the queried document.
`OverlapDocument` has an associated type `AsWritten` and lends its file
through `overlap_file()`, which replaces `chat_file()`:

| Before | After |
| --- | --- |
| `impl OverlapDocument for T { fn chat_file(&self) -> &ChatFile { .. } }` | `impl OverlapDocument for T { type AsWritten = Unchecked; fn overlap_file(&self) -> OverlapFile<'_, Unchecked> { OverlapFile::unchecked(..) } }`, or `Admitted` with `OverlapFile::admitted(&valid_chat_file)` when `T` holds a `ValidChatFile` |
| `unsound.implication()` over `AdmittedOverlapQuery`, matched as `Implication` | an `AdmittedImplication` (`Proposals(ids)` or `WrittenMarkBroken`): drop the `FileAsWritten` arm, which could never match there |
| an E348 on a written end counted as `Written`, implying `FileAsWritten` or `WrittenMarkBroken` | `NamesProposal(id)` when its fault names a proposal's opening, implying `Proposals` |

`OverlapQuery::of(&valid_chat_file)` is new and answers with
`AdmittedImplication` too. `SoundPairing::apply()` writes a sound pairing
into a copy of the queried file's model (`IndexedChatFile`), for a
converter that builds nodes rather than text. It returns
`Result<IndexedChatFile, IndexWriteFailure>`; the failure is internal (the
writer refuses rather than skip a point it cannot find), so propagate it. `UnsoundPairing::errors()` now yields `OverlapErrorFinding`
(`UnresolvedIndexed` or `StrayEnd`, with `code()`) instead of
`OverlapFinding`: drop any W347 arm, which could never match there.
`OverlapFinding::error()` narrows a finding to it, and
`FileOverlaps::errors()` yields a relation's error findings.

## A replacement's words are nonempty by type

`ReplacementWords` holds a `NonEmptyVec<Word>` and dereferences to `[Word]`.
`first()` now returns `&Word` directly, so `words.first().map(...)` becomes
`words.first()...` and an `else` branch for an empty replacement can go;
`rest()` returns the words after the first. Code that used a `Vec` method
through `Deref` reads the slice instead, or calls `into_vec()`.

## A CA overlap index is 2 to 9 by type

`OverlapIndex::new(u32)` returns `Result<OverlapIndex, InvalidOverlapIndex>`
and admits only 2 to 9. Replace `OverlapIndex::new(2)` with
`OverlapIndex::FIRST`, or handle the `Result` where the value comes from
input; `OverlapIndex::next_in_cycle` numbers successive sets (9 is followed
by 2). JSON with any other index is refused at deserialization instead of
importing and failing validation with E373. `Validate` is no longer
implemented for `OverlapIndex` or `OverlapPoint`: their only check moved to
construction. A parser reading `⌈1` reports the error and builds no point,
so no model holds index 1.
Code that reads a mark from text (a glyph followed by an optional digit)
calls `OverlapSpelling::read`, which returns the kind, the admitted index
and the spelling's length, or the `InvalidOverlapIndex` refusal for `1`.

## Four retired codes, and a typed speaker-code refusal

The forms CLAN CHECK accepts that were ruled legal on 2026-12-02 no longer
have codes: `ErrorCode::SecondaryStressWithoutPrimary` (E250),
`UnmatchedContentAnnotationEnd` (E346), `OtherCompletionWithoutTrailingOff`
(E354) and `NestedQuotation` (E372) are gone. Drop match arms and filters that
name them; nothing reports them. `Descend::Skip`, which only the nested
quotation rule produced, is gone too: a `ContentStructure::walk` visitor
answers `Descend::Into` or `Descend::Stop`; drop any `Skip` arm.

A speaker code's length now matters only where it names the speaker of a main
tier (at most eight characters, the longest tier name CLAN reads), so the
admission is two typed steps and the site is the step a caller stops at:

- `talkbank_model::validation::check_speaker_id` is gone. A declaration
  (a header occurrence) admits its code with
  `SpeakerSpelling::admit(code)`, which refuses a reserved character with
  `ReservedSpeakerCharacter`. A main tier's speaker goes on with
  `SpeakerSpelling::on_main_tier()`, which refuses a code longer than
  `MAX_MAIN_TIER_SPEAKER_LEN` with `SpeakerTooLongForAMainTier`, into a
  `MainTierSpeaker`; `MainTierSpeaker::admit(code)` runs both steps and
  returns `InvalidMainTierSpeaker` on either refusal.
  `report_invalid_speaker(code, &refusal, location, errors)` reports a
  refusal as E307.
- `impl Validate for SpeakerCode` is removed; nothing in Chatter called it.
  Validate a speaker through the steps above.
- `talkbank_transform`'s `SpeakerTokenError` is `Unspellable` or
  `TooLong(SpeakerTooLongForAMainTier)`; a spellable token is refused only
  when it is longer than eight characters, since an introduced speaker speaks
  on a main tier. `SpeakerRenameError::InvalidReplacement` carries that
  `SpeakerTokenError`, and `UnspellableReplacement` is gone: match
  `InvalidReplacement(SpeakerTokenError::Unspellable)` instead.
  `Unspellable` wraps the model's `UnspellableSpeaker` and prints it, so a
  token with `+` or `-` is refused here as E307 refuses it.

## A bullet as written and an admitted interval are two types

`MediaTiming` used to be both the offsets a bullet holds and an interval to
compute with, with public fields and a `Default` of `0_0`. It is now only the
admitted interval; the written offsets are `WrittenTiming`.

- `Bullet::timing` and `BulletContentBullet` are `WrittenTiming`, with the
  same public `start_ms` and `end_ms` fields, so `bullet.timing.start_ms`
  reads as before. `MediaTiming::new(start, end)` used for a bullet's offsets
  becomes `WrittenTiming::new(start, end)`. `SelectedMediaTiming` is
  `SelectedMedia<WrittenTiming>`, and the `validation::temporal` predicates
  (`starts_before`, `same_speaker_overlap`, `same_speaker_start_floor`,
  `same_speaker_end_ceiling`) take `&WrittenTiming`.
  `PointFacts::utterance_timing` returns `Option<WrittenTiming>`.
- `MediaTiming` has private fields, no `Default` and no `new`. Build one with
  `MediaTiming::try_new(start, end)` or `written.try_admit()`, which return
  `NonPositiveTiming::Empty`
  or `NonPositiveTiming::Backward` when `start >= end`. Read it with
  `start_ms()`, `end_ms()` and `duration_ms()` (a `NonZeroU64`); test
  overlap with `overlaps()` (half-open, so touching intervals do not
  overlap) and cover two with `hull()`; write it back with `written()`.
  Code that checked `start_ms < end_ms` before using an interval admits it
  once and drops the check and any `saturating_sub` on its duration.
- `OverlapMarkerInfo::estimate_onset_ms(start, end)` is
  `estimate_onset_ms(timing: MediaTiming)`: admit the utterance's bullet
  first rather than passing two integers that could be backward.
- Transcript merge: `SourcePosition::Timed` holds a `MediaTiming` (an input's
  end-of-line bullet is admitted when the input is read), and a non-positive
  one is refused with the new `MergeError::NonPositiveTiming { origin,
  reason }`. Valid inputs never hold one (E362). `TerminalBulletOutcome`,
  `BulletEdit::assembled` and `TerminalEdit::Replace` still carry written
  timing, since a draft's bullets are judged by its validation.
- The JSON Schema definition `MediaTiming` is renamed `WrittenTiming`; the
  JSON shape (`start_ms`, `end_ms`) is unchanged.
- Transcript merge: `TimedAnchor` holds its utterance's admitted interval.
  `anchor.start_ms()` still reads the start; `anchor.timing()` is the whole
  `MediaTiming`. It is not serialized.
- Transcript merge: `GemExteriorPlacement`'s public fields are now
  accessors, and its intervals are `MediaTiming` instead of
  `RangeInclusive<u64>`: `placement.donor` becomes `placement.donor()`,
  `placement.label` becomes `placement.label()` (a `&str`),
  `placement.exterior` becomes `placement.exterior()`, and
  `placement.reference_interval` / `placement.donor_interval` (`a..=b`)
  become `placement.reference_interval()` / `placement.donor_interval()`
  (read `start_ms()` and `end_ms()`). A placement can no longer be built
  outside the gem policy. A gem row whose bullet does not admit is
  `MergeError::NonPositiveTiming` instead of `MergeError::InvalidGemExterior`.
- Rediarization: `FlagReason` has a new variant, `NonPositiveBullet`
  (serialized `non_positive_bullet`), for an empty or backward bullet that
  used to be reported as `NoOverlappingTurn`; an exhaustive match adds an
  arm. `utterance_split::WordSpeakerSplitRefusal::IncompleteWordTiming`
  carries the assessment's `NonEmptyVec<WorTimingSequenceIssue>`. Use
  `issues.as_slice()` to inspect the issues or `issues.into_vec()` to take
  the underlying vector. Complete slots pass their `MediaTiming` directly
  to ownership measurement, so exhaustive matches can drop `NonPositiveWord`.
- Rediarization's `parse_turns_json` returns the admitted `DiarizationTimeline`
  with its optional producer label. `RediarizeOutcome` borrows that label
  and is the serializable summary. Read counts and findings through its
  accessors. Rejected bullet source is refused during input admission, so
  exhaustive matches can drop `FlagReason::UnparsedBullet`.
- `join_retrace`: the joined utterance's bullet is the hull of the two
  bullets (earliest start to latest end) rather than the first start to the
  second end, and a pair whose bullets are not both intervals is no longer
  joined.

## A source parse can be indexed, validated or not

New, nothing to migrate from a release: `index(&self)` returns
`Result<IndexedSourceChat<'_>, SourceIndexRefusal>`, a view borrowing the
parse, on three owners: `AdmittedSourceChat` (valid), the new
`ErrorFreeSourceChat` (from `ParsedSourceChat::admit_error_free(errors)`, a
parse with no Error-severity diagnostic and no recovery node, not
validated) and the new `DeferredTimingSourceChat` (from
`ErrorFreeSourceChat::admit_deferring_timing(rules, name, errors)`, whose
`deferred()` is the `DeferredTimingChatFile` a merge reads).
`ErrorFreeSourceChat::admit(name, errors)` is the complete validation that
`ParsedSourceChat::admit` runs. (An unreleased draft named the index method
`into_indexed()`, consuming the parse and refusing with a `RefusedIndex`
that handed it back; with a borrowing view there is nothing to hand back, so
`RefusedIndex`, `into_admitted()` and `into_owned()` are gone.) Code that
walked a parsed model to find header lines, main tiers, retraces, freecodes
or main-tier bullets, unwrapped their `Location`s and checked each bullet's
order can read `lines()` (every line in document order, as `IndexedLine`),
`header_lines()` and `utterances()` instead. Each entry holds its node and
its `SourceText` (`span()`, `text()`): `IndexedHeader` (`header()`,
`source()`), `IndexedRetrace` (`node()`, `nesting()`, `source()`),
`IndexedFreecode` (`node()`, `code()`, `source()`) and `TimedBullet`
(`source()`, `timing()` as a `MediaTiming`), with no `Option`.
`IndexedFreecode::code()` replaces `node().text()` and its `Option`.
`IndexedUtterance::selected_media()` replaces calling
`Utterance::selected_media_bullet` and looking the bullet up among the
indexed ones. Code that parsed, released the model with `into_document()`
and called `validate_construction_deferring_timing` to admit a merge input
can keep its source with `admit_error_free` then `admit_deferring_timing`.

The three owners are one generic type, `SourceChat<'s, S: Standing>`, and
their names are now aliases of it (`ErrorFreeSourceChat<'s>`,
`DeferredTimingSourceChat<'s>`, `AdmittedSourceChat<'s>`), so existing code
keeps compiling. `Standing` is sealed. `source()` borrows the owner (it
returns `&str` with the owner's lifetime, not `&'s str`); hold the owner, or
call `into_source()`, where the bytes must outlive it. `into_owned()` and
`into_source()` are now on every standing. `IndexedHeader::line()`,
`IndexedUtterance::line()` and `IndexedLine::line()` return the entry's
`ModelLineIdx`, so `lines().enumerate()` and counting over `utterances()`
can go.

## A main tier's media bullets, in one place

New: `TierContent::try_for_each_media_bullet(visit)` and
`for_each_media_bullet(visit)` visit every media bullet of a main tier in
document order as a `MainTierBullet` (`Internal(&BulletState)` or
`Terminal(&BulletState)`, `state()` for either). Code that walked
`walk_content(.., None, ..)` for `ContentItem::InternalBullet` and then read
`content.bullet` separately can fold over it instead. The bullet that times
an utterance is still `Utterance::selected_media_bullet`, which reads only
top-level internal bullets.

## `build_chat` takes an ordered body and typed main tiers

`TranscriptDescription` holds its body as `body: Vec<BodyItem>`, replacing
`utterances: Vec<UtteranceDesc>` and `comments: Vec<CommentContent>`, and an
`UtteranceDesc` gives its main tier as a closed `MainTierInput`:

| Before | After |
| --- | --- |
| `utterances: vec![UtteranceDesc { speaker, text, comment: None, start_ms: None, end_ms: None, lang: None }]` | `body: vec![BodyItem::Utterance(UtteranceDesc::new(speaker, MainTierInput::Text(text)))]`, `speaker` a `MainTierSpeaker` from `MainTierSpeaker::admit(SpeakerCode::new(code))?` |
| `build_chat(&desc)` | `build_chat(desc)`: the description is consumed; clone it first to build it twice |
| blank `text`, skipped when nothing else was stated | refused with `UtteranceBuildError::BlankText`; leave the body item out |
| `comments: vec![c]` (written at the end of the header block) | `BodyItem::Comment(c)` before the first utterance, written in the same place; place later ones between the utterances they belong between |
| `start_ms: Some(a), end_ms: Some(b)` | `timing: Some(MediaTiming::try_new(a, b)?)` (or `.with_timing(..)`), an admitted interval; half a timing, or an empty or backward one, cannot be stated |
| `lang: Some("spa".into())`, written only when it differed from the primary language | `language: Some(LanguageCode::new("spa")?)` (or `.with_language(..)`), a secondary language the description declares; the primary language is refused (`UtteranceBuildError::PrimaryLanguage`), as is an undeclared one (`UndeclaredLanguage`), so state no precode for the primary language |
| a `[- code]` precode or terminal bullet in `text` plus `lang` or `start_ms`/`end_ms`, the field overwriting the text | refused with `UtteranceBuildError::StatedTwice`, naming `UtteranceFact::Language` or `Timing`; state each fact once |
| CHAT text rendered from typed values, then parsed | `MainTierInput::Typed(TypedMainTier::new(content, ending))` with `with_linkers`, `ending` a `TierEnding` (a bare `Terminator` converts; `TierEnding::terminated_with(terminator, postcodes)` adds postcodes), `content` a `NonEmptyVec<UtteranceContent>` built with the model's constructors |
| `Err(BuildChatError::Build(message))` for an utterance | `Err(BuildChatError::Utterance { position, speaker, error })`, `speaker` a `MainTierSpeaker`, `error` an `UtteranceBuildError`: `TextRefused { diagnostics }`, `BlankText`, `StatedTwice(fact)` (`UtteranceFact::Language` or `Timing`), `PrimaryLanguage { language }`, `UndeclaredLanguage { language }` or `NeedsCaOption { location }` |

The typed route applies what the fragment parser applies beyond reading
characters (the `@Options` interpretation and the trailing-bullet rule), and
`validate_construction` admits the built file exactly as before. A
converter that rendered its typed values to text for `build_chat` can build
the nodes instead and delete its text writers.

## A complete `%wor` slot holds an admitted interval

`CompleteWorTimingSlot::interval()` returns the slot's `MediaTiming`, and
`WorRecordedInterval::admit()` admits any recorded pair. Use them instead
of `WorRecordedInterval::is_positive`, which is removed: replace
`interval.is_positive()` followed by reading the offsets with
`interval.admit()`, then fold intervals with `MediaTiming::hull` and write
a bullet with `Bullet::from_timing`.

## Utterance languages: one baseline, one membership proof, one writer

A `[- code]` precode naming the declaration's primary language is warned about
(W780, the error E780 until 2026-12-04), and nothing in Chatter writes one.

- `DeclaredLanguagesRef::member(code)` returns `Option<DeclaredLanguage>`, a
  proof that the code is declared, with `role()` (`DeclaredRole::Primary`,
  `Secondary` or `Further`) and `shortcut_alternate()` (what a bare `@s`
  switches to). Decide a code's role through it instead of comparing against
  `primary()` or `additional()` yourself. `DeclaredLanguage` is an enum,
  `InForce(InForceLanguage)` or `Switch(SwitchLanguage)`, and
  `TierContent::write_in_force_language` / `write_switch_language` take the
  matching proof, so a writer never decides the role a second time.
  `DeclaredRole` is `Serialize`.
- To put a whole utterance in a language, call
  `TierContent::set_utterance_language(declared.member(&code)?)`. It writes
  `[- code]` for a switch and removes the precode for the primary language,
  and returns which (`UtteranceLanguageWrite::Precode` or `InForce`). Writing
  `language_code` directly can produce E755 or W780. `build_chat` writes
  through it too. A `NonEmptyVec<LanguageCode>` borrows as a declaration with
  `DeclaredLanguagesRef::from_non_empty`, which cannot refuse.
- `SharedValidationData::default_language()` is removed. A built
  `ValidationContext` now starts with `tier_language` set to the
  declaration's primary language (the language in force for an utterance
  without a precode); read `tier_language` instead. A word-level caller that
  set `with_tier_language(None)` to mean "the file default" should leave the
  field as built.
- `LanguageCodes::retag` is removed. Relabelling a code is one file-level
  operation: build `Relabel::new(source, target)` (it refuses a code
  relabelled as itself with `SameCode`), then `ChatFile::plan_relabel(relabel)`
  gives a `RelabelPlan` (`relabel()`, `before()`, `after()`,
  `moves_declaration()`) and `ChatFile::write_relabel(&plan)` moves
  `@Languages` and every `@ID` language field together, returning
  `RelabelledHeaders`. A merged code keeps the earlier position in both, so
  the primary language keeps its place.
- New: `OpeningHeader` (admitted by `TryFrom<Header>`, refusing a kind with
  its own place as `UnplaceableHeader`) and
  `ChatFile::insert_opening_header`, which writes it at the end of the
  opening headers, before the first utterance, gem, `@New Episode` or
  `@End`. Use it instead of choosing a line for an added `@Comment`.
- New: `Display` for `utterance_split::TierInvalidationReason`, a reason in
  plain words for a message or `@Comment`; write it instead of `{:?}`.
- `talkbank_transform::retag_language` takes a `Relabel`; `RetagStats`
  implements `AddAssign` and gains `utterance_scopes_removed` and
  `id_languages`, and `RetagRefusal` gains
  `NamesCodeInMixedMarker`, `UndeclaredScope` and `ShortcutMeaningChanges`.
  Update exhaustive matches and struct literals.
- `Utterance::language_switch_rewrite` returns `None` for a target that the
  declaration does not list, rather than a rewrite that writes an undeclared
  precode.
- `Word::language_marker_mut` is removed: a word's language marker has one
  writer. `Word::language_slot_mut()` returns a `LanguageSlot`, the proof
  that the word can take a marker, or a `LanguageSlotRefusal` (a phonetic
  form, or a form marker in the one suffix slot); `LanguageSlot::marker()`
  reads what it holds and `LanguageSlot::write_language(&mark)` writes a
  `WordLanguageMark` and cannot fail. A mark is the smallest marker for a
  decided language (`DeclaredLanguagesRef::word_mark_for`,
  `DeclaredLanguage::word_mark_in`) or `WordLanguageMark::explicit(code)`
  for `@s:code`; to relabel `@s:old` as `@s:new`, write
  `WordLanguageMark::explicit(new)` where `marker()` is `Explicit(old)`.
  `Word::language_slot()` reads the marker held, or the refusal.
  `WordLanguageMarker` implements `WriteChat`, the one spelling of a marker.

## A merge donor's primary language is the reference's

`merge_chat_files` and the other structural merge entry points refuse a donor
whose first `@Languages` code is not the reference's first code, with the new
`MergeError::PrimaryLanguageMismatch { reference: LanguageCode, donor:
LanguageCode }`, checked after the subset rule (`LanguageMismatch`). Update
exhaustive matches on `MergeError`. A caller that merged such a pair on
purpose has a mispaired recording or a donor transcribed in the wrong
language; fix the donor, since re-expressing it would change the language of
every unmarked donor utterance.

## A timed pause is built from a length, never from arbitrary text

`PauseTimedDuration::new` is no longer public, and `PauseTimedDuration` has
no JSON reader of its own: it was a route from any text (`"abc"`) to a
pause that wrote `(abc)` and read as a pause with no length. The projection
is now made only by `TimedPause`, from an admitted spelling or from a
length.

| Before | After |
| --- | --- |
| `PauseTimedDuration::new(text)` | `TimedPause::new(text)?` (refuses a spelling that is not a pause payload with `InvalidTimedPauseSpelling`), then `.projection()` |
| `PauseTimedDuration::Unsupported(text)` | `PauseTimedDuration::BeyondProjection(spelling)`: only an admitted spelling whose whole seconds exceed `u32`, valid CHAT, never reported by validation, as before |
| `serde_json::from_value::<PauseTimedDuration>(v)` | `serde_json::from_value::<TimedPause>(v)`, which admits the spelling; the wire (`{"seconds": "1.5"}`) is unchanged |
| `TimedPause::new(format!("{s}.0"))` or `format!("{m}:{s:02}.0")` written by the caller | `TimedPause::from_length(PauseLength::from_whole_seconds(s))`, or `PauseLength::from_millis(ms)?` (refused only beyond `u32` whole seconds with `PauseLengthBeyondProjection`) |
| `duration.has_validation_issue()` on a `PauseTimedDuration` | removed: the projection was never a validation issue (an overflowing pause is valid CHAT), so the derived tag was wrong; match `Parsed` or `BeyondProjection` instead |

`TimedPause::from_length` writes `S.F` below a minute and `M:SS.F` from a
minute up, hours as minutes (`75:00.0`), the fraction with its trailing
zeros dropped and one digit kept. What it writes reads back, through both
parsers, as an equal `TimedPause`. No parsed file's verdict changes: a pause
token whose payload is not a pause spelling is flagged by both parsers as
before.

## Number readings are words

`talkbank_transform::num_words::expand_number` returns
`Result<SpokenNumber, NoSpokenReading>` instead of a `String` that was the
token itself when there was no reading. `SpokenNumber` is a nonempty
sequence of admitted `WordText` (`words()`, `into_words()`), and
`Display` writes them with one space between them. Every reading is the
same, word for word.

| Before | After |
| --- | --- |
| `let text = expand_number(token, lang); if text != token { .. }` | `if let Ok(spoken) = expand_number(token, lang) { .. }` |
| `expand_number(token, lang)` used as text | `expand_number(token, lang).map_or_else(\|_\| token.to_owned(), \|spoken\| spoken.to_string())` |
| `text.split(' ')` or `text.contains(char::is_whitespace)` to find the words | `spoken.words()`, each a `WordText` ready for `Word::new`; one word is `spoken.words().len() == 1` |
| spelling `21st` to have an ordinal read | `spell_number(Numeral::Ordinal(21), &language)` (English 0 to 9999, Dutch 1 to 1000), and `Numeral::Cardinal(n)` for a cardinal |

English compounds stay two words (`twenty first`), as the CHAT manual asks.
A token whose reading would not be word text (a hyphen compound such as
`17-year-old.` whose rest holds a character word text refuses) now has no
reading, where the string version returned text that was not a word.

## A participant's code is an admitted spelling

`ParticipantDesc::id` is a `SpeakerSpelling` (the character rule, all a
declared code must meet) instead of a `String`, and
`ParticipantDesc::new` takes one:
`ParticipantDesc::new(SpeakerSpelling::admit(SpeakerCode::new("CHI"))?, role, corpus)`.
A code the rule refuses is refused where it is made, where it used to be
written into the headers and reported by validation (E307). A
`MainTierSpeaker` exposes the same proof with `spelling()`, and both
`SpeakerSpelling` and `MainTierSpeaker` derive `Hash`, so a declared
participant and a main tier's speaker compare and key one map without
admitting either again. `NonEmptyVec::last_mut` is now public.

The character rule is now exactly the class both parsers read as a speaker:
a nonempty code of ASCII letters, digits, `_`, `'`, `+` and `-`.
`SpeakerSpelling::admit` returns `Result<SpeakerSpelling, UnspellableSpeaker>`
(`Empty`, or `ReservedCharacter` naming the first character outside the
class), and `InvalidMainTierSpeaker::ReservedCharacter` is
`InvalidMainTierSpeaker::Unspellable`. A code such as `C@I`, which passed
before and wrote CHAT neither parser reads, is refused where it is made.

## Rewriting a word's whole text has one refusal

To replace a word's text with new text, admit the text and call
`Word::replace_simple_text`: `word.replace_simple_text(WordText::new(text)?)`.
Its only refusal is `WordTextRefusal`. A caller that built
`WordContents::single(WordContent::Text(text))` and called
`replace_content` carried a second refusal, `WrittenWordRefusal`, that a
single text leaf can never produce; drop that variant from its error type.

To change only the text a word begins with and keep its other leaves (a
split utterance's capital: `so+what` to `So+what`), use
`word.leading_text_mut()`, which returns a `LeadingText` only when the first
leaf is text, then `leading.replace(WordText::new(text)?)`. It replaces the
route through `WordContents::new` and `replace_content`, whose
`AdjacentRunLeaves` and `WrittenWordRefusal` cannot occur for this edit;
the one refusal left is `WordTextRefusal`.

## A participant role is a closed vocabulary

`ParticipantRole` is `Known(StandardRole)` or
`Unsupported(UnsupportedSpelling<ParticipantRole>)`. `StandardRole` lists
CHAT's roles and is the one list validation checks against.

| Before | After |
| --- | --- |
| `ParticipantRole::new("Target_Child")` | `StandardRole::TargetChild.into()` |
| a role read from text | `ParticipantRole::try_new(text)?` (refuses blank text) |
| `role.as_str() == "Target_Child"` | `role == StandardRole::TargetChild`, or `role.known()` |
| a role given on a command line | `text.parse::<StandardRole>()` |
| `validation::is_allowed_participant_role(text)` | `StandardRole::from_name(text).is_some()` |
| `ParticipantDesc::new(id, "Mother", corpus)` | `ParticipantDesc::new(id, StandardRole::Mother, corpus)` |
| scanning `@Participants` for `Target_Child` | `ChatFile::target_children()` |

`IDHeader::new`, `from_languages` and `with_role` take a `StandardRole`;
their speaker and `with_corpus`'s corpus are any `AsRef<str>`. `InsertedRoleSpec::new` and
`SpeakerAssignment::Rename::role` take a `StandardRole`, and
`MappingAssignmentError::Role` is gone. `participant_interner` is removed.

## Known language codes are constants

`language_interner` is removed: a `LanguageCode` holds its text inline.
A code fixed in the program needs no run-time admission:

```rust,ignore
let code = talkbank_model::language_code!("eng").into_code();
```

An unregistered or misspelled literal fails the build. Replace a
`LazyLock` around `LanguageCode::new` or `from_non_empty` with the
macro.

## Dates and ages are built from parts

A converter that formatted a date or age as text and read it back builds it
from typed parts instead:

| Before | After |
| --- | --- |
| `ChatDate::try_new(format!("{day:02}-{month}-{year:04}"))` | `ChatDate::from_parts(ChatYear::try_from(year)?, month, DayOfMonth::try_from(day)?)` |
| `AgeValue::from_text("20;")` | `AgeValue::from_parts(20, AgePrecision::Years)` |
| `AgeValue::from_text("2;06.")` | `AgeValue::from_parts(2, AgePrecision::Months(AgeMonthPart::try_from(6)?))` |
| `AgeValue::from_text("2;06.15")` | `AgeValue::from_parts(2, AgePrecision::MonthsAndDays(AgeMonthPart::try_from(6)?, AgeDayPart::try_from(15)?))` |
| `components.months()` as `Option<u8>` | `Option<AgeMonthPart>` (`.get()` for the number); `days()` likewise |
| `age.violates_depfile_pattern()`, `age.has_validation_issue()` | `age.problem()` (`Some(AgeProblem::..)` when invalid) |

An `@ID` age whose months exceed 11 or days exceed 30 is now invalid
(E517), and has no `components()`.

## A transcript's media is one typed description

`TranscriptDescription`'s `media_name: Option<String>`,
`media_type: Option<String>` and `media_status: Option<MediaStatus>` are one
field, `media: Option<MediaDescription>`, whose `media_type` is a
`KnownMediaType` and whose status is a `KnownMediaStatus`:

| Before | After |
| --- | --- |
| `media_name: Some(name), media_type: Some("audio".into()), media_status: None` | `media: Some(MediaDescription::new(name, KnownMediaType::Audio)?)` |
| `media_status: Some(MediaStatus::Unlinked)` | `MediaDescription::new(name, kind).with_status(KnownMediaStatus::Unlinked)` |
| `media_type: None` (meant audio) | state `KnownMediaType::Audio`; there is no default |

A type or status given without a name, which the builder used to ignore,
can no longer be written, and neither can a type or status CHAT lacks.
`MediaDescription::new` admits the name and returns a `MediaFilenameError`
for one `@Media` cannot carry; `build_chat` no longer refuses a media name
(`BuildChatError::MediaFilename` is gone).

## Closed vocabularies are a known set and a written value

Each closed header vocabulary is now two types: the closed set (`KnownNumber`,
`KnownRecordingQuality`, `KnownTranscription`, `KnownMediaType`,
`KnownMediaStatus`, `KnownChatOptionFlag`, `StandardRole`) and the value a
transcript wrote (`Number`, ..., `ParticipantRole`), which is `Known(K)` or
`Unsupported(UnsupportedSpelling<_>)`.

| Before | After |
| --- | --- |
| `MediaType::Audio` | `MediaType::Known(KnownMediaType::Audio)`, or `KnownMediaType::Audio.into()` |
| `matches!(flag, ChatOptionFlag::Ca)` | `*flag == KnownChatOptionFlag::Ca` |
| `MediaType::Unsupported(s)` | unchanged; `s.as_str()` is the text |
| matching on the known variants | `match value.known() { Some(KnownMediaType::Audio) => .., None => .. }` |

## A tier's terminator and postcodes are one ending

A postcode follows the terminator (CLAN CHECK error 75), so `TierContent`
holds one `ending: TierEnding` instead of a `terminator` and a `postcodes`
list: either `Unterminated`, or `Terminated` with the terminator and the
postcodes after it. A postcode with no terminator cannot be built or read.

| Before | After |
| --- | --- |
| `content.terminator` (an `Option<Terminator>`) | `content.ending.terminator()` |
| `content.postcodes` | `content.ending.postcodes()` (empty when unterminated) |
| `content.terminator = Some(t)` | `content.ending = t.into()`, or `content = content.with_terminator(t)` to keep postcodes already there |
| `content.postcodes = ps` with a terminator | `content.ending = TierEnding::terminated_with(t, ps)` |
| `MainTier::with_postcodes(ps)`, `with_postcode(p)`, `TierContent::with_postcodes(ps)` | removed: build the ending whole as above |
| JSON `"terminator": {...}, "postcodes": [...]` in `main.content` | `"ending": {"terminated": {"terminator": {...}, "postcodes": [...]}}`, omitted when unterminated |

## A `%wor` tier that does not fit names its misfit

A placement failure prevents timing reuse and remains independent of CHAT
validity. Placement resolves the word count before reporting any marker mismatch.

| Before | After |
| --- | --- |
| `WorTimingDrift::wor_count()` (markers counted only when a marker failed) | `WorTimingDrift::misfit()`: `WorTimingMisfit::WordCount(count)` or `Untranscribed(reason)` |
| `WorTimingDrift::untranscribed_placement()` | `WorTimingMisfit::Untranscribed(reason)` |
| `WordSpeakerSplitRefusal::WordCount { main, wor }` | `WordSpeakerSplitRefusal::DoesNotFit(drift)`, which also covers an unplaced marker (it was reported as a word count) |
| JSON `{"kind": "unplaced_untranscribed", "main_count", "wor_count", "reason"}` | `{"kind": "unplaced_untranscribed", "count", "reason"}`: the counts agree |
| JSON `units.wor` for a tier with an unplaced marker: words and markers | words only, as for a placed tier |

`WorTimingDrift` displays the reason for refusing timing.

## Smaller changes

- `RequiredIdField::read` is removed: `read_text`, through the new
  `IdFieldValue` trait, is the one reading of an `@ID` field's text.
- Error-free admission refuses a main tier holding a media bullet kept as
  rejected source or a freecode with no code text as recovery content.
  Model JSON holding one is `JsonImportRefusal::Recovered`, a parser that
  kept one without reporting it is `ParseRefusal::UnreportedRecovery`, and
  `SourceIndexRefusal::Recovered` is unreachable on every standing.
- `CacheError::PublishedNotDurable` is removed (`talkbank-llm`'s response
  cache uses the shared replacement route).
- `ParseError` has a new crate-private field, so its `Debug` output gains
  `speaker_timing: None`. `UtteranceIdx` implements `Serialize` and
  `JsonSchema`.
- `is_overlap_index_digit` is new beside `Word::replace_glue_free`.
- `TrackOwnership::of` takes a `MediaTiming`. The derived
  `ValidationTagged` impl on a timed pause's projection is removed.

## New APIs

- Language audit (`talkbank-language-audit`): `vet_precodes`,
  `PrecodeVetting`, `PrecodeVerdict`, `LabelReading`, `READING_CONFIDENCE`,
  `vet_unmarked`, `UnmarkedVetting`, `UnmarkedVerdict`, `UnmarkedUtterance`,
  `RunsRefusal`, `ReadingAbstention`, `PrecodedUtterances` and
  `UnmarkedUtterances`; `RunAbstention` is public. A precode's role is
  `Option<DeclaredRole>` (`None` for an undeclared code). Verdict fields are
  private: read them through `line()`, `code()`, `role()`, `text()`,
  `reading()` and `evidence()`, so evidence always follows from the reading.
  `Utterance::baseline_language` exposes the model's baseline decision.
- Vetted language repairs in `talkbank_transform`: one engine,
  `vetted_repair::run_vetted_repair`, with `DropRedundantPrecodes` or
  `TagLanguages`, returning `CompletedVettedRepair` with the editing draft and
  `RepairOutcome { changed, left, unmatched }`.
  Records are keyed by `MainTierLine`; two records for one line are refused
  and records matching no utterance are reported. `language_vetting` holds
  the one wire record (`EvidenceRecord`, `ReadRecord`, `ItemsByLine`,
  `Vettings`, `NotVetted`, `SourceDigest`), written by
  `chatter-languages` and read by the repairs. `SourceBoundEdit::bind` and
  `bind_order` consume a fresh draft and attach the corresponding evidence.
  `begin_edit` consumes the fresh draft for edits that use the model alone.
  `run_vetted_repair` admits all utterance
  locations before applying its plan and reports location and declaration
  failures through `VettedRepairRefusal`. Also new:
  `primary_language::promote_primary_language`; in the model,
  `DeclaredLanguage::promote` (`Promotion`, `PromotedLanguages`),
  `TierContent::reexpress_utterance_language` (`PrecodeReexpression`),
  `ChatFile::replace_language_declaration`,
  `Utterance::compare_language_declarations`, `Utterance::write_switch_language`,
  `ShortcutImpact` and
  `LanguageSource::is_shortcut`.
- `chatter-languages --format precodes|unmarked` records carry `items` and a
  main-tier `line`; `role` is `null` for an undeclared code and `file` is
  optional.
- `language_code!("eng")`, a `RegisteredLanguageCode` checked at compile
  time; `RegisteredLanguageCode::from_static` is its `const` constructor.
  `AgeValue::problem()` returns an `AgeProblem` (`Unreadable`,
  `OutOfRange` or `Spelling`).
- Shared program plumbing: `talkbank_transform::paths::inputs`
  (`readable_transcripts`, `readable_transcripts_under`, `InputRefusal`,
  `Transcripts`), `talkbank_transform::json_lines` (`write_json_line`,
  `wire_path`) and `PoolOutcome::shortfalls`.
- Word matching: `Word::lexical_key()` and
  `LexicalKey::from_external_token`; `MainTier::spoken_words()` and
  `SpokenWords::of` yield `SpokenItem` (`Word(SaidWord)` or `Code`), and
  `TierDomain::Speech` is a new variant a `match` must decide.
- Overlaps: `OverlapQuery::segment_after(opening)` (`PointSegment`,
  `SegmentEnd`, `SegmentItem`, `PartialWord`, `CutPart`),
  `OverlapQuery::region_content(opening)` (`RegionContent`, `RegionItem`,
  `RegionExtent`), `talkbank_transform::overlap_indices::splice_overlap_indices`
  (`OverlapSplice`, `OverlapSpliceError`), `PointFacts::mark_location`,
  `OverlapPointKind::glyph`, `OpeningId::kind`, `closing_kind`,
  `IndexProposal::marks()` and `EndFault::own_side_opening()`.
- Timing and media: `Utterance::selected_media_position()`,
  `ChatFile::media_headers()` and `media_headers_mut()`, and
  `WrittenSeparator::lexed`.
- `ChatFile::utterances_mut()`, `Line::as_utterance_mut()` and
  `NonEmptyVec::push`. Each known vocabulary's `FromStr` refuses with a
  typed `NotInVocabulary`.
