# Library Usage

**Status:** Current
**Last updated:** {{git-dates:page}}

The TalkBank Rust crates can be used as dependencies in your own Rust
projects for parsing, validating, and manipulating CHAT files. This page
shows the most common entry points; the API reference on docs.rs (once
published) is the authoritative source. Until then, treat the rustdoc
comments inside each crate's `src/lib.rs` as the source of truth.

The Rust recipes below are included directly from
`crates/talkbank-transform/tests/integration/book_library_usage_examples.rs`.
Cargo compiles and runs that source; the book renders it without a second
manually maintained copy. The surrounding explanations still require review
when APIs or policies change.

**Fragment parsing:** both backends expose fragment operations through
`ChatParser`. Tree-sitter parses standalone words directly; some dependent-tier
helpers still place the input inside a minimal CHAT wrapper. That wrapper
supplies parsing context, not evidence about the enclosing document. Use
full-file parsing when you need document-level validation. For embedded words,
`parse_word_with_context` accepts a `FragmentSemanticContext` for semantic
mode and a byte offset for source locations. Derive the context from the
flags with `FragmentSemanticContext::from_flags`, or supply the mode
already held by the enclosing scope with `for_mode`. Retain its diagnostics and
handle `ParseOutcome::Rejected` explicitly. Fragment parsing alone does not
produce the validated-document capability shown below, and a wrapper-based
result is not an independent oracle for the other backend.

When regenerating dependent tiers, use
`TreeSitterParser::admit_replacing_tiers` with
`ReplacementTiers::Morphosyntax` or `ReplacementTiers::WordTiming`.
It removes the selected concrete tiers and validates the retained file.
The result retains the producing source and removal receipts. Use ordinary
admission when preserving the supplied tiers.

## Adding Dependencies

The TalkBank library crates are source-available from this repository. They are
not yet published on crates.io, so depend on them from the public repo via git
(pinned to a release tag), or via local path dependencies from a
`TalkBank/chatter` checkout for local development:

```toml
[dependencies]
talkbank-model = { path = "../chatter/crates/talkbank-model" }
talkbank-transform = { path = "../chatter/crates/talkbank-transform" }
talkbank-parser = { path = "../chatter/crates/talkbank-parser" }
talkbank-parser-re2c = { path = "../chatter/crates/talkbank-parser-re2c" }
```

Registry publication is a [separate acceptance workflow](../../contributing/crates-io-publication.md).
Do not substitute an unrelated package with a similar name. Record the Chatter
commit or release tag used by your application, and use one coherent revision
for these coupled crates.

## Run the library recipes

From the directory containing your Chatter checkout, create a small library
project alongside it:

```sh
cargo new --lib chat-example
```

Add the four path dependencies above to its `Cargo.toml`. Paths are relative
to that manifest, not the shell's current directory. Replace the generated
`src/lib.rs` contents with the shared imports and sample inputs below, followed
by the recipe functions you want to try. These are `#[test]` functions rather
than `main`; `cargo run` is not their entrypoint.

```rust,ignore
{{#include ../../../../crates/talkbank-transform/tests/integration/book_library_usage_examples.rs:book_imports}}

{{#include ../../../../crates/talkbank-transform/tests/integration/book_library_usage_examples.rs:book_samples}}
```

From `chat-example`, run:

```sh
cargo test -- --nocapture
```

The first recipe below prints `Speaker: CHI` and passes. Copying all eight recipes
gives eight passing tests; copying fewer can leave unused-import/sample warnings.
Use these synthetic inputs before trying research data. For a real file, read
its UTF-8 text with `std::fs::read_to_string(path)?` in a result-returning
function and pass that string to the same API. Do not overwrite the input as
part of learning the serialization calls.

Maintainers can select the actual book examples in the existing integration
target with `cargo test -p talkbank-transform --test integration book_library_usage_examples`.
That checks the included recipes, not external registry installation or every
supported platform.

### Optional library features

`talkbank-model` has no default features. Its `async` feature adds Tokio-backed
validation and `AsyncChannelErrorSink`; `channels` independently adds the
crossbeam-backed `ChannelErrorSink`. Neither feature is required for ordinary
parsing, model validation or checked diagnostic presentation.

The optional Tokio dependency also exposes a `tokio` feature. Enabling it alone
does **not** enable the `async` API; `async` enables `tokio`, not the reverse.
Consequently the effective model combinations are none, `channels`, `tokio`,
`tokio` + `channels`, `async`, and `async` + `channels`. Each can be combined
with the transform runner enabled or disabled. An empty `default` marker does
not enable optional model APIs. Tokio appearing among test dependencies is not
evidence that the model's async API is enabled.

`talkbank-transform` enables `validation-runner` by default. To use its core
library without the batch runner and result cache, opt out explicitly:

```toml
talkbank-transform = { path = "../chatter/crates/talkbank-transform", default-features = false }
```

Parsing, synchronous validation, JSON/CHAT conversion, transforms and diagnostic
rendering remain available. The batch runner, its cache and worker-pool exports
do not. Cargo features are additive across a dependency graph: another dependency
can enable a feature even if this declaration disables defaults.

For a Tokio application, `validate_async` consumes opaque `ValidationInput`
and returns `ValidChatFile` after complete validation. Pass `file.into()` from
a raw model or immutable parse owner. A parse owner transfers the unchanged AST
directly into task ownership. These model-only operations retain model findings;
consumers needing input parse warnings keep that record before transfer. A validation
refusal and a failed blocking task are separate `AsyncValidationError` variants.
`validate_with_rules_async` instead reports selected-rule findings to the supplied
sink; its `Ok(())` means task completion, not document validity. The async rustdoc
examples compile independently with the `async` feature.

## Explicit English number generation

`talkbank_transform::num_words::expand_number(token, lang)` reads supported
numeric input aloud for callers constructing transcripts. It is not a CHAT
parser, validator, or automatic repair of existing speech. The caller remains
responsible for the intended pronunciation. The reading is a `SpokenNumber`,
a nonempty sequence of admitted `WordText` (`words()`), so a converter builds
one `Word` per word without splitting text; `to_string()` writes the words
with one space between them. Unsupported input is refused with
`NoSpokenReading`, never partially rewritten or assigned a guessed
pronunciation, and the caller keeps its token. A caller holding the number
rather than a written token states what it is read as:
`spell_number(Numeral::Cardinal(n), &language)` or
`spell_number(Numeral::Ordinal(n), &language)` gives the same words as the
token `n` or `21st` would. Times, ranges and amounts of money are not
`Numeral` inputs: CHAT has no decided spelling for them as typed values.

