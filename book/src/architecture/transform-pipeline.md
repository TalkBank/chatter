# Transform Pipeline

**Status:** Current
**Last updated:** {{git-dates:page}}

The `talkbank-transform` crate provides high-level pipelines that compose parsing, validation, and serialization into reusable workflows.

Start with the [runnable library recipes](../chatter/integrating/library-usage.md)
for parsing, validation and serialization. This chapter explains the admission
boundaries and the more specialized transformation and batch-runner contracts.
Returning a model, validating it, preserving original bytes and admitting a
rewrite are distinct operations.

## Core Pipelines

### Transcript construction

`build_chat(desc)` consumes a typed `TranscriptDescription` and assembles
it into a mutable CHAT document; validation remains a separate step. It
takes the description by value, so the body's model nodes, comments and
`%com` tiers move into the built file instead of being copied; a caller
that builds one description twice clones it first. The facts a builder cannot
invent are typed in the description itself: `langs` is a nonempty list of
`LanguageCode`, `participants` is nonempty, and each participant's corpus is
a `StatedCorpus`, which refuses blank text when it is made. The builder
therefore never checks for a missing language, participant or corpus. The
recording is one optional `MediaDescription` (name, `KnownMediaType`,
optional `KnownMediaStatus`): a type or status cannot be given without a
name, the type has no default, and neither can be one CHAT lacks.
`MediaDescription::new` admits the name, so a description always holds a
`MediaFilename` and the builder has no media refusal left. Media names
accepted by `MediaFilename` as HTTP/HTTPS references are preserved verbatim,
including quotes, extensions and Unicode spelling. They are not filesystem
paths and are never fetched. Complete input spelling must pass media
representability admission before local basename/extension reduction;
malformed directory text cannot be hidden by normalization. The resulting
local stem is admitted again.

#### The body: utterances as text or as model nodes, and comments

After the header block, a description holds its body in document order,
`body: Vec<BodyItem>`, a closed enum:

- `BodyItem::Utterance(UtteranceDesc)`: one utterance.
- `BodyItem::Comment(CommentContent)`: an `@Comment` line where it stands,
  between utterances or before the first. A comment before the first
  utterance is written right after the header block, where the former
  `comments` list put it, so that list is gone: a comment has one route.

An `UtteranceDesc` names its speaker as a `MainTierSpeaker` (admitted by
`talkbank_model::validation::MainTierSpeaker::admit`: nonempty ASCII
letters, digits, `_` and `'`, the speaker alphabet `SpeakerSpelling` owns,
at most eight characters; both parsers also read `+` and `-` in a speaker
token, which validation refuses as E307), so the builder neither splices an
unchecked string into the text route's `*SPK:` prefix nor builds an
unchecked `SpeakerCode` on the typed route. A participant names its code as
a `SpeakerSpelling` (`ParticipantDesc::id`, admitted by
`SpeakerSpelling::admit`: the character rule alone, which is all validation
asks of a code declared in `@Participants` and `@ID`), so a declared code and a
main tier's speaker carry one proof: a `MainTierSpeaker` is a
`SpeakerSpelling` that also passed the length rule
(`MainTierSpeaker::spelling`), and the two compare and hash as spellings.
A participant who never speaks may have a code longer than eight
characters, as validation allows. It gives its main tier as a
closed `MainTierInput`, plus three typed facts both forms share:

- `MainTierInput::Text(String)`: CHAT main-tier text, read by the fragment
  parser in the description's `@Options` context. It serves a caller that
  holds text, such as the `new-file` command's `--utterance` flag. Blank
  text is refused (`UtteranceBuildError::BlankText`); a caller with nothing
  to say omits the body item. It used to be skipped silently when nothing
  else was stated, which made "no utterance" a second meaning of the text.
- `MainTierInput::Typed(TypedMainTier)`: model nodes, for a converter that
  builds a transcript from another format and never writes CHAT text.
  `TypedMainTier` holds the linkers, a `NonEmptyVec<UtteranceContent>`, an
  optional terminator (a CA transcript may end an utterance without one) and
  the postcodes. CHAT text first exists when the writer serializes the model.
- `language: Option<LanguageCode>`: the `[- code]` precode, a switch to a
  secondary language. The builder admits it against the description's
  `langs` when it builds the utterance: the primary (first) language is
  refused (`UtteranceBuildError::PrimaryLanguage`), since a marker repeating
  the language already in force is not written, and a language `langs` does
  not declare is refused (`UndeclaredLanguage`), since the file would not
  declare it either. This narrows only what the builder writes; validation
  of parsed files is unchanged.
- `timing: Option<MediaTiming>`: the terminal bullet, as an admitted
  interval (see [Admitted Timing](admitted-timing.md)). One field, so a start
  without an end cannot be stated (it was two `Option<u64>` fields and a
  runtime refusal), and an admitted one, so neither can an empty or backward
  bullet; the builder writes it back with `written()`.
- `comment: Option<ComTier>`: a `%com` tier on the utterance.

```mermaid
flowchart TD
    text["MainTierInput::Text"] -->|"fragment parser, @Options context"| main["MainTier"]
    typed["MainTierInput::Typed"] -->|"MainTier::new, then @Options interpretation"| main
    main -->|"language precode, timing, trailing-bullet rule"| utt["Utterance (+ %com)"]
    comment["BodyItem::Comment"] --> line["Line::Header(@Comment)"]
    utt --> file["ChatFile"]
    line --> file
    file -->|"validate_construction"| valid["ValidChatFile"]
```

The typed route goes through everything the fragment parser applies beyond
reading characters, and no more: the `@Options` interpretation
(`FragmentSemanticContext::interpret_main_tier`, which refuses a
parenthesized omission outside CA and normalizes it inside CA) and the
parser's trailing-bullet rule (`TierContent::extract_terminal_bullet`).
Node-level admission belongs to the node constructors (`WordText`,
`RetraceContent`, the scoped annotation payloads): each refuses what the
grammar cannot read in that node on its own. `WordText` holds only the
registry's word-segment characters and never begins with a character a
segment cannot begin with (the omission prefix `0`: `0ab` is the omission
of `ab`, so a word whose text began with it would be written as one thing
and read back as another). A constructor sees one node and not its
neighbours, so the guarantee is per node, not that every sequence of nodes
reads back as itself; validation and the round-trip contract below hold the
whole. Two sequence rules are held where a word's leaves are admitted, so
that no leaf is one the written form would absorb into the leaf before it:

- Two adjacent lengthenings are refused everywhere (`WordContents::new`,
  `as_written`, the producers' `WrittenWordBodyBuilder`): `no::` is one run.
- Text beginning with a digit `1` to `9` directly after an unindexed overlap
  point (`butt`, `⌈`, `2er` would be written `butt⌈2er` and read back as the
  point `⌈2` and `er`) depends on how the word writes its text, which its
  category decides (`TextWriting::of`, from the category's written prefix):
  a CA omission writes its opened body, first text through last, inside one
  pair of parentheses (`⌈(2er)`, `(all_right)`), so its first text is not
  next to the point. The same span decides what a CA omission may hold at
  all: inside the parentheses a shortening's body (text and `_`), beside them
  only non-lexical marks, and some text; anything else (`(a⌈b)`, which
  neither parser reads, `(a)+`) is `CaOmissionNotOneSpan`. The leaf
  classification is the CA normalization's own (`CaOmissionLeaf`), so what
  a parser opens and what a constructor admits are one decision. So the
  refusal (`WrittenWordRefusal`: `IndexDigitAfterPoint` or
  `CaOmissionNotOneSpan`) is the word
  constructors' (`Word::from_content`, `from_marked_content`, `with_content`,
  `replace_content`, word JSON), each with the word's own category, and the
  builder's, which writes bare: `Word::from_written_body` takes a
  `PrefixCategory`, the categories a prefix spells, so a producer cannot
  claim a CA omission for pieces it appended without parentheses. A CA omission word's own leaves
  (`Word::contents`) therefore go back into a CA omission word and are
  refused by one that would write them bare. Leaves no written form can glue
  (`GlueFreeContents`: one leaf, a `%wor` display spelling, a redaction's
  letters) go in through `Word::replace_glue_free` with no refusal.
  Rewriting a word's whole text (capitalizing a pronoun) is
  `Word::replace_simple_text(WordText)`: one text leaf is glue-free, and
  inside a CA omission's parentheses it is the whole body, so the verb has
  no refusal of its own and the caller's one refusal is `WordTextRefusal`,
  from admitting the new text. Building the same single-leaf content and
  calling `replace_content` reaches the same word but returns a
  `WrittenWordRefusal` that cannot occur, which a caller then has to carry
  beside the first. Changing only the text a word begins with (a split
  utterance's capital, `so+what` to `So+what`) is
  `Word::leading_text_mut()`, which lends a `LeadingText` only for a word
  whose first leaf is text, and `LeadingText::replace(WordText)`, which
  keeps every other leaf and has no refusal either: an index digit after an
  unindexed point needs a point before the text, and the first leaf has
  nothing before it; the leaf after it was not text (one leaf per run), and
  the replacement is text as the old leaf was; and a CA omission's
  parenthesized span runs from the first text leaf to the last, which stay
  where they were. Both verbs take a `WordText`, so `WordText::new` is the
  one admission and `WordTextRefusal` the one refusal a rewriting caller
  carries.

The writer and the admission read one definition of the parenthesized span
(`parenthesized_span`): the writer once wrapped each text leaf of a CA
omission on its own and wrote `(all_right)` as `(all)_(right)`, two
shortenings. The builder returns a mutable `ChatFile` for both inputs, and
`validate_construction` admits it by the same full validation as parsed
input: there is no second admission.

A fact stated twice is refused, never settled by precedence: text that
already holds a `[- code]` precode or a terminal bullet, given `language` or
`timing` as well, is refused. Builder failures for one utterance are typed
(`UtteranceBuildError`), with the utterance's place in the body.

What the typed route guarantees, held by a contract test over the reference
corpus and an authored CA document: the written text of a typed document
reads back, on both parser backends, into the model that was built.

#### Nodes a converter builds from values, not spellings

Two nodes carry a spelling CHAT decides, and a converter holding the value
should not write it:

- **Timed pauses.** `TimedPause::from_length(PauseLength)` writes the pause
  from a length (see [Timed pause admission](chat-model/chat-model.md#timed-pause-admission));
  the converter never spells `(M:SS.F)`.
- **Spoken numbers.** `talkbank_transform::num_words` reads a number as
  words. Its result is a `SpokenNumber`: a nonempty sequence of `WordText`,
  each admitted when it is made, so a caller building word nodes takes the
  words as they are and never splits a string on spaces. Two entry points
  share every composer:

  ```text
  token text --expand_number(token, lang)--> Result<SpokenNumber, NoSpokenReading>
  Numeral    --spell_number(numeral, lang)-> Result<SpokenNumber, NoSpokenReading>
  Numeral = Cardinal(u64) | Ordinal(u64)
  ```

  `expand_number` reads a written token (`42`, `21st`, `1950s`, `$12`,
  `21-22`, `17-year-old`); `spell_number` reads a number its caller already
  holds, with what it is read as (`Numeral`), so the caller does not spell
  `21st` to have it read back. A refusal (`NoSpokenReading`) means Chatter
  has no decided reading: the token is not a number it reads, the language
  has no table, or the value is outside a composer's range. The caller
  keeps its own token; nothing is partially rewritten. The readings are the
  ones `expand_number` gave as a string before, word for word: English
  compounds are two words (`twenty five`, `twenty first`), as the CHAT
  manual asks (it reserves the hyphen for morphemicization). Ordinals are
  read for English (0 to 9999) and Dutch (1 to 1000) only.

  The composers build words, not text: a table phrase (`one thousand`) is
  admitted into words where it is read from the table, a compound is two
  word sequences put one after the other, and a word that changes
  (`hundred` to `hundredth`, `fifty` to `fifties`, `seventeen` to
  `seventeen-year-old`) is admitted again as one word. `Display` writes the
  words with one space between them, for a caller that holds text.

  Times, ranges and currency are not `Numeral` inputs: CHAT has no decided
  spelling for a typed time or range, so none is invented. The token
  readings `expand_number` already gives (`21-22` as two cardinals, `$12`
  as `twelve dollars`) are kept unchanged.

### Parse + Validate

`parse_and_validate(source, options)` returns
`Result<ParsedChatFile, PipelineError>`. Its closed variants retain the phase
selected by `ParseValidateOptions`. `Parsed` owns an `ErrorFreeChatFile`.
`Validated` owns an `ErrorFreeChatFile<ValidChatFile>`, including the validation
policy, transcript name, validation findings and computed alignment. Both retain
parse warnings. `with_validation()` selects structural checks and
`with_alignment()` also computes tier alignment. The default selects parsing.

```mermaid
flowchart TD
    source[CHAT source] --> observed[SourceParseAttempt owns source extent and findings]
    observed --> parsed[ErrorFreeChatFile of SourceChatFile]
    observed --> refusal[ParseRefusal retains original failed attempt]
    parsed --> align[Consume align]
    align --> aligned[ErrorFreeChatFile of AlignedChatFile]
    aligned --> observe[Consume observe_validation]
    observe --> attempt[ErrorFreeChatFile of ValidationAttempt]
    attempt --> inspect[Borrow model and completed outcome]
    attempt --> split[Consume into_validation_result]
    split --> valid[ErrorFreeChatFile of ValidChatFile]
    split --> rejected[ErrorFreeChatFile of ValidationFailure]
    valid --> read[Sealed immutable document readers]
    rejected --> read
    inspect --> read
```

Required validation and sanitization keep the original EOF through alignment.
The caller can receive parse diagnostics without detaching them from the parse
that owns them. A sink that discards borrowed diagnostics needs no copy. When
the parse is refused, its original model, if available, remains part of the
failure.


`align()` computes every utterance's alignments (total; mismatches are
recorded for validation to report), and `observe_validation(rules, sink,
name)` on the aligned owner retains either model outcome in an
immutable parse owner. `validation_result()` borrows the accepted or rejected
record. `validation_diagnostics()` borrows its model findings. The separate
`warnings()` accessor retains the input parser findings.
`into_validation_result()` consumes that observation into the matching
owning phase. Both branches keep the input parse warnings, rules, transcript
name, findings and computed model state. A rejected model retains parse
admission for diagnostic inspection. Complete model validity comes from the
accepted variant.

Diagnostic fixtures use this path to inspect source-located findings and model
content together. They avoid releasing a mutable AST, cloning it for validation,
or rebuilding its source. `validated()` provides the required-success entry
point. Its failure type remains `ValidationFailure`; consumers needing input
parse warnings alongside failure use the observation path.

### Editing and raw-model release

```mermaid
flowchart TD
    owner[Immutable admitted owner] --> edit[Consume into ChatFileEdit]
    edit -->|admit or validate| completion[Check recovery and withdraw derived evidence]
    completion --> completed[Immutable EditedChatFile payload]
    completion --> refused[RefusedChatEdit with repair candidate]
    refused --> edit
    completion -->|direct validation refuses recovery| observed[ValidationFailure with the edited model]
    completed --> construction[Construction validation]
    construction --> valid[ValidChatFile with fresh computed results]
    construction --> observed
    owner --> release[Consume raw release]
    edit --> release
    release --> raw[Mutable ChatFile with unknown source health and uncomputed metadata]
```


All admitted owners expose immutable model access. `into_editable()` consumes
an owner into `ChatFileEdit`. `edit_copy()` copies its model and original parse
warnings into a separate edit while the existing owner retains its complete
record. It avoids copying validation diagnostics and transcript-name storage
only to discard them immediately.

`ChatFileEdit::admit()` checks recovery structure and withdraws source parse
health, alignment results and alignment diagnostics in one line pass. Success returns the distinct
`EditedChatFile` payload. Refusal retains the candidate and recovery site for
correction. Drafts cannot supply `ErrorFreeDocument` or `ErrorFreeUtterance`.
Low-level draft model access remains available for editing and observation.

`ChatFileEdit::validate()` composes completion and construction validation
for callers such as transcript sanitization. Redaction borrows the draft,
then consumes it through this transition under the input's rules and name.
The edited model is checked afresh. If completion finds an unreadable line,
the same candidate and observed recovery enter the reported validation
refusal without scanning the draft again.

The default parse owner's `into_document()` and both accepted and rejected
models' `into_unchecked()` withdraw source parse health, alignments and alignment
findings before returning mutable data.
The edit owner's raw release shares the same withdrawal kernel. Source readers
borrow the immutable owner. A raw model released for mutation requires
construction validation before it can supply fresh model evidence.

Completed edits validate as typed constructions. `PreparedConstruction` owns
the prepared model through validation and failure withdrawal. Its completed-edit
entry uses the carried metadata-withdrawal evidence directly. The general raw
construction entry still checks each utterance's existing provenance.

Read-only CHAT/JSON, rewrite, merge and speaker-transform consumers borrow
`ErrorFreeDocument`. `SourceBoundDonorSelection` holds one-word borrowed views
tied to its owners. JSON Schema validation checks the emitted representation.
In-place language and retrace editors take `&mut ChatFileEdit` and leave final
admission to the consuming owner. Media/timing reconciliation
(`reconcile_media_timing`) consumes the `ChatFileEdit` instead and completes
it: a timing transform's output holds fresh timing beside a declaration that
may still say `unlinked`, so it cannot be an admitted owner before the
transition, and each resulting `MediaTimingState` holds the completed edit
that construction validation consumes. `ValidChatFile::into_editable()` and
`PendingTimingChatFile::edit_copy()` open that edit for a producer holding a
bare valid transcript or a pending-timing snapshot. Merge drafts use construction validation for
their assembled output, including inputs from completed edits.

CLI formatting retains `SourceSnapshot` with its completed `Rewrite` in
`PreparedNormalization`. Repair diagnosis retains that snapshot with its
`PostCheckedFix` in `SourceFix`. Consuming publication uses these associated
owners, removing the former independently supplied source/fix comparison.
The experimental CLI transforms retain `SourceSnapshot` during editing.
Completion admits and renders once, then a private `PreparedTransform` carries
those bytes and that snapshot into staged publication. Preview uses the same
admission. Internal edit-admission failure and filesystem publication failure
have distinct typed outcomes.

| Need | Entry point and boundary |
|---|---|
| Reuse a parser | `parse_and_validate_with_parser(&parser, source, options)` |
| Receive diagnostics as they are produced | `parse_and_validate_streaming(source, options, &sink)`; this still takes the whole source string, not chunks of input |
| Preserve the input filename for filename-dependent rules | `parse_file_and_validate(path, options)` or a named variant taking `TranscriptName` |
| Retain immutable validation evidence | `parse_validated_with_parser` returns `ValidChatFile` under an explicit validation policy |

The non-streaming parse-only path rejects parser errors. Streaming parse-only
is for readers: it can return recovered content alongside error diagnostics,
so its `Ok(ChatFile)` is not a valid-input verdict and cannot reach a writer. Required validation uses the shared checked
producer; internal failures remain separate from CHAT findings. See the
[tested parsing recipes](../chatter/integrating/library-usage.md#parsing-and-validating-a-chat-file)
and [diagnostic contract](../chatter/integrating/diagnostic-contract.md).

`PipelineError::from(ValidatedParseError)` owns the error-summary conversion.
Parse rejection keeps its diagnostics but discards the parse product; ordinary
validation rejection keeps its complete diagnostic list. Incomplete validation
retains the rejected document, policy and transcript name as well as diagnostics.
Internal failure takes precedence, even when the model also has unknown
provenance. A parse rejection is
`ValidatedParseError::Refused(ParseRefusal)`, and only `ErrorFreeChatFile::admit`
makes a `ParseRefusal`, after classifying any internal failure; so a parse-error
refusal holding an internal diagnostic cannot be written, and the conversion
does not re-examine the diagnostics. These are distinct failure states,
not interchangeable ways to report invalid CHAT. Boundary tests exercise the
conversion with real model admission and explicitly injected tool faults;
they do not prove that each failure is reachable from authored CHAT source.

### Source-bound preservation versus replacement

Repairs such as `fix-s` move the original bytes, file path and open file
identity into a `SourceBoundEdit` with an error-free parse. One canonical
write walks the model and matches
the source incrementally. Every completed line advances the source cursor
and supplies that line's byte range. A mismatch or unmatched suffix refuses
the edit before any model mutation. The fresh draft can bind evidence for its
original bytes, or it can enter editing for a repair that needs no external
decision. Both transitions consume the fresh draft. Only an editable draft
exposes general mutable access and can finish. An evidence-bound draft must
first go through its repair engine, which returns the same source owner and
the outcome. The draft stores each original
line with its range. When the original lines have distinct, increasing
source starts, that order authorizes binary search for a matching line
after a replacement or deletion. Equality still decides whether the
located candidate is the original line. Unlocated or reordered original
models use matching in document order. After edit admission, a retained
line copies its matched source bytes and a changed line writes directly
to the output sink.
`EditedSource` returns the output and edited model with the same original
buffer and file identity. The CLI uses the edited model for diagnostics and
the original snapshot to recheck the destination before and after staging
the replacement. This keeps one copy of the original buffer throughout the
repair.

```mermaid
flowchart LR
    Input["Original bytes, file identity and error-free parse"] --> Match["Match canonical output and retain each line range"]
    Match -->|Divergent source| Refused["Refuse source binding"]
    Match -->|Complete match| Bound["Fresh draft owns the source ranges and original model"]
    Bound -->|begin_edit| Edit["Editing draft"]
    Bound -->|"bind or bind_order"| Evidence["Draft with evidence for its exact source"]
    Evidence -->|"Apply the admitted repair"| Edit
    Evidence -->|Refusal| Stop["No draft for publication"]
    Edit -->|finish| Edited["Admit edited lines"]
    Edited --> Retained["Copy retained source ranges"]
    Edited --> Changed["Write changed lines to the same sink"]
    Retained --> Output["EditedSource carries original bytes, file identity, output and model"]
    Changed --> Output
    Output -->|Write requested| Publish["Recheck the original snapshot around staging"]
```

`TreeSitterParser::admit_planned_tiers` selects a tier-removal policy from the
headers of the same producing parse. It fully validates the retained document;
this does not certify original bytes when replacement was selected.
`AdmittedReplacement::into_disposition` consumes that result and distinguishes:

- `AdmittedDisposition::Preserved(AdmittedPreservation)`: no replacement was
  selected and no concrete tier was removed. The capability binds complete
  admission to the exact original source, including its formatting.
- `AdmittedDisposition::Replaced(AdmittedReplacement)`: only the retained
  document is admitted. Even a selected replacement that matched no tier cannot
  manufacture original-source admission through this transition.

`AdmittedSourceChat::from_preservation` transfers the opaque preservation
capability directly to an unchanged-output proof without parsing again or
accepting independently supplied source/model arguments. Editing still consumes
admission and requires fresh checked construction before output. Recovery and
internal failures cannot produce either successful admission state.

`TreeSitterParser::admit_word_timing_plan` additionally supports
`WordTimingPlan::PreferRetained`. Its producer defers concrete `%wor` candidates
and their own diagnostics while lowering every other component normally.
Complete original admission retains valid timing, including partial timing and
legal stale sidecars; reusability is a separate downstream decision. If original
admission fails, the plan physically omits only the concrete word tiers the
evidence names (their own lowering failed, or a validation error lies inside
their source span), binds those diagnostics to each removal receipt, and
validates the reduced document again; errors located in no word tier remove
every remaining word tier. It requires complete retained admission before
returning a word-timing replacement receipt, never clears recovered-model taint
and never filters diagnostic codes. Internal producer failures cannot select
regeneration. The [word-timing chapter](wor-timing.md) describes the loop.

Components parse and lower once. `LoweredAdmission<Plan>` carries the decided
plan with its original source, parser findings and model. Assembly consumes
that record into `WordTimingCandidate<WordTimingInput>`. Validation transfers
its context and model together into the actual admitted or rejected state.
`reduce(self)` exists on the rejected state and consumes its own failure.
Finalization consumes the admitted owner, keeping its source and receipts
associated through the output boundary.

`ValidationFailure::into_rejection` returns `RejectedChatFile`. Consuming
`plan` produces `PlannedChatRepair<Plan>` against the original immutable model
and findings. Consuming `apply` lends the same draft to the plan application
and completes admission into `ErrorFreeChatFile<EditedChatFile>`. Construction
preparation selects complete or timing-regeneration validation for the repaired
state. Receipt insertion carries that phase forward, with no repeated removal
history scan. Callback errors abort the local attempt. Word-tier entries and
model payloads move throughout the loop.

`WordTimingPlan::Preserve` requires complete original admission and is
appropriate for pass-through or preservation policies.

The plan's phases are types. Lowering consumes a `PlanEntry`, either already
decided or a header callback, and retains the decided plan inside the same
lowered owner as the producing source, so nothing can route a tier or read a selection before the
decision. Each decided plan implements `TierRouting`: `RetainAll` (plain
parsing) and `TierRemoval` (nothing, or a fixed selection with its removal
receipts) never defer a tier, and their deferred type is uninhabited, so their
utterances carry no word candidates by type;
`WordTimingDecision::PreferRetained` defers word tiers and makes no removal
receipt during lowering. Removal receipts and deferred candidates therefore
never coexist in one plan.

```mermaid
stateDiagram-v2
    [*] --> Decided: admit_replacing_tiers, plain parsing
    [*] --> AfterHeaders: admit_planned_tiers, admit_word_timing_plan
    AfterHeaders --> Decided: every header lowered, callback runs once
    Decided --> RetainAll: plain parsing, every tier lowers
    Decided --> TierRemoval: route removes selected domains
    Decided --> WordTimingDecision: route defers word tiers
    TierRemoval --> AdmittedReplacement: complete validation
    WordTimingDecision --> AdmittedReplacement: Preserve, complete validation
    WordTimingDecision --> WordTimingAdmission: PreferRetained, candidate loop
```

### Source-bound utterance partitions

`utterance_split::UtteranceSplitPlan` selects morphology-domain or original-word
timing-domain assignments against one borrowed utterance. Execution accepts no
second model or assignment vector. It refuses count drift, disjoint child runs,
boundaries inside indivisible groups/replacements and separator-stranding
boundaries. Child-label magnitudes do not determine allocation sizes.
Execution returns `SplitOutcome::Unchanged` when every slot names one child, so
the caller keeps the utterance it holds and nothing is copied; only
`SplitOutcome::Split` rebuilds children. Admission also takes how every child
before the last ends (`EarlierChildEndings`): the terminator the caller's
segmenter stated at each boundary (`Stated`, one `BoundaryTerminator` per
boundary, refused by count otherwise) or a period at each (`Period`, written
down by the caller rather than taken for it). The rebuilt child carries that
terminator on its main tier and on the `%wor` tier partitioned for it; the
last child keeps the source's own terminator.

One pass routes free-text dependent tiers to the first child and records
losses against the exact original entries. A corroborated `%wor` partition
carries its producing tier. If a structurally admitted edit supplies a second
identical tier, losing that entry still produces an invalidation receipt.
Complete measured word timing supplies the children's main-tier intervals.
Rebuilt children go through checked construction before output.

The authored `content/split-metadata.cha` reference combines utterance-language
metadata, linkers, postcodes, measured word timing and tier retention policies.
Language and coarse parent spans accompany every child; linkers and free-text
tiers accompany the first, while the original terminator and postcodes accompany
the last. Positional phonology and document-scoped coreference are invalidated
with receipts pointing to their original tiers. Count-drifted timing is neither
retained nor replaced by the parent's whole-turn bullet.

Partition admission carries the producing `ErrorFreeUtterance` through
each slot inventory and into child construction. An unreadable
main-tier bullet is refused before this capability can be created. A
`MorphologySplitSource` counts the extraction slots of each root once and
retains the exclusive slot end of each occupied root. The caller can get the
label count and try another proposal against that same source inventory after
a refusal. Original-word timing uses the occupied roots of its own projection.
Measured speaker assignments derive those roots from the complete timing slots
already bound to the source.

Admission detects disjoint labels and keeps only the first slot of each later
child. A cut inside an occupied root refuses the whole proposal. A cut between
occupied roots examines the intervening source items. It starts the new child
at the first retrace in that gap, when present, keeping the retrace with the
material it introduces. Admission borrows content as nonempty first and last
groups with optional interior groups.
Rebuilding consumes that ordering through a cardinality-preserving producer;
readers cannot create empty buckets, omit an endpoint or supply another source.
The word-tier partition receives the same producer-owned affiliations, including
leading word-tier separators, rather than an independently supplied group count.
`WorMainTierProjection` constructs each selected word's `WorSourceContent`
against its producing main tier. Count matching, lexical corroboration and
complete timing retain that borrowed root, position and the producing sidecar.
An ordinary timing split consumes the same projection used to place its cuts.
A speaker split keeps the complete witness used before inference. A morphology
split uses its separate extraction domain for cuts and corroborates timing
only when it has a sidecar to partition.

Partitioning streams the admitted roots through the starts of later children.
Each copied word and its recorded interval enter the same group. Separators
follow the preceding word's child, with leading separators assigned to the
first child. Before writing any child main-tier bullet, the partition checks
whether every child's words have complete positive timing. It retains the
computed hulls in the child partitions and installs each sidecar and its
admitted terminal bullet in one edit. A partial split keeps the recorded
word bullets on the sidecars. Rebuilding does no lexical rematch of the
child tiers.

```mermaid
flowchart TD
    source[ErrorFreeUtterance] --> slots[Source proof and occupied root ends]
    timing[Complete speaker timing slots] --> slots
    labels[Proposed labels] --> runs[Starts of later runs]
    slots --> admission[Admit cuts against source roots]
    runs --> admission
    admission --> unchanged[Unchanged source]
    admission --> refusal[Refused proposal]
    admission --> groups[Nonempty source groups and earlier endings]
    timing --> partition[Partition sidecar and derive hulls]
    groups --> partition
    groups --> route[Route dependent tiers once]
    partition --> publication[Admit main-tier hulls for the whole split]
    publication --> route
    route --> receipts[Source-bound tier loss receipts]
    route --> children[Rebuilt children in order]
    children --> checked[Checked construction]
```

The final child inherits the source's terminator **including absence**. CA
intonation contours can end an utterance without a separate terminator. Each
child receives its ending directly at construction. Earlier children take their
admitted endings, while the final child's original contour, ending and
postcodes stay together.
The authored `tiers/wor-replacements.cha` control additionally preserves spoken
original-word timing through single- and multiple-word replacement targets.

`utterance_split::WordSpeakerSource` admits complete source timing before
requesting acoustic inference and keeps its immutable source borrow through
that request. `bind_timeline` then establishes `WordSpeakerSplitPlan`, without
rematching timing or accepting another source. The convenience split-plan
constructor performs those same transitions when evidence already exists.

Complete timing retains `CompleteWorTimingSlots`: a mandatory first slot and an
ordered tail, rather than a vector whose nonempty proof is lost at an accessor.
Speaker admission measures that first slot before constructing
`WordSpeakerOwnership`. Its first distribution and ordered tail travel unchanged
through the plan, outcome and consumed parts. Neither stage can substitute an
empty population; acoustic gaps and ties remain genuine refusals. Ownership
serialization remains a JSON array in source-word order. These collection APIs
provide infallible `first`, `following`, `len` and ordered iteration, not slice
indexing or mutable-vector access.

Complete timing and unique acoustic winners do not establish structural
divisibility. Speaker changes inside an annotated or nested group refuse with
the underlying partition error; a change before the whole group preserves its
content and corroborated child word tiers. Replacements retain their spoken
original's timing, including when the replacement target contains several words.

The split plan adds measured word-level speaker ownership to that same partition
owner. It requires complete, lexically corroborated `%wor`, uses
union-of-held-time attribution from `rediarize`, and refuses uncovered or tied
words. It never picks the nearest turn or carries a previous speaker through a
gap. Returning to a prior speaker creates a new contiguous child run rather than
reordering words. A single run is `WordSpeakerPartition::Relabeled`, which names
the owning track and leaves the source for the caller to relabel; only several
runs rebuild children. Execution retains ownership evidence and invalidation
receipts; participant identities, headers and final output admission remain the
caller's responsibility. The existing whole-turn rediarization API and its
contestation reporting are unchanged.

Each nonempty content group receives its speaker from the source-word slot that
established that run, during partition admission. The rebuilding producer uses
that attached affiliation when constructing the child. Execution does not
reconstruct a run list, zip an independent speaker vector with children or
repair a count mismatch. The admitted plan executes infallibly, with no obsolete
producer-count refusal state. A single
run retains its source borrow and measured speaker without copying its content.
`into_parts` consumes the partition and all measured word distributions together.

### Diarization ownership

`rediarize/wire.rs` admits turns JSON through the shared track and span
constructors. The timeline sorts the turns once and keeps their longest
duration and the producer label from the same input. A query requires
positive `MediaTiming`.
The timeline uses the longest duration to find the first possible overlap
and yields positive intersections in start order.

```mermaid
flowchart TD
    wire[Turns JSON] --> timeline[Admitted ordered timeline]
    turns[Library turn values] --> timeline
    timeline --> overlaps[Ordered positive intersections]
    timing[Admitted media interval] --> overlaps
    overlaps --> union[Union held time per track]
    union --> ranked[Mandatory winner and ranked remaining shares]
    ranked --> whole[Whole utterance attribution and optional contest report]
    ranked --> word[Word attribution requiring a unique winner]
    whole --> declarations[Reconcile declarations when speech contributed tracks]
    declarations --> validation[Validate the rewritten CHAT]
    timeline --> provenance[Producer label]
    provenance --> report[Completed outcome and JSON report]
    validation --> report
```

`rediarize/ownership.rs` unions each track's intersections in one pass. A
distribution has a mandatory first share and a positive total. The remaining
shares preserve rank order, with track-code order breaking equal-duration
ties. Whole-utterance attribution can use the first share and report
contestation. Word-level splitting asks the same distribution for all tied
leaders and refuses a tie. Report serialization writes the shares as one
ordered array. `rediarize/headers.rs` owns the nonempty track evidence needed
to prune or add participant declarations. A transcript with no utterances
keeps its declarations.

The outcome borrows the producer label from the measured timeline. The CLI
serializes that outcome directly after successor validation. Rediarization
reads terminal intervals through the error-free utterance capability shared
with merge, so rejected source is refused during input admission.

### CHAT → JSON

Convert a CHAT file to its JSON representation:

```rust,ignore
use talkbank_model::model::TranscriptName;
use talkbank_transform::{JsonLayout, chat_to_json};

let json = chat_to_json(source, TranscriptName::for_path(path), JsonLayout::Pretty)?;
```

`chat_to_json` is the one CHAT-to-JSON route, and it converts valid files
only. It parses, admits, aligns and validates under every rule
(`AlignmentValidation::IncludeTierAlignment`), and serializes only the
resulting validity proof. Anything else is a `JsonRefusal`: `Invalid` with
every diagnostic reported for the transcript, parse and validation in report
order, or `InternalFailure` with an `InternalCause` when the tool failed. The
CLI turns a refusal into the diagnostics wire record
(`talkbank_transform::diagnostics_wire::FileRecord`), the same record
`validate --format json` writes.

The name is required, so E531 always runs for content that came from a file;
`TranscriptName::Anonymous` is an explicit choice. `JsonLayout` is `Pretty`
(indented, the CLI's default) or `Compact` (one line,
`chatter convert to-json --compact`, which chatter's clap parsing turns into
the value). The JSON follows the schema at `schema/chat-file.schema.json`; that
is checked by the reference-corpus tests rather than at run time, since the
writer only ever serializes a validated model.

### JSON → CHAT

Model JSON enters the model only as a valid transcript, through
`ValidChatFile::from_json(text, name)`. There is no public deserialization of
a whole `ChatFile` or `ErrorFreeChatFile`: the file-level wire shape is a
private struct inside that function. It runs construction admission (a
document holding an unparsed header or structured tier, or an `UnreadableText`
marker, is refused as `JsonImportRefusal::Recovered`, naming the first), then
construction validation under every rule with tier alignment. The
`alignments` the JSON carries are checked for shape and discarded: alignment
is always recomputed from the tiers, so there is no imported alignment state
(`AlignmentMetadata` is `Uncomputed` or `Computed`). A model that fails is
`JsonImportRefusal::Rejected`, holding the decoded model and every diagnostic.
Import does not recreate the original parser evidence, formatting or byte
sequence.

`chatter convert from-json` performs this import, names the transcript after
its output file (or the input's stem for stdout), and writes the CHAT of a
valid transcript only; a rejected one's diagnostics record goes to stdout, as
for `to-json`. The [JSON Schema guide](../chatter/integrating/json-schema.md#roundtrip-expectations)
states the roundtrip limits; the
[library recipes](../chatter/integrating/library-usage.md) provide the maintained
serialization examples.

### CHAT → CHAT (Normalize)

Parse and reserialize to normalize formatting, selecting validation explicitly:

```rust,ignore
use talkbank_model::{model::TranscriptName, ParseValidateOptions};
use talkbank_transform::{NormalizationSource, normalize_chat};

let source = NormalizationSource::new(source, TranscriptName::for_path(input_path));
let rewrite = normalize_chat(source, ParseValidateOptions::default().with_alignment())?;
let normalized_text = rewrite.text();
```

`normalize_chat` lives in
`crates/talkbank-transform/src/pipeline/convert.rs`. Its `NormalizationSource`
input keeps text and transcript identity together: callers reading a file retain
its input name, while genuinely unnamed text explicitly uses
`TranscriptName::Anonymous`. Bare strings no longer enter normalization and
silently disable filename-dependent rules. With validation requested, the input
name participates in E531 even when output goes to a differently named file.

The function returns `Rewrite`, not a bare string. It does not write a
destination. Its loss guard rejects a source
line whose non-whitespace content has no remaining ordered match in a serialized
line; identical bytes take the fast path. Each match consumes its output bytes,
so a surviving duplicate cannot stand in for a deleted occurrence. Continuation
lines can consume successive parts of one joined output line. This guard ignores
whitespace and is not a source-bound edit or semantic-equivalence proof.
Do not infer arbitrary-transform preservation or whole-file validity from
`Rewrite` alone. Keep the input and review output before replacement; source-bound
preservation and checked transformation APIs above serve different contracts.

### Selective name pseudonymization: planning API under development

`pseudonymize::NameMap` admits a private caller-supplied mapping.
`TranscriptNames::admit_document` binds that mapping to a source-aware parse,
retaining the native CST used to build the model. The same model moves through
parse admission, alignment and validation, keeping its original source extent.
The planner requires both the parse and validation records to be warning-free.
`PseudonymizationInput::plan_words` creates sensitive
review previews without mutating the input. `PseudonymizationInput::prepare_output`
can produce an admitted in-memory `PseudonymizedDocument`, but this is
**not yet a user-facing de-identification command**. Private receipt persistence,
CLI integration and broader policy/corpus acceptance remain unfinished.

Failed source admission returns `InputRejection`, whose private constructor
retains the exact borrowed input and its value-free `InputRefusal` reason.
Display, Debug and the error chain omit protected bytes. Explicit private
evidence consumers can read `input()`, and ordinary classification uses
`reason()`. Output-preparation failure retains its existing original-plan owner
and exposes only the failed output's value-free reason.

```mermaid
flowchart TD
    Input[Source and selected map key] --> Select[Private receipt admission]
    Select --> Missing[Unmapped key and source]
    Select --> Parse[Observe one parse with its CST and source extent]
    Parse --> Admit[Admit the parser findings and model]
    Admit --> Validate[Align and validate the retained model]
    Validate --> Warnings{Parse or validation warnings?}
    Parse --> Rejected[InputRejection owns failed input]
    Admit --> Rejected
    Validate --> Rejected
    Warnings -->|Yes| Rejected
    Warnings -->|No| Accepted[Source CST and validated model]
    Missing --> Record[Consume private rejection record]
    Rejected --> Record
```

The receipt prototype's closed rejection variants are private. Its input factory
selects the actual map key and produces unmapped or source-rejected evidence.
Plan rejection uses the original source carried by the actual output refusal.
The recorder consumes that key/outcome owner, preventing later substitution of
an independently supplied source, reason or record key.

Output preparation refuses unsafe lexical, morphology, timing or pronunciation
plans. It applies only their source-bound edit ranges, copying every intervening
byte unchanged; applied private receipt entries are built during that same
operation. The rewritten source must pass parsing and alignment-aware validation
under the input's filename and rule context. The output parse is reused for a
follow-up plan, which must propose no further changes. A refusal retains original
review findings but exposes no partial output text. Accepted output still is not
a promise of complete de-identification: report-only findings remain visible in
its private review and callers must protect both output and receipts.

Lexical reviews retain a producer-assigned `WordLocation`: zero-based utterance
and original-word indices, plus `WordSpelling` distinguishing spoken material
from an indexed editorial replacement target. Retraced words count; separators
and targets do not advance the original-word index. These are review coordinates,
not morphology or phonology alignment indices. Aligned morphology, corroborated
timing and pronunciation refusals carry the selecting word's location through
their existing bindings. Applied lexical edits retain it in `EditOrigin`; their
`EditKind` is derived from that origin rather than stored independently. Multiple
source fields removed from one shortening retain the same word location.
Metadata findings and edits carry `HeaderFieldLocation` (header index plus typed
field); prose uses `ProseLocation`, which distinguishes a document header from
an utterance's dependent tier. Header indices count all headers, including
structural ones; dependent-tier indices count all tier kinds. Independently
reported morphology uses `LemmaLocation`: utterance, morphology-item index and
`LemmaPart::Main` or a specific post-clitic. It never invents a main-tier match
for an unmatched lemma. Exact source ranges remain available alongside this
context. All indices are zero-based. The receipt prototype described below is
test-only, not an available CLI persistence workflow.

The CLI repository contains a publication/receipt prototype separately from the
transform. Its module is compiled only under `#[cfg(test)]`; command routing and
end-to-end acceptance remain unfinished. Within that prototype, the publisher
stages only admitted `PseudonymizedDocument` bytes beside an explicit output
destination and uses no-clobber publication. Existing files, directories and
symlinks are not replaced; a collision after staging also refuses publication.
Abandoning preparation removes its temporary file, not the input or destination.
Unix staging files are owner-only; other systems require a protected destination
directory's inherited ACL. This does not establish a cross-file transaction or
crash-durable directory update.

The private publication phase graph distinguishes installation from completed
synchronization. `PendingOutput::publish` consumes its staged file into
`InstalledOutput` after no-clobber persistence. `InstalledOutput::sync` consumes
that owner and establishes the real file-synchronization fact before exposing
`PublishedOutput`. Receipt completion retains this final owner. A synchronization
failure after installation keeps the receipt at `prepared`, since the file may
already exist at the destination.

```mermaid
flowchart TD
    Golden[Admitted golden output] --> Stage[PendingOutput]
    Stage --> Drop[Drop removes staging]
    Stage --> Commit[Commit prepared receipt]
    Commit --> Install[No-clobber install]
    Install --> Collision[Refusal records publication_failed]
    Install --> Installed[InstalledOutput]
    Installed --> Sync[Consume and synchronize]
    Sync --> Uncertain[Failure leaves prepared receipt]
    Sync --> Published[PublishedOutput]
    Published --> Written[Record written receipt]
```

Prototype contracts borrow one completed immutable golden output. Its source
parse, computed alignment, edits, output validation and stability review remain
attached through the input/output owners. Each native adapter contract owns its
filesystem paths and SQLite connections independently. These focused contracts
qualify staging cleanup, no-clobber races, native metadata and receipt commit
visibility. The graph describes the test-only prototype.

The prototype's receipt owner encloses the low-level publisher. Its
`PreparedPublication` owns both the staged file and a committed private SQLite receipt; callers cannot
separate that evidence from its output or call the enclosed publisher directly.
The receipt records source/output BLAKE3 identities, the exact applied edits,
typed locations and report-only findings in queryable tables, not JSON blobs.
It starts as `prepared`, becomes `written` only after publication and file sync,
or records `publication_failed` on a no-clobber failure. An interruption or failed
completion update can leave `prepared`; that state means uncertain publication,
not success or proof of absence. Failed receipt initialization can leave an
incomplete database; its existence alone is not a prepared receipt. Existing
receipt files are never overwritten.
SQL dependencies live in the CLI, not the transform core. The user command
remains unavailable pending command routing and end-to-end acceptance. Refused
plans have separate `output_refused` receipts: proposals are labeled `proposed`,
never applied, and output coordinates and identity are absent. Input admission
refusals and missing map entries are distinct states. A derived summary view
distinguishes a mapped document with no findings from an unmapped document.

The authored `word-features/pseudonymizer-source.cha` / `pseudonymizer-expected.cha`
pair tests exact output, every untouched gap, cross-tier changes, metadata,
possessive retention, deterministic application and idempotence. Existing
pronunciation, morphology and timing mismatch references also exercise whole-
document refusal. A placeholder that reintroduces a mapped word at a Unicode
boundary is refused during map admission, before document planning. Placeholders
must first be plain CHAT lexical tokens; invalid tokens are refused separately.
The output stability check remains an independent boundary safeguard.

Admission retains the producer-owned `ParsedSource` alongside the validated
model. `TreeSitterParser::parse_chat_file_with_source` returns both from one
parse; its diagnostics still require review and its model still requires
validation. The retained CST enables generated source-bound field traversal
without a second parse, raw-line searches, or assuming whole-header serialization
preserves untouched formatting. CST ownership alone is not a validity proof.
Admission refuses both errors and warnings. Canonical controls exercise empty
input, missing participant roles, forbidden controls inside free text, and a
warning-only non-NFC media name paired with its canonical spelling. Even rejected
empty input can retain a CST; its existence never authorizes transformation.

Header-field review covers whole Unicode-bounded names within participant names and
typed `@ID` group, education and custom fields, including repeated names within
longer metadata text. It uses the same matcher and report-only possessive
policy as prose, not a second whole-field replacement path. Generated field
projections supply exact source ranges; a binding failure is a refusal, not
permission to search raw lines. The model's `ParticipantWords` owns the
positional name/role reading for both parsers' lowering and for source-bound
review: one or two words after the code are a role and an optional name, and
more are `ExtraWords` (E554), which review refuses rather than guess. Speaker codes,
participant roles, spacing and structural pipes are not selected. Each match
has exactly one metadata or prose owner; these are still review findings, not
complete writable pseudonymization.

The current planning policy uses exact-case typed lexical components, reports
case near misses, and derives dependent-tier changes from selected main-tier
words. Main-tier previews retain exact generated text/shortening edits;
each shortening owns its parentheses and inner segment, so it cannot create
overlapping edits. Marker bytes, suffixes, annotations and unselected compound
partners remain outside those ranges. Source association and lexical-piece
corroboration are required: failure creates a refusal instead of an unbound
proposal. The `word-features/selective-name-fields.cha` reference exercises
lengthening and names on either side of a compound boundary.

Free-text planning uses `unicode-segmentation` word boundaries on typed prose
payloads, with apostrophe-s possessives such as `Rose’s` and `Rose's` reported
rather than partially rewritten. A mapped name may span several segments, such
as `Rose-Marie`. At each boundary the longest recognized spelling takes
precedence, including report-only near misses and possessives: mapping both
`Rose` and `Rose-Marie` never partly rewrites `Rose-marie` as `Rose`.
The `headers/unicode-name-boundaries.cha` reference exercises this policy in
participant names, ID metadata and prose. `LexicalPlan::free_text` returns private
source-bound exact matches, case near misses and possessive review findings.
The CST supplies prose segments within descriptive headers and free-text
dependent tiers (including user-defined tiers); timing bullets, identifiers,
configuration headers and structured tiers are not treated as prose. This does
not tokenize raw CHAT structure. Header-field review above reuses this matcher
while retaining its own typed metadata classification.
The `headers/free-text-names.cha` reference covers accented names, punctuation,
continuation lines, timing, possessives and several dependent-tier kinds.

Dependent-tier proposals are driven by the selected main-tier
words. Morphology requires established lemma correspondence. Edit locations
are not inferred from text searches: each morphology proposal retains
the generated, source-bound main-lemma field from the same admitted parse.
Tier item counts and lemma values corroborate the association; failure refuses
the proposal. Post-clitic fields are not mistaken for subsequent main items.
The canonical `tiers/mor-name-source-fields.cha` example exercises repeated
names, both shortening forms, uneven spacing and a preceding post-clitic item.
This establishes exact edit locations, not writable document output.
Unchanged mapped lemmas, including post-clitics, are reported separately as
exact matches or case near misses; the lemma scan cannot authorize an
independent replacement. Compound
components without proven lemma-part correspondence produce a refusal.
Timing uses the [`%wor` corroboration transition](wor-timing.md). Words within a
timing tier receive the selected main word's existing component decisions, not
another name-map lookup. Equal cleaned spellings with different compound
structure refuse the change. Exact timing-word lexical edits preserve markers
and leave timing bullets outside their ranges; a failure refuses the tier's
proposal rather than exposing a partial list. The selective-name reference
also covers a name that occurs only in the timing tier: it is not independently
replaced.

Words within a phonological group share the group's alignment position.
Pronunciation findings retain the
original `%pho`/`%mod` item and refuse automatic output; structured Phon
companions require correspondence review. No tier is silently dropped and no
orthographic placeholder is treated as a pronunciation. These review objects
contain protected transcript content and must not be logged by default.

## Catalog selection and source-owned splicing

`FixDiagnosis::observe` retains one actual parse's source/CST, produced model,
complete findings, validation policy and transcript name. The source's exact
EOF survives recovery and reporting even if the produced model covers only
a prefix. The postcheck acquires its own extent by reparsing the exact edited
bytes. Readonly
`FixFinding` views are issued only by that owner. Their `catalog()` resolves
against its source and distinguishes Offered, Unsupported, Ineligible,
SourceUnavailable and Fault. Missing repair policy is not a source-capability
failure. Diagnosis is not validity; recovery and warnings remain visible.

An offered opaque `CatalogFix` is Mechanical, Semantic or Alternatives;
`safety()` derives from that closed variant. Its consuming `into_kind()`
exposes raw candidates without issuing application authority. The diagnosis's
consuming `select(&FixCodeSelection)` aggregates only its own findings:
mechanical proposals select by default, semantic proposals require an explicit
code, and alternatives never batch-select. No append accepts another session.

`SelectedRepairs::admit()` checks edits against its diagnosis's model.
`RepairAdmission::into_parts()` returns the refusals and, if at least one
edit passed, an `AdmittedRepairs` plan. The plan owns the nonempty set and
its diagnosis. The CLI reads its edit labels once, then consumes it with
`apply_verified()` to map the edits against the retained source. The result
pairs verified bytes with the same diagnosis for the post-check. Recovery
exceptions and unknown or constructed parse-health checks belong to admission.

`AdmittedEdits::map(source)` produces `MappedPlan`, which retains the exact
immutable source, checked extents and computed edit sites. Assembly and the
byte verifier share that one owner. `MappedPlan::apply_verified()` issues
`ByteVerifiedSplice`. The repair path retains it inside `VerifiedRepairs`;
the CLI derives baseline counts, policy and name from its actual diagnosis
before issuing its private post-checked result after full diagnostic-multiset
nonincrease and targeted-site clearance. The
writer receives that result, not an arbitrary string beside a success flag.
It does not recompute the mapping.

```mermaid
flowchart TD
    selected["SelectedRepairs owns diagnosis and candidates"] --> admission["RepairAdmission records health refusals"]
    admission -->|No accepted edits| skipped["Report skips"]
    admission -->|At least one accepted edit| applicable["AdmittedRepairs owns nonempty edits and diagnosis"]
    applicable -->|Map and verify with the retained source| verified
    verified[VerifiedRepairs owns diagnosis and mapped bytes] --> parse[Reparse and validate candidate]
    parse --> compare[Compare the complete diagnostic multiset]
    compare -->|Counts do not increase| sites[Check same-code findings against mapped repair sites]
    compare -->|A count increases| refused[Report refusal and preserve source]
    sites --> point[Deletion point or point diagnostic]
    sites --> span[Covered byte range]
    point --> decision[Require clearance at the output site]
    span --> decision
    decision -->|Clear| checked[PostCheckedFix grants publication]
    decision -->|Finding remains| refused
```

A deletion retains a zero-width output site. A located diagnostic still
meets that site when its bytes contain the point or its own point equals the
deletion point. A point diagnostic inside replaced bytes also meets that
replacement. Two byte ranges use half-open overlap. This catches failures
that leave the diagnostic multiplicity unchanged. The site check refuses a
same-code finding with no location. The media-filename normalization check
handles its filename-specific warning before site matching.

Raw `apply_edits`, independent `verify_splice`, and plain-text
`apply_edits_verified` remain available for numeric and external-byte contracts.
Generic `admit_edits(model, edits)` likewise remains an intentional boundary.
These raw routes cannot construct diagnosis-associated phases or CLI authority.
Checked `usize` extents add no CHAT-size policy. These local phases do not prove
semantic correctness, whole-document validity or filesystem
race safety; report mode and explicit application retain their existing policy.

## Splice assurance and a formal proof boundary

```mermaid
flowchart TD
    edits[Original source and declared edits] --> mapped[Mapped plan owns source and edit sites]
    mapped --> assembled[Assemble owned candidate bytes]
    mapped --> segments[Expected source gaps and replacements]
    assembled --> compare[Compare available segment bytes in bulk]
    segments --> compare
    external[Independent candidate text] --> compare
    compare -->|Unequal prefix| locate[Find first differing byte]
    compare -->|Equal prefix with missing bytes| missing[Report first missing byte]
    compare -->|Complete segment match| extent[Continue through tail and final extent]
    extent -->|Owned candidate matches| receipt[Byte-verified splice receipt]
    extent -->|Independent candidate matches| accepted[Return success]
    extent -->|Extra bytes| surplus[Report first surplus byte]
```

The byte gate bulk-compares each candidate segment's available prefix. A
successful comparison advances without a per-byte loop. An unequal prefix still
needs a search so refusal reports the earliest differing byte, even when the
candidate also ends early. The final extent check detects an extra suffix.

The private fields of `MappedPlan` and `ByteVerifiedSplice` enforce ownership
and construction order. They do not prove that mapping, assembly or verification
implements the intended byte operation. Assembly and the byte verifier share a
mapping, so agreement between those two alone cannot expose every mapping bug.
The `splice_preservation` integration property compares them with reverse
in-place edits using original coordinates, without the cumulative-delta map.
It also checks replacement coordinates and rejection of altered untouched text,
truncated output and an extra suffix. Generated cases are regression evidence,
not exhaustive verification or a formal proof.

A future proof must connect to the actual implementation and establish this
contract. For source bytes `S` and ordered, disjoint edits `(start_i, end_i, R_i)`,
the output is exactly the concatenation of each untouched source gap and `R_i`,
followed by the final source suffix. Insertions have equal endpoints; replacements
have nonempty ranges. Same-start edits are rejected by current policy.

The proof obligations are:

- Admission establishes in-bounds UTF-8 endpoints, strict start ordering,
  disjoint ranges and representable output coordinates, or returns an error.
- Mapping assigns each replacement its exact interval in that concatenation;
  all subtraction and addition is safe at the platform's `usize` width.
- Assembly produces that concatenation, preserving each untouched byte in order.
- Candidate verification succeeds exactly when candidate bytes equal it.
- The receipt retains the source and mapping that established those facts.

The model must state allocation-failure assumptions. A theorem about an abstract
sequence algorithm is useful only with an explicit correspondence to production
Rust; translating the algorithm into a proof assistant does not itself verify
the Rust implementation. A binary proof must identify its exact build and
execution model. Neither route establishes that an edit is linguistically
correct, that recovered CHAT is valid, or that filesystem publication is safe.
Those remain separate admission and external-boundary contracts. No formal proof
of this splice contract is currently claimed here.

## Validation + Roundtrip Cache Lifecycle

The runner decides whether cached evidence covers the requested work before
processing a file. A cache hit is not automatically a successful file result:
for example, a cached failed roundtrip remains a failure.

```mermaid
flowchart TD
    file["Bytes read + transcript identity"] --> cache{"Reusable clean validation verdict<br/>and every requested cached check?"}
    cache -->|yes| cached["Restore cached file status"]
    cache -->|no| process["Parse and validate with selected backend/policy"]
    process --> finish["Report findings or tool failure;<br/>run requested roundtrip when eligible"]
    cached --> event["FileComplete(status)"]
    finish --> event
```

Roundtrip requires an admitted validation result. The writer creates one
canonical string for the selected parser to reparse. That producer's findings
and model must pass parse admission and full validation. The second writer
then compares its chunks against the still-unwritten suffix of the first
serialization. Success requires matching every byte and exhausting that suffix.

Only a mismatch materializes a second text buffer for its line diff. The
comparison sink cannot recover once it observes a mismatch. An internal
producer failure returns its own evidence. This check measures serialization
idempotence with the same backend and rule selection.

```mermaid
flowchart LR
    valid[Valid model] --> first[Write first canonical text]
    first --> reparse[Reparse and validate this source]
    reparse --> match[Compare writer chunks with the first text]
    match -->|Equal and exhausted| pass[Roundtrip passed]
    match -->|Different or incomplete| diff[Write changed text for the line diff]
    reparse -->|Rejected| fault[Retain the reparse or validation failure]
```

See [cache reuse policy](parser-and-grammar/validation-cache.md) for why a cached
invalid verdict still requires diagnostic-producing work and why internal
failures do not become cached CHAT verdicts.

## Streaming Parse

Here, streaming means diagnostics or per-file results arrive as work proceeds.
`parse_and_validate_streaming` receives a complete source string and constructs
a `ChatFile`; it does not offer bounded-memory, chunk-by-chunk transcript input.
The batch runner streams file-completion events from its workers. Tree-sitter's
incremental reparse API is a separate operation that can reuse an earlier tree.

## The shared batch-validation runner

CLI/TUI and desktop batch validation use the shared `validation_runner` in
`crates/talkbank-transform/src/validation_runner/`:

- `validate_directory_streaming` walks a directory and feeds every CHAT
  transcript to a worker pool;
- `validate_files_streaming` runs an explicit file list through the same
  worker pool;
- `validate_arguments_streaming` consumes expanded command-line arguments,
  including their discovery failures.

These are batch-validation entry points, not the sole parsing or validation
path for every operation. Conversion pipelines and editor document validation
have their own callers and input lifecycles.

### The one worker pool and the one walk

The shared pool helper is `talkbank_transform::worker_pool::fan_out`;
`chatter convert to-json` uses it for directory conversions too, and
`chatter-languages` for its files. Each invocation owns its worker pool, not a
process-wide singleton. After the join, `PoolOutcome::shortfalls(expected,
produced)` is the one reading of a run's coverage: the worker faults, then a
measured shortfall in either direction (files with no outcome, or more
outcomes than files, which is a defect in the caller). `to-json` and
`chatter-languages` both report it rather than counting by hand.

```mermaid
flowchart LR
    items["items (caller's iterator)"] -->|"calling thread feeds"| queue["bounded queue, 2 x width"]
    queue --> w1["worker 1<br/>16 MiB stack"]
    queue --> wn["worker n<br/>16 MiB stack"]
    w1 --> join["join every worker"]
    wn --> join
    join --> run["PoolRun { results, outcome }"]
```

- Requested width is `--jobs`, else the machine's available parallelism (one
  if that query fails). Actual width is capped by the iterator's upper bound
  when known, with a minimum of one. Serial work uses the same pool helper.
- Every worker runs on a `CHAT_THREAD_STACK_BYTES` (16 MiB) stack, the size of the
  CLI's program thread, because parsing and validation recurse with the data.
- Each worker RETURNS its result (the validation runner's per-worker tally,
  to-json's counts); the caller combines them after the join. Nothing reads
  shared counters whose exactness rests on a comment. Workers borrow what
  they share (the event sender, the cancellation latch, the cache and the
  configuration) through a `WorkerContext` of references, because the
  pool's threads are scoped: no `Arc` clones, no per-worker config copy.
- A worker that unwinds is joined and counted as `PoolOutcome::SomeUnwound`;
  a thread that cannot be started is `PoolOutcome::CouldNotStart`, with
  nothing fed. The caller measures what was lost against what it fed.
- Stopping early is the caller's iterator (the runner feeds
  `take_while(not cancelled)`); workers stop by returning.

Discovery is `talkbank_transform::paths`. Every walk descends every level.
`walk_files` returns every file found WITH its path relative to the walked
root (a `FoundFile`), built as the walk descends, plus every entry that could
not be read. `keep` is given each entry's file name, so a rejected entry
never has its path built. `walk_transcripts` returns each transcript as a
`FoundTranscript`: its relative path and its `StoredTranscript`, whose name
is the listing entry that found it, so nothing lists the directory again to
learn the stored name (a stem that is not UTF-8, which validation could not
name, is a failure of the walk). What happens at a symbolic link is the
caller's choice, a `Links` value:

- `Links::Follow` (every reading walk): a link is walked as what it points
  to, a directory reached twice is walked once, and a link whose target is
  gone is a failure whatever its name: nothing says whether it was a file
  or a directory, and a link to an unmounted volume's subcorpus hides every
  transcript under it.
- `Links::Skip` (`to-json --prune`, the one walk whose results are
  deleted): links are neither walked nor kept. Following them would let
  `--prune` delete JSON outside `--output-dir` through a linked directory,
  and then remove that directory's emptied parents.

Only native regular-file entries become `FoundFile` or `StoredTranscript`.
Checked file-kind evidence travels from classification through discovery to
stored-name admission; there is no unchecked “every non-directory is a file”
fallback. Direct path and `DirEntry` constructors refuse directories and special
entries. Directory arguments still expand recursively. A selected socket,
device or pipe, including a followed link to one, is an explicit input I/O
failure before content reads; a nonselected entry is outside the walk's filter.
Regular-file links retain their own stored name and cache location. The walker
reuses its native type observation rather than adding a stat per admitted file.
This is admission-time evidence, not a guarantee against later filesystem
replacement: subsequent read failures remain I/O failures, never CHAT invalidity.

A directory the walk cannot list is always a failure, never skipped, even an
operating system's own folder at a volume root (`.Spotlight-V100`,
`System Volume Information`, `lost+found`): nothing can say whether it held
transcripts. Walk the corpus directory, not the volume root.
`expand_transcript_arguments` is the one expansion of command-line paths:
each file argument is resolved to its stored name by one
`StoredNameResolver` (each parent directory listed once), and each directory
argument contributes its walk's transcripts, so the result is
`StoredTranscript` values. The runner's work queue carries those values,
and `validate_files_streaming` resolves a plain path list the same way
before any worker starts, so no worker resolves a name. Nothing is skipped
silently, and there is one policy for what cannot be
read: it is a `FileStatus::ReadError` in the run's own results, counted in
its totals, so the run fails and says which paths. The directory entry
point does this for its walk, and `validate_arguments_streaming` for
command-line arguments (`chatter validate`), so the unreadable path reaches a
JSON consumer as a record. Commands that are not streaming runs (`fix`,
`to-json`, the `debug` commands) refuse an incomplete input before
processing anything.

The entry points share one worker loop and accounting model, including
file-stem-dependent checks such as the `@Media` filename match. Actual rule,
alignment, backend and roundtrip selection come from `ValidationConfig`.
`ValidationRun` binds that configuration to a compatible cache identity or an
explicit uncached run; shared code does not require every frontend to use the
same cache or settings. For the same bytes, stored filename and validation
policy, selecting a file directly or by a directory walk must not change its
validation result. This is the contract, not proof of every frontend workflow.

### What a run checks: typed, end to end

`ValidationConfig` says what each worker checks with typed values, never
booleans: `alignment: AlignmentValidation` (`Structure` or
`IncludeTierAlignment`) and `roundtrip: RoundtripCheck` (`Skip`, the default,
or `Run`). A frontend parses its flags into these once, at its boundary:
chatter's clap arguments are `Flag<AlignmentValidation>` and
`Flag<RoundtripCheck>` (see "Flags parsed into modes" below), and the desktop
translates its request's checkbox where it deserializes it. The CLI's
`ValidationRules`, the TUI and the desktop runner then carry the same values
the worker matches on; the libraries have no bool-to-mode constructors, and
there is one roundtrip type from flag to worker.

### The CLI's side: one presentation, one renderer, one ending

`chatter validate` resolves its output flags once, in dispatch, into a
`ValidationPresentation`, then runs one event loop:

```mermaid
flowchart TD
    flags["--format, --quiet, --audit, --tui-mode"] --> resolve["ValidationPresentation::resolve<br/>(conflicts are usage errors)"]
    resolve -->|Tui| tui["TUI loop<br/>(same runner, same error limit)"]
    resolve -->|"Streamed(Lines / Json / Audit)"| renderer["one ValidationRenderer"]
    renderer --> loop["event loop: discovering, started,<br/>one FileComplete per file (status + diagnostics)"]
    loop --> ending["the run's RunEnding<br/>(Aborted(NoEnding) if the stream closed without one)"]
    tui --> ending
    ending --> finish["renderer.finish(&RunEnding): exhaustive"]
    ending --> exit["ValidationOutcome::failed(): !RunEnding::passed()"]
```

The runtime combines the resolved surface and `WarningRequest` with
explicitly suppressed codes before handing the selection to the worker.
JSON and audit retain all severities by default. Text and the TUI retain
errors and W600, quiet text retains errors, and `--warnings` requests all
severities. Only explicit suppressions generate a notice. The cache holds
the same findings for all of these views.

Ordinary run outcomes (a stop, a loss, an abort, an input with nothing in it)
travel through `RunEnding` and the renderer rather than a separate ad hoc
stderr message. This keeps those outcomes in JSON mode's structured channel;
it does not guarantee empty stderr under tracing, panic hooks or startup
failures. The TUI shows the same ending
and returns it with the session (`InteractiveEnd::Closed(RunPhase)`), so
the exit status is the run's on every surface: only `RunEnding::passed`
exits 0, and a session closed before its run ended fails. The TUI lists
every file that failed (its diagnostics, or why it could not be read, why
its roundtrip failed, or the tool failure) and shows the run's notices and
cache events, as the other surfaces print them.

### Flags parsed into modes

A presence flag selects one of two values of a typed mode. chatter's
`cli/args/flag_modes.rs` has one generic clap argument, `Flag<M>`, for any
`M: FlagMode` (the flag's name, help, optional short form, and the value
when it is absent or present), so a command's field is
`#[command(flatten)] alignment: Flag<AlignmentValidation>` and its handler
receives the mode. `FlagMode` is chatter's own trait, so it can be
implemented for library types (`AlignmentValidation`, `RoundtripCheck`,
`JsonLayout`) as well as chatter's (`FixMode`,
`ClearMode`, `CacheRefreshMode`, `JsonRefresh`, `OrphanJson`,
`AlignmentView`, `WordSelection`). For `inspect words`, `--diff-only`
selects `WordSelection::Changed` before dispatch. The translation from flag
to mode therefore lives in the
CLI, and the library crates expose no constructor from a `bool`.

`format` and `convert to-json` have no check flags: both always validate in
full, since each writes a valid transcript only.

### How a run ends, and who decides

On normal completion and supported unwind paths, a connected receiver gets
one `ValidationEvent::Finished(RunEnding)`. The guard does not cover process
termination, aborts or failure to start the orchestrating thread. Consumers
must still handle channel closure without an ending. The runner decides which:

- `Complete(stats)`: at least one file was discovered and every one was
  accounted for. The only basis for a claim about the whole input, though
  still not "all files valid": `RunEnding::passed` adds that no file was
  invalid, unreadable or a tool failure. A run that was told to stop after
  its last file had already been taken also ends here, because nothing was
  left to stop.
- `NothingFound`: the input named no transcript and nothing unreadable. It
  has no counts. The runner's `NonZeroUsize::new(total_files)` is the one
  place this is recognised, so every snapshot's `total_files` is non-zero.
- `Stopped { stats, reason }`: the run was told to stop and
  left `stats.missing_files()` (non-zero) files unvalidated. `reason` is a
  `CancelReason`: `ErrorLimit { limit }` (the run's own error limit) or
  `Requested` (the caller's `Canceller`). Its `Display` is the one wording
  every surface uses.
- `Incomplete { stats, cause }`: the run reached its end
  without covering everything it discovered, and no requested stop explains
  it. `cause` is a `LossCause`: `WorkerFaults`, every worker failure the run
  observed (the pool's own `PoolFault`, `Unwound` or `ThreadRefused`, and
  `ParserUnavailable`, none hiding another), or `Unexplained`, a runner defect. `stats` describes only what
  was processed.
- `Aborted(reason)`: no totals at all. A drop guard on the orchestrating
  thread sends `Aborted(Panicked)` during an unwind, so a panicking run
  terminates its stream instead of closing it in silence; a consumer whose
  stream closes with no ending anyway reports `Aborted(NoEnding)`.

`passed()` is the single answer to "may this run be reported as a success":
the CLI's exit status, the TUI's header color and the desktop's all-valid
claim all read it. Counted endings require producer-admitted `CompleteStats`
or `PartialStats`, each exposing read-only `snapshot()` counts. A snapshot
cloned from a stopped run cannot construct `Complete`, even when every
processed file passed. The partial payload owns its derived, nonzero
`missing_files()` count; callers cannot supply a contradictory shortfall.
`RunEnding::stats()` retains the common read-only snapshot view. Text, JSON
and desktop event formats are unchanged; Rust consumers matching an ending
use the admitted payload's accessors instead of the removed count fields.

The ending of a run that reached its end is decided from three facts, each
from its owner:

```mermaid
flowchart TD
    cov{"stats.coverage()"}
    cov -->|Complete| complete["Complete(stats)"]
    cov -->|"Shortfall(partial)"| faults{"WorkerFaults::observe"}
    faults -->|"Some(faults)"| faulted["Incomplete { cause: WorkerFaults }"]
    faults -->|None| stop{"latched stop?"}
    stop -->|"Some(reason)"| stopped["Stopped { stats: partial, reason }"]
    stop -->|None| unexplained["Incomplete { cause: Unexplained }"]
```

When coverage has a shortfall, a worker fault outranks a stop: files a worker
took and never finished are lost, and a worker that could not create its parser
took none, whatever else
happened. Each worker returns its tally or a `WorkerSetupFailure`, so a
worker that could not start is a value the runner sees rather than an empty
tally indistinguishable from an idle worker. `WorkerFaults::observe`, the
one constructor, reads the pool's outcome and those setup failures and
answers `None` when every worker started and returned, so a `WorkerFaults`
is never empty.

### Stopping a run: the Canceller and the error limit

There are two ways to stop a run early, and both end in the same latch:

- the caller's `Canceller` (returned by both streaming entry points; the
  CLI's Ctrl-C handler, the TUI's `c` key and the desktop's Cancel button
  hold one), whose only operation is `cancel()`;
- the run's own `ValidationConfig::error_limit`, an `ErrorLimit`
  (`Unlimited` or `StopAfter(n)`), which the runner counts.

The error limit is the runner's, not a consumer's. Each worker spends
`FileStatus::errors_found()` from a shared `ErrorBudget` before taking its
next file: the file's `Severity::Error` diagnostics after suppression, or 1
for a failed roundtrip. Warnings never count. The addition that reaches the
limit latches `CancelReason::ErrorLimit`, so the worker that crossed it takes
no next file; other workers observe the latch at their next loop check.
Already-started work can finish. With one worker, if the first file spends the
limit, the second file does not start. Read failures and internal tool failures
fail the run but do not spend this diagnostic error budget.

The count lives in the runner, not in a consumer reading rendered events,
so warnings cannot spend the limit, a run that covered every file is never
reported as stopped, and the text, JSON, audit and TUI presentations of
`chatter validate` all honour the same limit. The desktop app sets no limit.

`ValidationEvent` and `RunEnding` are deliberately NOT `#[non_exhaustive]`.
Adding a variant breaks external consumers on purpose: a new ending that a
consumer silently ignores is precisely the defect these types exist to
prevent, so a downstream crate gets a non-exhaustive match error and decides
for itself what the new ending means. The compiler-checked
`validate_directory_streaming` rustdoc example shows an exhaustive event
loop. Keep the `Canceller` alive while consuming the stream (dropping it is
not a cancel), and treat channel closure without an ending as
`Aborted(NoEnding)`, never as successful validation.

Dropping the result receiver is also a stop boundary. Once a worker fails to
deliver a file-completion event, it must not start another queued file. This
applies to fresh validation, cached results and file-read failures alike. The
already completed attempt is accounted for before delivery; disconnection does
not turn an unreadable input into a parser error or a cacheable result. With
multiple workers, other in-flight attempts may finish before observing closure.
The reference-backed lifecycle contract synchronizes at a cache lookup and
checks subsequent work counts, rather than relying on sleeps or timing.

Two design points worth keeping:

- **Every short ending is a VARIANT, not a field.** A `lost: usize` or a
  `cancelled: bool` beside the totals would be something every consumer
  must remember to check,
  and forgetting yields a false clean bill of health: files abandoned by
  a crashed worker contribute to no counter, so partial totals look
  immaculate. A 500-file corpus could validate 480 and report "all
  valid".
- **Loss is DERIVED, not counted.** `ValidationStatsSnapshot::coverage`
  reconciles `total_files` against the per-file counters in one place,
  so there is no third counter free to drift from the two it reconciles.
  Whether a shortfall was requested is not a count: the snapshot reports
  only `RunCoverage::{Complete(complete), Shortfall(partial)}`, and the runner
  decides stop versus loss from the latch and the pool. A requested
  shortfall is not lost data, and reporting it as such would make the
  incompleteness report routine, and therefore ignored.

## Caching

The batch runner integrates with the SQLite validation cache; the standalone
conversion functions do not all pass through that runner. Reuse depends on the
path/parser namespace, rules identity, selected validation mode and the hash of
the bytes actually read, not content hash alone. Invalid cached outcomes still
need diagnostic-producing work; requested roundtrip checks require their own
verdict.

`--refresh-cache` clears cache entries for the selected paths before the run; it does
not disable cache writes or permanently bypass caching. See the
[cache chapter](parser-and-grammar/validation-cache.md) for locations,
`TALKBANK_CHAT_CACHE_DIR`, maintenance and reuse policy.

## Error Collection

Pipelines use the `ErrorSink` trait for error reporting. Callers can provide:

- A collecting sink (gathers all diagnostics for batch output)
- A printing sink (writes diagnostics to stderr in real-time)
- A custom sink (for LSP diagnostics, JSON output, etc.)