English compound numbers are written with a space (`twenty five`,
`twenty first`), not a hyphen: the CHAT manual (section 8.8.4, "Numbers and
Titles") reserves the hyphen for morphemicization. A digit-leading compound
keeps the hyphens of its source word, so `17-year-old` becomes
`seventeen-year-old`.

English ordinal composition supports 0-9999 and retains British-style
conjunctions without prose commas. Larger suffix-bearing ordinals are preserved,
with no reading: `10001st` must not become `10001th`.

English decade expansion requires a multiple of ten in one of these domains:

| Input domain | Examples | Generated words |
| --- | --- | --- |
| Shorthand 0-90 | `0s`, `80s`, `90s` | `zeros`, `eighties`, `nineties` |
| Full-year 1100-2990 | `1100s`, `1950s`, `2990s` | `eleven hundreds`, `nineteen fifties`, `twenty nine nineties` |

Other suffix forms, such as `21s`, `100s`, `2001s`, and `3000s`, have no
reading. This deliberately avoids inventing phrases such as “twenty-ones”
or “two thousand and ones”. Neither support nor preservation certifies CHAT
validity: English digit-bearing words still require an authored transcription.
Initial zero has omission semantics in CHAT, so the raw-string `0s` and
leading-zero API cases are not interchangeable with parsed CHAT words.

These are bounded generation policies, not claims about every possible English
number expression or the speaker's intent. The [testing contract](../../contributing/testing.md)
pairs authored written reference controls with invalid numeric specimens and
keeps raw-string boundary tests separate.

## Explicit Dutch ordinal generation

For ISO code `nld` (case-insensitive), the same `expand_number` API accepts
whole-token ASCII digits followed by lowercase `e`, `de`, `ste` or `ᵉ`, for
ranks 1-1000. Examples: `29e` → `negenentwintigste`, `101ste` →
`honderdeerste`, `1000ᵉ` → `duizendste`. A private admitted rank is required
before composition; cardinal words come from the existing Dutch lexicon.
Hundreds join directly to the final ordinal component. This deterministic
choice does not reject other correctly written variants with `en`.

Suffixes are compatibility inputs, not suffix-agreement validation:
`1de` and `2ste` normalize to `eerste` and `tweede`. Leading zeros are
interpreted numerically (`00029e` → rank 29); superscript `ᵉ` is accepted for
generator/ASR compatibility, not recommended as canonical numeric notation.
The [Dutch notation guidance](https://taaladvies.net/1o-2o-3o-of-1e-2e-3e-of-1ste-2de-3de/)
prefers baseline suffix letters and rejects degree signs. Compound-word
variants are documented by [Onze Taal](https://onzetaal.nl/taalloket/honderdeneende-honderdeneerste).

Zero, ranks above 1000, overflow, uppercase suffixes, non-ASCII digits,
embedded letters, decimals, negatives and ordinal-hyphen compounds have no
reading. The API does not strip punctuation: `29e.` has no reading; callers
with tokenization may separately expand its `29e` token. Already-written
words and Dutch cardinal/currency rules are unchanged. Neither compatibility
normalization nor preservation establishes a speaker's intended pronunciation
or certifies CHAT validity.

## Parsing and Validating a CHAT File

The convenience entry point is `parse_and_validate` from `talkbank-transform`.
It returns a `ParsedChatFile` retaining the phase selected by `ParseValidateOptions`,
or a `PipelineError`. The example explicitly requests structural validation;
this is not a claim that every optional policy or tier-alignment check ran.

```rust,ignore
{{#include ../../../../crates/talkbank-transform/tests/integration/book_library_usage_examples.rs:book_parse}}
```

`ParsedChatFile::Parsed` retains parse admission. Its `Validated` variant
retains `ErrorFreeChatFile<ValidChatFile>` with policy, transcript name,
validation findings and computed alignment. Both expose read-only model access
and parse warnings. Read-only JSON, rewrite and merge APIs accept their sealed
`ErrorFreeDocument` capability. Consume `into_editable()` to obtain the default
`ChatFileEdit` for an in-place edit. Complete it through `admit()` to obtain
a recovery-free `ErrorFreeChatFile<EditedChatFile>`. Its `validated` transition
uses construction validation and retains newly computed metadata. Use
`parse_validated_with_parser` for a model-only `ValidChatFile` under a required
policy, or `parse_error_free_validated` to retain both admission records.
Both `parse_validated_with_parser` and `parse_source_with_parser` accept either
backend through `ChatParser`. Tree-sitter and re2c share the admission policy,
`ParseProduct` recovery carrier and `ValidChatFile` result; neither backend
owns these types. Custom `ChatParser` implementations must honor the trait's
source, diagnostic and provenance contracts; accepting the trait does not prove
a third-party parser implements CHAT correctly. The policy in this recipe
includes tier alignment:

```rust,ignore
{{#include ../../../../crates/talkbank-transform/tests/integration/book_library_usage_examples.rs:book_peer_admission}}
```

`TranscriptName::Anonymous` is appropriate for these inline samples. Supply the
actual transcript identity for file-derived text so name-dependent checks run.
A successful admission retains warnings; the recipe prints them rather than
silently discarding them. It does not assert identical diagnostics across
backends. `TreeSitterParser::new()` is fallible; `Re2cParser::new()` is not.

For a read-only adapter that wants semantic findings and original tier
bodies, parse once with `SourceBoundParse::parse()` and consume it with
`review_with_policy(rules, name)`. The resulting `SourceBoundReview`
keeps `parse_diagnostics()` and `model_review().diagnostics()`, and
`source_transcript()` lends the reviewed model's source bodies. Use the
alignment retained by that review when presenting a standard tier join.
Semantic errors remain inspectable in the completed review. An unbuildable
parse or an internal fault returns a distinct `SourceReviewError`.

For an existing model, `ChatFile::report(ReportCoverage, sink, name)` reports
every diagnostic under a coverage (`ReportCoverage::complete()` for default
rules with alignment). It returns nothing and certifies nothing; a verdict needs
a proof (`ChatFile::validate_construction`, or a parse through
`ErrorFreeChatFile::admit`, `align` and validation).
When original bytes must be returned unchanged, use `parse_source_with_parser`.
Its opaque `ParsedSourceChat` permits read-only inspection before `admit`
validates that same parse with complete rules and tier alignment; this
unchanged-output admission has no caller-selected policy. Success returns
`AdmittedSourceChat`, coupling
original bytes with their immutable model proof; `into_owned` keeps the binding
across asynchronous storage. No constructor accepts separate text and model
evidence. That coupling is exact for Chatter's own parsers: the parser
argument is any `DocumentParser`, an open trait, so a parser you write
yourself is trusted to return the model of the bytes it was given. `into_product` relinquishes admission authority for recovery work,
and `into_valid_file` relinquishes the original-byte binding before editing.
The following test recipe demonstrates both source preservation and explicit
parse refusal through both backends. The malformed sample loses its speaker
marker; refusal retains diagnostics and any model the parser built. In an
application, report that refusal and let the user repair the source. Do not
substitute an empty document or a plausible default. The assertions and panic
below are test expectations, not a production error handler.

```rust,ignore
{{#include ../../../../crates/talkbank-transform/tests/integration/book_library_usage_examples.rs:book_source_admission}}
```

Removing and regenerating tiers requires the separate replacement admission
below; an unchanged source cannot claim a removal exemption.
`chat_file.utterances()` returns an iterator over `&Utterance` derived
from the file's `lines` (utterances are interleaved with headers and
comments in source order).

The optional-validation `_with_parser` and `_named` APIs also accept either
backend through `ChatParser`. Reuse a parser for a batch, as below. Convenience
entry points that construct their own parser still select Tree-sitter; this is
a default choice, not ownership of validity:

```rust,ignore
{{#include ../../../../crates/talkbank-transform/tests/integration/book_library_usage_examples.rs:book_reuse_parser}}
```

These optional APIs return mutable `ChatFile` values and have distinct policies:

| Entry point and options | Result policy |
| --- | --- |
| `parse_and_validate_with_parser`, parse-only | Reject parse errors; model validation is skipped. |
| `parse_and_validate_streaming_with_parser`, parse-only | Return `StreamedChatFile::Lenient`, the parser's read-only model, possibly recovered, while forwarding diagnostics. Recovery does not establish validity. With validation enabled it returns `StreamedChatFile::Validated`; read either through `document()`. |
| Either optional API with validation enabled | Require the selected model checks; errors refuse the result even when the caller discards diagnostics. |
| `parse_validated_with_parser` | Retain an immutable `ValidChatFile` and its required validation policy. |

The named variants use the same policies and retain the supplied transcript
identity. Internal producer failures and inability to build a model always
refuse, including in streaming recovery mode. A parse rejection is not a
parser-construction failure and never becomes an empty successful document.

For diagnostic-preserving recovery without optional validation, use
`ParseProduct::parse_streaming(&parser, source, &sink)`. It forwards diagnostics
and keeps them in the returned product, including when the sink discards them.
This is diagnostic streaming, not incremental input parsing. It retains
in-memory diagnostics, and does not provide cancellation. Required-validation
pipeline calls collect parse diagnostics before admission rather than promising
immediate delivery of every parse diagnostic.

`ParseValidateOptions` also exposes `with_alignment()` (implies
`with_validation()`, additionally validates cross-tier alignment for
`%mor`, `%gra`, `%pho`, `%wor`), `with_level(CheckLevel)` to choose the
level directly (`CheckLevel::ParseOnly` or
`CheckLevel::Validate(AlignmentValidation::Structure | IncludeTierAlignment)`;
a validated result always aligns, so the level only matters to a report),
and
`with_strict_linkers()` (enables the
opt-in cross-utterance quotation and completion checks; `chatter
checks list` marks each code it turns on as `[Opt-in]`).

## Retained admission and consuming edits

`parse_source_with_parser(parser, source).admit(name, sink)` produces an
`AdmittedSourceChat` binding the exact source to its `ValidChatFile`. Its
`document()` view retains completed alignment for immutable consumers. Hold
that owner through analysis. `into_owned()` stores the source for later use.
`into_valid_file()` consumes the source binding and retains model admission.
Applications with an already admitted source/digest record can bind that record
and the validated model in their own private constructor, reusing their captured
source digest.

`AdmittedSourceChat::index()` walks the admitted parse once and returns an
`IndexedSourceChat`, a view borrowing it: every line in document order
(`lines()`, each an `IndexedLine::Header` or `IndexedLine::Utterance`), a
span for every header line (`header_lines()`), and for each utterance
(`utterances()`) its model line (`line()`, a `ModelLineIdx`, which headers
carry too), its main tier with continuation lines, its retraces, its
freecodes and its terminal and internal main-tier bullets, each bullet with
its interval admitted as a `MediaTiming`. Every entry holds its model node
beside its span (`IndexedHeader::header()`, `IndexedRetrace::node()`,
`IndexedFreecode::node()`), so a consumer keyed by span never pairs a span
list with its own walk of the model, and a freecode's code text is
`IndexedFreecode::code()`, a `&str`. A retrace says whether it is top level
or nested (`talkbank_model::model::ContentNesting`). Use
`IndexedUtterance::first_written_media_bullet()` for the earliest bullet on
the main tier, including inside a group or retrace. Use
`IndexedUtterance::selected_media()` for the bullet that times the utterance.
The terminal slot takes priority for utterance timing, followed by the
first direct internal bullet. For model-only consumers,
`TierContent::first_written_media_bullet()` returns the original
`MainTierBullet` and its written state. Every indexed span
is a `SourceText` (a `Span` and the text it covers) with no `Option`, so a
consumer neither unwraps a location nor re-checks an interval.

The index does not need a valid file, only a parse that recorded no
recovery. `parse_source_with_parser(parser, source).admit_error_free(sink)`
returns an `ErrorFreeSourceChat` (the source and its error-free parse, not
validated), which indexes the same way; it advances to an
`AdmittedSourceChat` with `admit(name, sink)` or, for a structural merge's
input, to a `DeferredTimingSourceChat` with
`admit_deferring_timing(rules, name, sink)`, which keeps its timing
requirements as obligations (`deferred()`) and also indexes. The three are
one generic owner, `SourceChat<'s, S>`, at three sealed standings `S`; the
names above are its aliases, and `source()`, `document()`, `index()`,
`into_owned()` and `into_source()` are the same methods on all three. E362
covers terminal and internal main-tier bullets, so the
`SourceIndexRefusal::NonPositiveBullet` arm is reachable only on the
unvalidated `ErrorFreeSourceChat`; the other arms name parser defects or a
defect of error-free admission, which refuses every recovery state
structurally. See
[Admitted Timing and the Indexed Source Parse](../../architecture/admitted-timing.md).

```rust,ignore
use talkbank_model::model::ContentNesting;

let admitted = parse_source_with_parser(&parser, source)
    .admit(TranscriptName::Anonymous, &sink)?;
let indexed = admitted.index()?;
for utterance in indexed.utterances() {
    let line = utterance.main_tier().text();
    if let Some(selected) = utterance.selected_media() {
        let timing = selected.into_inner().timing(); // start < end, by type
        println!("{line:?} {}..{}", timing.start_ms(), timing.end_ms());
    }
    for retrace in utterance.retraces() {
        if retrace.nesting() == ContentNesting::TopLevel {
            println!("retrace at {:?}", retrace.source().span());
        }
    }
}

// A file that parses cleanly but is not (yet) valid, read in document order.
// Each entry names its own model line; no counter is kept.
let clean = parse_source_with_parser(&parser, draft).admit_error_free(&sink)?;
let indexed = clean.index()?;
for line in indexed.lines() {
    let at = line.line().get();
    match line {
        IndexedLine::Header(header) => println!("{at}: {}", header.source().text()),
        IndexedLine::Utterance(utterance) => {
            for freecode in utterance.freecodes() {
                println!("{at}: code {}", freecode.code());
            }
        }
    }
}
```

Choose admission to match the consumer's claim. `ErrorFreeChatFile::admit`
consumes a `ParseProduct` and establishes error-free, recovery-free parsing,
retaining parse warnings. It supplies a syntax-admitted model for readers whose
policy permits unresolved model diagnostics. Complete semantic admission is
established by `ValidChatFile` under its recorded rules, after
`ErrorFreeChatFile::align`: every valid file had its alignment checked.
`ParsedSourceChat::admit` selects default rules and tier alignment for its
source-preservation claim.

`file.align().observe_validation(..)` retains the original parse owner through
the accepted or rejected model outcome in `ErrorFreeChatFile<ValidationAttempt>`.
Its `validation_result()` exposes that completed outcome and its findings.
`into_shared()` carries the same distinction through `SharedParsedValidation`.
An integration can preserve its existing narrower input policy by keeping the
appropriate parse/observed-validation owner and its source identity. A no-op
plan keeps that immutable owner. An actual edit consumes editing authority and
requires construction readmission for the changed model.

Begin document mutation by consuming `ValidChatFile::into_unchecked()`. This
withdraws source parse health, alignment observations and findings. Change an utterance through `edit_tiers()`, then
consume `validate_construction` to admit the completed model and
compute its current alignment. Construction admission uses the typed model
without reparsing serialized CHAT. Keep input digests associated with their
original source lineage through a transformation.

```mermaid
flowchart TD
    source[Retained exact source] --> parse[ParsedSourceChat]
    parse --> admitted[AdmittedSourceChat with ValidChatFile and computed alignment]
    admitted --> read[Immutable analysis reuses completed results]
    admitted --> model[Consume into_valid_file]
    model --> edit[Consume into_unchecked and withdraw document evidence]
    edit --> tiers[edit_tiers lends authored data]
    tiers --> construction[Consume construction validation]
    construction --> accepted[Current model admission and alignment]
    construction --> refused[Owned rejection with findings]
```

`UtteranceTiers` is an immutable read view through `tiers()` and utterance
dereferencing. Existing reads of `main` and `dependent_tiers` use that view.
Mutable access uses `edit_tiers().main` or `edit_tiers().dependent_tiers`.
`into_tiers()` consumes an utterance to extract owned authored fields.
Every tier edit withdraws utterance parse and alignment evidence, including
dependent-tier-only changes. Held language-analysis borrows prevent tier edits.

An `ErrorFreeChatFile` instead enters editing through its consuming
`into_editable()` transition. `ChatFileEdit::admit()` issues a recovery-free
completed edit. Its construction-aware validation methods retain accepted or
rejected model outcomes. Consumers can keep native parse warnings through
`validated()` and its shared parsed-validation owner where that is required.

Timing observations have distinct domains. An occupied terminal slot and a
positive measurable interval support different claims. Individual `%wor` word
bullets require positive duration. Missing word bullets describe partial timing.
Raw `ParseProduct` and refused admission retain malformed/recovered observations
for inspection. Source-bound adaptive admission retains explicit removal receipts
when a concrete word tier is refused. The timing rules and examples are collected
in [bullet validation](../../architecture/bullet-validation.md).

Merged drafts expose one `OutputUtterance` receipt per output utterance
(`utterances()`): `Retained(RetainedUtterance)` with its reference ordinal and
terminal bullet record, or `Inserted(InsertedUtterance)` with its donor
ordinal, `dependent_tiers()`, terminal bullet record and `order_decisions()`.
An unresolved utterance pair is an `OrderGuess` on the later (donor)
utterance, naming the reference utterance (`reference()`), the output
position it was placed at (`reference_output()`, which is not the holder's
position) and what the guess rested on.
Unresolved section placements are `draft_order_reviews()`: each
`DraftOrderReview` contains a `DraftOrderReason` and an
`OutputUtteranceBoundary`, whose `utterances_before()` counts output
utterances, including the boundary before the first utterance. Every rule,
reason and decision kind has a `stored_name()` for storage; a bullet edit
reason's is a `StoredReason` that says whether it names a repaired rule or the
caller's own reason. A draft repairs a speaker timing finding with
`repair_terminal_bullet(finding, FindingTurn, TerminalEdit)` and makes the
caller's own edits with `set_terminal_bullet` and `withdraw_terminal_bullet`,
which name an output by `OutputIdx`. The records
represent unresolved ordering conventions and live outside the transcript.

A merge input refused standalone only because the merge will supply or
repair its timing (an untimed linked `@Media`, E544, or its own speaker
timing findings, E362, E701 and E704) is admitted with those requirements as
obligations, and so is the linkage of an untimed `unlinked` `@Media`, which
the merged draft's timing decides. Admit every input once with
`ChatFile::validate_construction_deferring_timing(rules, &sink, name)`,
which returns a `DeferredTimingChatFile` (with no obligation for a valid
input) and still refuses any other finding; a caller already holding a
refusal classifies it (`ValidationFailure::classify`) and passes an
`Invalid(model)` through `model.into_deferred_timing(&sink)`, the same
admission. `DeferredTimingChatFile::into_document` releases the model when
the input is not merged after all.
Bind it like a valid input (`SourceBoundDonorSelection::bind` reads every
input as a `DeferredTimingDocument`) and take the draft
(`merge_chat_files_with_donor_selection_draft`). The draft lists the
obligations: `timing_obligations()`, placed at output positions, and
`pending_media_obligations()`. Repair each placed finding with
`repair_terminal_bullet`, citing the draft's own finding from
`draft.file().speaker_timing_findings()`; settle a media obligation with
`settle_media()`, after the bullet edits. `validate` refuses with
`MergeError::UndischargedObligations` while one is undischarged, then holds
the output to complete validation like any other merge.
`Merged::media_settlement()` records the outcome: `Linked { before,
evidence }` when the draft is timed, or `StaysUnlinked` when an untimed
draft keeps an `unlinked` declaration. A draft with no timing cannot settle
an untimed linked declaration, and that obligation stands.

## Admission for dependent-tier regeneration

`TreeSitterParser::admit_replacing_tiers` is a separate input boundary for a
transform that will actually remove and regenerate dependent tiers.
`ReplacementTiers::Morphosyntax` removes `%mor` and `%gra` together;
`ReplacementTiers::WordTiming` removes `%wor` while retaining morphology.

For header-dependent policies, `admit_planned_tiers` supplies immutable references
to all typed headers to a one-shot callback. Returning `None` preserves every
tier and requires whole-document validity; returning a replacement selection
physically removes only that domain. Header lowering happens once, before
pending source-bound utterances lower once. The callback sees misplaced headers
too, but cannot excuse header faults. `AdmittedReplacement::selection` records
the actual optional removal selection; an unfinished producer plan is a tool
failure, never CHAT invalidity or validation success.

The parser parses once. Its generated, source-bound traversal selects concrete
tier nodes and omits them before lowering the retained model. The recovery
backstop excludes those exact discarded subtrees, not diagnostic codes or
overlapping byte spans. Headers, main-tier/retrace errors, retained dependent
tiers, unclassified recovery and global forbidden-control checks remain subject
to refusal. The retained model must pass normal validation and tier alignment.

The resulting `AdmittedReplacement` owns both immutable `ValidChatFile` evidence
for the retained document and the original `ParsedSource`. Its removal receipt
records each selected tier's original span and whether it contained syntax
recovery. Absence of syntax recovery does not prove that discarded content was
semantically valid. This API does **not** certify the original bytes as valid
CHAT and never repairs or marks recovered content clean.

A pass-through, keep-tier or incremental preservation path must validate what
it will retain; it cannot use whole-file tier removal to excuse faults in copied
content. After admission, transformations still need completion and output
validation before writing. `into_valid_file` explicitly consumes the
source/removal association; `ValidChatFile::into_unchecked` consumes validity
before editing. No serialized CHAT is reparsed to establish these states.

### Adaptive word-timing regeneration

`admit_word_timing_plan` returns `WordTimingAdmission`, not unconditional
`AdmittedReplacement`. Its disposition is preserved, replaced with a completely
valid retained document, or `Regenerating(AdmittedTimingRegeneration)`.
The last branch is possible only when concrete discarded source-bound `%wor`
tiers contain recorded timing and their removal leaves the linked-media timing
requirement outstanding. The model and original source remain bound to the
removal receipt; no original-byte output proof is issued.

Only the word tiers actually at fault are removed; the others are retained.
Each `RemovedTier` carries a `RemovalCause` naming why: `OwnLowering` (the
tier itself did not lower cleanly), `LocatedValidation` (validation errors
inside its source span), `UnattributedValidation` (errors in no word tier, so
every remaining word tier was removed, sharing those diagnostics) or
`Selected` (a fixed `ReplacementTiers` request). `RemovalCause::diagnostics`
returns the diagnostics that cost the tier, so a consumer can report which
codes cost which tier.

`PendingTimingChatFile` retains an immutable working model, the observed
`MediaTimingObligation`, its actual validation warnings and transcript name.
`into_editable` consumes this snapshot into `TimingRegenerationEdit`. Mutations
belong to that draft. Its `complete` operation consumes the draft, withdraws
stale source/computation metadata, checks recovery and performs full
construction-aware regeneration validation with the retained name. The result
is `TimingRegenerationAdmission::Ready` or a fresh `Pending` snapshot.
`TimingRegenerationFailure` retains a refused draft and its name, or the full
validation failure. The complete validator owns the actual media/timing verdict.

```mermaid
flowchart TD
    snapshot[Pending snapshot and transcript name] -->|into_editable| draft[TimingRegenerationEdit]
    draft -->|complete consumes draft| recovery[Complete edit admission]
    recovery -->|recovery remains| refused[Refused draft and original name]
    recovery --> validation[Construction-aware regeneration validation]
    validation --> ready[ValidChatFile with current findings]
    validation --> pending[Fresh pending snapshot and current findings]
    validation --> invalid[ValidationFailure with model and original name]
    pending -->|into_editable| draft
```

The draft exposes mutation and read-only inspection. Completion supplies its
original identity for filename-dependent rules. A named W110 observation is
recomputed for the edited model with that same stored name. Successful model
validation carries the already-owned identity in its result record. Pending
admission supersedes prior warnings when editing begins, and completion retains
the new attempt's warnings.

UTR/FA establishes actual timing through the draft. Complete output admission
runs all applicable rules, including E544. Unrelated retained faults, intrinsic
failures and preservation/NoAlign paths retain their own refusals. Missing
timing without concrete discarded timing is ineligible for the adaptive
source-bound state.

## Working with the Model

`ChatFile` derives participant and language declarations from its current typed
headers. Use `declared_speakers()` for the roster, `all_participants()` for
borrowed declaration/ID pairs and `language_declaration()` for the language
header. Utterances live in `lines` and are iterated via `chat_file.utterances()`.

```rust,ignore
{{#include ../../../../crates/talkbank-transform/tests/integration/book_library_usage_examples.rs:book_model}}
```

Each dependent-tier entry carries its typed value in `entry.tier`; match that
`DependentTier`, not the entry wrapper. Select just `Mor` for this read-only
example. A transform that promises to preserve all tiers must also preserve
the variants it does not change. `MorTier::items()` returns `&[Mor]`; each `Mor`
has a main `MorWord` plus optional post-clitics.

## Serializing to CHAT

Only a valid transcript is written. The canonical writer, the `WriteChat`
trait, is implemented for `ValidChatFile` (and the owners that carry one), not
for a bare `ChatFile`: parse and validate first, then bring `WriteChat` into
scope and call `to_chat_string()` for a fully rendered CHAT string, or
`write_chat(&mut writer)` to stream into any `std::fmt::Write`.

```rust,ignore
{{#include ../../../../crates/talkbank-transform/tests/integration/book_library_usage_examples.rs:book_chat}}
```

A model the parser recovered cannot be written (it would silently drop or
alter the lines it could not read), and neither can one that parses but
breaks a validation rule. The transforms that produce a transcript (merge,
speaker relabeling, rediarization, sanitization, normalization) read a valid
transcript through the sealed `ErrorFreeDocument` capability and validate
their result under the same rules and name
(`ErrorFreeDocument::validate_successor`) before it can be written.

Serialization need not preserve the original bytes. Editing a model consumes
its proof: `ErrorFreeChatFile::into_editable` gives a `ChatFileEdit`, and only
validation of the completed edit (`admit()` then `validated`) yields something
writable again. Retain the source-admission carrier described above when the
requirement is unchanged original bytes; it writes the source, not the model.

## Building a transcript from model nodes

A converter from another format builds a transcript with
`talkbank_transform::build_chat`. Give each utterance's main tier as model
nodes (`MainTierInput::Typed(TypedMainTier)`), never as CHAT text: the nodes
come from the model's admitting constructors, the builder applies what the
parser applies to a main tier it reads, and `validate_construction` admits
the file. The body is one ordered list of utterances and `@Comment` lines
(`BodyItem`). A participant's code is a `SpeakerSpelling`
(`SpeakerSpelling::admit`, the rule for a declared code); an utterance's
speaker is a `MainTierSpeaker` (`MainTierSpeaker::admit`, the same rule plus
the eight-character limit of a main tier), and `MainTierSpeaker::spelling()`
compares it with the participant. Its `[- code]` precode and timing are typed
fields of its `UtteranceDesc`; the precode names a secondary language the
description declares, never the primary one. `build_chat` consumes the
description, so its nodes move into the file. `MainTierInput::Text` remains
for a caller that holds CHAT text; blank text is refused, so omit the body
item instead.

```rust,ignore
{{#include ../../../../crates/talkbank-transform/tests/integration/book_library_usage_examples.rs:book_build_typed}}
```

Nodes whose spelling CHAT decides are built from values: a timed pause from
its length (`TimedPause::from_length(PauseLength::from_millis(ms)?)`, which
writes `(5.0)`, `(1:05.25)`, or minutes past the hour as `(75:00.0)`), and a
number from `num_words` as words (above). To change a built word's whole text,
`word.replace_simple_text(WordText::new(text)?)` has one refusal, the text's;
to change only the text it begins with (a capital) and keep its other leaves,
`word.leading_text_mut()` lends the leading text when there is one, and its
`replace(WordText::new(text)?)` has the same one refusal.

A converter that writes CA overlap marks unindexed asks the overlap query
which of its sets need an index (`OverlapQuery::of(&file)`,
`IndexProposals::new(..).pair().sound()`), then writes the indices into the
model with `SoundPairing::apply()`, which returns the indexed file or an
internal `IndexWriteFailure` (never a file missing an index), and validates
the result. See
[Overlap Pairing](../../architecture/overlap-pairing.md#writing-the-indices-into-the-model).

## Serializing to JSON

Model JSON describes valid transcripts only. The one writer,
`talkbank_transform::json::to_json(&ValidChatFile, JsonLayout)`, takes the
validity proof, so a parse-only, recovered or rejected model has no route to
JSON. A transcript that is not valid is described by its diagnostics instead
(`talkbank_transform::diagnostics_wire`).

```rust,ignore
{{#include ../../../../crates/talkbank-transform/tests/integration/book_library_usage_examples.rs:book_json}}
```

The schema for `ChatFile` lives at `schema/chat-file.schema.json` and is
regenerated from the Rust types via `just schema-gen`. The writer does not
check its output against the schema at run time; the reference-corpus tests
check that what it writes conforms, which is where drift between the model and
the schema is caught. `talkbank_transform::validate_json_string` checks any
JSON string against it.

To go straight from CHAT text to JSON, `talkbank_transform::chat_to_json(content,
name, layout)` parses, aligns, validates under every rule and serializes in
one call, returning a `JsonRefusal` with every diagnostic for a transcript
that is not valid. It takes a `JsonLayout` (`Pretty` or `Compact`) rather than
a bare `bool`.

## Adapting CHAT to a downstream token API

Use the canonical main-tier visitor when a token represents a morphology
position. It selects correction words, skips retraced and excluded material,
and retains commas, tag markers and vocatives in the same sequence that
`%mor` uses. Each position lends its token text, typed index and source
payload. A tag consumes a morphology item and has its own source separator.

```rust,ignore
use talkbank_model::alignment::helpers::visit_mor_positions;
use talkbank_model::model::Utterance;

fn token_texts(utterance: &Utterance) -> Vec<&str> {
    let mut tokens = Vec::new();
    visit_mor_positions(&utterance.main.content.content, &mut |position| {
        tokens.push(position.token_text());
    });
    tokens
}
```

For source-aware exports, match `position.payload()`. A lexical position
exposes the selected `Word` and, for a correction, its replacement anchor.
A tag position exposes the exact `Separator`.

For the dependent side, `MorTier::items()` addresses main-to-MOR items.
`MorTier::chunk_positions()` addresses the sequence used by `%gra`, including
post-clitics and the terminator. The host-item index belongs to an item, and
a relation's authored indices refer to chunks.

For standard tiers on an aligned utterance, `mor_pairing()?.visit_rows()`
yields a selected main token with its actual MOR item, a main-only token,
or a MOR-only item. The pairing carries the retained mismatch findings
and counts. The terminators belong to their tiers. Use
`gra_pairing()?.into_table().rows()` for the chunk-level sequence. Each
populated chunk position carries its MOR host index, which joins to the
item index from the main/MOR visitor. Post-clitics share their item host.
The terminator has a chunk position and no item host. Each populated GRA
side carries its own relation index. The main-tier-only visitor also works
before validation or when no MOR tier is available.

`pho_pairing()` and `sin_pairing()` distinguish `NativePairing::Computed`
from `NativePairing::Blocked`. Visit computed rows with `try_visit_rows()`
to borrow a main position and its actual tier item, or see which side is
unmatched. A blocked pairing lends the findings from the skipped comparison.
For a table cell, the source position's `alignment_text()` preserves an
atomic group, pause or action as one display unit.

For source display, parse with `talkbank_model::SourceBoundParse::parse()`
and use `source_transcript()`. Check `diagnostics()` for the
producing parser's findings. A built transcript lends its own
`SourceLine` sequence, including unreadable lines and parser records.
Match the utterance case and read `main_body()` and each
`dependent_tiers()` entry's `body()`. Each body returns a borrowed
`SourceText` or a location error for that entry. The model label comes
from `entry().kind()`. The source owner supplies the bytes, so a consumer
can use one ordered walk even when successive turns have the same speaker.
The transform crate's `ParsedSourceChat` lends this same view before its
consuming admission.

```rust,ignore
use talkbank_model::{DocumentParser, SourceBoundParse, SourceLine};

fn print_tier_bodies(parser: &impl DocumentParser, source: &str) {
    let parsed = SourceBoundParse::parse(parser, source);
    for finding in parsed.diagnostics() {
        eprintln!("{} {}", finding.code.as_str(), finding.message);
    }
    let Some(transcript) = parsed.source_transcript() else {
        return;
    };
    for line in transcript.lines() {
        match line {
            SourceLine::Utterance(turn) => {
                match turn.main_body() {
                    Ok(body) => println!("{} {}", turn.utterance().main.speaker, body.text()),
                    Err(error) => eprintln!("{error}"),
                }
                for tier in turn.dependent_tiers() {
                    match tier.body() {
                        Ok(body) => println!("%{} {}", tier.entry().kind(), body.text()),
                        Err(error) => eprintln!("{error}"),
                    }
                }
            }
            SourceLine::Header(_) | SourceLine::Unreadable(_) | SourceLine::Record(_) => {}
        }
    }
}
```

### Rustling integration notes

Rustling's adapter at the reviewed revision pins Chatter v0.34.3. That pin
already provides the roster, MOR chunk sequence, canonical main-tier position
order and tier body locations. The newer `token_text()` exposes tag
glyphs and the already-selected lexical text through the same walk, so the
adapter can use it for its entire main-tier token sequence.
The source transcript view replaces the adapter's separate line-block scan
and speaker resynchronization. The adapter can surface a missing tier range
on that entry and handle the other bodies independently.
For Rustling's optional validation mode, consume the parse with
`review_with_policy()` and read the findings and display view from the
result. Parse-only mode reads the view from the original parse owner.
Use `first_written_media_bullet()` when exporting the earliest annotation
and preserve the written bullet state. The adapter's Python token shape,
custom-tier selection and explicitly lenient fragment policy belong to that
consumer. [Reviewed Rustling adapter](https://github.com/jacksonllee/rustling/blob/5cb062c5da5c953e160bb57c2f497e6506982c8f/src/chat/from_chatter.rs)

## Extracting `%mor` words in runs

`talkbank_transform::extract::extract_words(&file, PositionalDomain::Mor)`
returns each utterance's `%mor` words as one flat list.
`extract_mor_runs(&file)` (or `collect_mor_runs(content)` for one
utterance's content) returns the same words partitioned into runs: maximal
stretches of plain words with nothing else between them, which a tokenizer
may re-split as one piece of text. An annotated word, each word of a
replacement and a tag-marker separator each form a run of their own;
retraces, untranscribed material, pauses, events, markers and container
edges end a run. The words inside an annotated group such as `<the big> [!]`
form one run, because a run never crosses a scope edge.

Flattening the runs gives exactly the flat extraction, so a consumer that
needs both reads them from one call instead of running a second walk.
`MorRuns::words()` iterates the flattened words and `run_lengths()` gives each
run's length.

```rust,ignore
{{#include ../../../../crates/talkbank-transform/tests/integration/book_library_usage_examples.rs:book_mor_runs}}
```

## Comparing a transcript word with an outside word

To decide whether a transcript word and a word from outside CHAT (a speech
recognizer's token, a lexicon entry) are the same word, compare their
`LexicalKey`s: `Word::lexical_key()` for the transcript side and
`LexicalKey::from_external_token(NonEmptyStr)` for the other. Both apply
one rule: the word's cleaned spelling under Unicode's canonical caseless
match, with an outside token's curly single quotes read as CHAT's
apostrophe. An untranscribed marker (`xxx`, `yyy`, `www` in any case) has
no key on either side (`NoLexicalKey::Untranscribed` for a transcript word,
the `UntranscribedStatus` for an outside token), and a CA word that spells
nothing has none (`NoLexicalKey::SpellsNothing`). Do not lowercase or filter either side by hand;
the two sides then drift apart. The key is lexical identity only: which
words count as spoken (omissions, the original or the replacement of
`dog [: doggy]`) is the spoken-word selection's question, below.

```rust,ignore
{{#include ../../../../crates/talkbank-transform/tests/integration/lexical_key.rs:book_lexical_key}}
```

## Selecting the words that were said

To offer a transcript's words for matching against words from outside CHAT,
take them from `MainTier::spoken_words()` (or `SpokenWords::of(content)` for
any slice of main-tier content) rather than walking the content yourself.
`for_each`, `try_for_each` (with an early exit) and `for_each_word` hand
over the selected items in document order through Chatter's one content
walker; nothing is collected unless you collect it.

Each item is a `SpokenItem`: `Word(SaidWord)`, a word that was said, or
`Code(&Freecode)`, a `[^ ...]` code standing between the said words, for a
caller that places codes by word. A `SaidWord` is made only by the
selection; it has the word node (`word()`, for its location, cleaned text or
identity) and lends its `SpokenReading` (`reading()`): `Lexical(LexicalKey)`,
or `Untranscribed(UntranscribedStatus)` for `xxx`, `yyy` and `www`, which
keep their place as placeholders (an outside word may correspond to one even
though no key can equal it).

Speech is a named traversal domain, `TierDomain::Speech`, beside `%mor`,
`%pho`, `%sin` and `%wor`, so its decisions are rows in the same tables:
it enters every container and excludes nothing by annotation (retraced and
reformulated material, `[e]`-excluded words, quotations and phonological and
sign groups all count), it takes every word role but an omission, and it
takes a replacement's said form as `%pho` and `%sin` do. Each kind is
decided once:

| Content | Example | Selection |
| --- | --- | --- |
| word | `dog`, `dog [!]`, `dog [e]` | a word |
| retraced word | `<a dog> [/] a cat` | a word |
| filler, fragment, nonword | `&-um`, `&+fr`, `&~gaga` | a word |
| phonetic word | `bababa@u` | a word |
| untranscribed word | `xxx`, `yyy`, `www` | an untranscribed placeholder, by kind |
| omitted word | `0is`, CA `(word)` | nothing: it was not said |
| word that spells nothing | CA `&-↫w-w-w↫` | nothing: no key to compare |
| replaced word | `goed [: went]` | the said word (`goed`), decided as a word |
| free code | `[^ c]` | a code: a position between words |
| event, action | `&=laughs`, `0` | nothing |
| other speaker's event | `&*MOT:yeah` | nothing |
| pause, separator, overlap point | `(.)`, `,`, `⌈` | nothing |
| internal bullet | a mid-tier timing bullet | nothing |
| long feature, nonvocal, underline marks | `&{l=X`, `&{n=X}` | nothing |
| unreadable content, orphan annotation | (invalid input only) | nothing |

The content kinds, the domains and the word roles are each matched
exhaustively with no catch-all arm, so a new kind of content, domain or
role does not compile until every table decides it. The table is tested over
two reference files, `corpus/reference/content/spoken-words.cha` and
`corpus/reference/ca/spoken-words-ca-omission.cha`:

```rust,ignore
{{#include ../../../../crates/talkbank-transform/tests/integration/spoken_words.rs:book_spoken_words}}
```

## Overlap queries

`OverlapQuery::of(document)` answers questions about a transcript's CA
overlap marks (`⌈ ⌉ ⌊ ⌋`) from Chatter's own pairing of them, so a converter
never slices CHAT text between glyphs. Openings are named by `OpeningId`
(`Top` or `Bottom`), taken from `query.overlaps()`; use ids from the same
query.

- `region_content(opening)` gives the spoken content of the region the
  opening begins, to its closing mark (across the speaker's own later lines)
  or, for an onset-only region, to its utterance end.
- `segment_after(opening)` gives the content after the opening up to the
  next overlap point of any kind in the same utterance, or to its end: what
  a source recording the text after each bracket compares with. A word a
  point cuts contributes only its part on the segment's side
  (`PartialWord`, `CutPart::{Head, Middle, Tail}`).

```rust,ignore
{{#include ../../../../crates/talkbank-transform/tests/integration/overlap_queries.rs:book_region_content}}
```

```rust,ignore
{{#include ../../../../crates/talkbank-transform/tests/integration/overlap_queries.rs:book_segment_after}}
```

Pairing proposals, writing proposed indices (`SoundPairing::apply`) and the
byte-exact index splice are described with their design in
[Overlap pairing](../../architecture/overlap-pairing.md).

## Custom Error Handling

Lower-level parser entry points stream diagnostics through the
`ErrorSink` trait. Implement it to collect, count, filter, or forward
errors as they arrive, useful when you need finer-grained control than
the `Result<ParsedChatFile, PipelineError>` shape `parse_and_validate` returns.

```rust,ignore
{{#include ../../../../crates/talkbank-transform/tests/integration/book_library_usage_examples.rs:book_sink}}
```

This last recipe checks that a custom sink implements the interface. Its empty
handler intentionally records nothing; use `ErrorCollector` or implement the
actual reporting behavior your application needs. Discarding a diagnostic does
not repair invalid CHAT or turn an internal tool failure into a valid result.

`ErrorSink` is `Send + Sync`, and a blanket `&T: ErrorSink` impl means
borrowed references are sinks too, no `Arc` wrapper required. The
built-in `ErrorCollector` (gathers into a `Vec`), `ParseTracker` (counts
by severity), and `NullErrorSink` (discards) cover most common needs;
implement `ErrorSink` directly for everything else.

## Crate Selection Guide

| Need | Crate |
|------|-------|
| Data model types, error types, `WriteChat`, `ErrorSink` | `talkbank-model` |
| Tree-sitter CHAT parsing (low-level, incremental support) | `talkbank-parser` |
| re2c CHAT parsing (low-level, batch) | `talkbank-parser-re2c` |
| Full pipeline (parse + validate + JSON, schema validation) | `talkbank-transform` |

`talkbank-model` is the foundation, every other crate depends on it. If
all you need are the AST types and validation, model alone is enough.
`talkbank-transform` brings parsing and JSON; its default `validation-runner`
feature additionally brings batch validation and caching.

## Batchalign3-Facing Surface

If you are building Batchalign3 or another external consumer, the stable
surface is usually:

| Batchalign3 need | Prefer |
|------------------|--------|
| Full-file parsing with retained diagnostics | `talkbank_model::ParseProduct::parse` with either backend |
| Parse/validate contracts and typed model access | `talkbank-model` |
| Alignment-aware downstream consumers (`align`, `compare`, `benchmark`) | `talkbank-model` alignment helpers plus the model AST |
| Checked source/model admission with either backend | `talkbank-transform` |
| `%mor` words for tagging, flat or partitioned into runs | `talkbank_transform::extract::{extract_words, extract_mor_runs}` |

For batch workflows, keep parser instances reusable and keep alignment
logic separate from parse semantics.
