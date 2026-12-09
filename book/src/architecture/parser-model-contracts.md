# Parser, Model, and API Contracts

**Status:** Current
**Last updated:** {{git-dates:page}}

This page describes the boundaries between source parsing, recovery, model
validation and serialization. For compiled examples, use
[Library Usage](../chatter/integrating/library-usage.md); for compatibility,
use [Versioning](../chatter/integrating/versioning.md). A current implementation
description is not a promise that every pre-1.0 API is stable.

Both parsers follow the shared model's
[no-defaults/no-sentinels principle](chat-model/chat-model.md#no-silent-defaults-or-sentinels).
A recovered value must represent observed data and its explicit recovery state.
Parser failure must not become empty successful content or an invented required
field; those substitutions cause diagnostic cascades and silent corruption.

## Parser entry points

`TreeSitterParser` and `Re2cParser` are peer implementations of the shared
`ChatParser` contract. Tree-sitter was prototyped first and is the current CLI
default; it does not own the shared model. Either backend can motivate model
changes, including explicit malformed or recovery states. See
[shared model ownership](parser-backends.md#equal-backends-one-shared-model).
Reuse a Tree-sitter handle when processing multiple inputs. Shared model types
do not establish identical recovery,
diagnostics or complete behavioral equivalence. See
[parser backends](parser-backends.md) for supported comparisons and fragment
context.

The inherent `TreeSitterParser::parse_chat_file` method and the streaming
`ChatParser` trait have different result contracts:

| Boundary | Outcome | Diagnostics |
| --- | --- | --- |
| Inherent whole-file parse | `ParseProduct::Built { file, diagnostics }` or `Unbuildable { diagnostics }` | Retained in the product |
| Streaming/fragment parse | `ParseOutcome::Parsed(value)` or `Rejected` | Reported separately through the supplied `ErrorSink` |
| Required model admission | `ValidChatFile` or an explicit failure | Parsing and validation evidence must both be considered |

There is no `Success / Partial / Failed` status field in `ParseOutcome`.
A built model can still carry error diagnostics. Conversely, a rejected outcome
does not authorize discarding diagnostics already emitted to the sink.
Fragment parsing has one public API on both backends, the `ChatParser`
entry points (`parse_word`, `parse_main_tier`, and so on); neither backend has
an inherent fragment parser of its own.

## Recovery is not admission

Recovery makes retained content available for inspection and editor diagnostics.
It does not make malformed source valid. A caller must not treat
`is_built()`, `is_parsed()`, or the absence of a panic as an admission proof.

`parse_validated_with_parser` requires validation and returns `ValidChatFile`
under the requested `RuleSelection`, with alignment always checked. Its admission boundary checks internal
failure evidence before severity filtering, then rejects parse errors or an
unbuildable product before model validation. Internal failure is not a verdict
that the transcript is invalid.

The optional-validation convenience APIs return a mutable `ChatFile` and may
skip checks according to their options. Do not substitute them for required
admission merely because both APIs can return a model.

The recovery design forbids inventing required text, words, enum choices or
timestamps to make construction succeed. That is a requirement to verify at
each producer/converter boundary, not a blanket claim that every backend
already satisfies it. Inspect actual retained model and serialized output in
regressions; an emitted error code alone cannot detect fabricated values.
Source diagnostics must describe the original input, not invented replacements.

Bullet-text lowering likewise distinguishes a rejected body from an absent
optional dependent-tier body. A `MISSING` continuation is reported and rejects
its body; only a written continuation becomes a model segment. Low-level
bullet-text and dependent-tier adapters carry `ParseOutcome` inside their
producer-failure `Result`, so callers cannot construct a tier from a rejection.

Timing-tier text and its derived segments likewise have a single admission
owner. `TimTier::from_text` classifies source or JSON text as parsed, unsupported
or empty, and readers cannot mutate that classification or its segments.
Unsupported text remains available for E603; empty declarations remain for
E756. JSON preserves the original string and re-enters the same constructor.

Time headers use the same ownership boundary: `TimeDurationValue` and
`TimeStartValue` classify their text once, with read-only segments or a copied
`TimeValue`. Callers cannot pair out-of-range source text with valid numeric
components to bypass clock assessment. Neither value has an empty state: they
are built only from `HeaderText`, content proven nonblank, so a time header
with nothing after its colon is `Header::EmptyContent` (E553) and an empty
start has no clock reading at all rather than midnight. Their JSON remains a
string and re-enters the same admission through `try_new`, which refuses
blank text.

The time readers share numeric decoding and the closed set of field
counts. The header reader carries each number's fit to the CHECK
template and retains the resulting assessment. The `%tim` reader
decodes numbers directly. The destination also determines the units of
a two-field point. In the authored `clock-contexts.cha` example,
`17:30` means 17 hours and 30 minutes in a duration range, and 17
minutes and 30 seconds in the corresponding `%tim` range.
The same timing tier begins with bare `45` seconds and a range with
three fields at each endpoint. `TimState::Parsed` owns the complete
`NonEmptyVec<TimSegment>` beside the original tier text. The first
decoded segment establishes nonemptiness. A failed later token refuses
the whole segment sequence, leaving the source text available for validation.

```mermaid
flowchart LR
    source["CHAT or JSON clock text"] --> parse["Decode fields and establish arity"]
    parse --> headers["Header numbers with template evidence"]
    parse --> tier["%tim numbers"]
    headers --> duration["Duration range: hours and minutes"]
    headers --> start["Start: minutes and seconds"]
    tier --> units["Tier: minutes and seconds"]
    duration --> admitted["Retain clock and template assessment"]
    start --> admitted
    units --> body{"Every segment decoded?"}
    body -->|Yes| complete["Parsed state owns nonempty segments and original text"]
    body -->|No| unsupported["Unsupported state retains original text for validation"]
```

## Source identity and coordinates

Absorbed anonymous text is read through the generated source-region capability.
After consuming range admission, its ordered fragments retain source identity
and checked UTF-8 boundaries while excluding real child bytes. The unsupported
tier reader borrows a single fragment or combines split fragments; observed
emptiness keeps an empty tier, while recovery is not fabricated as empty content.

Keep the original UTF-8 source with the diagnostics that refer to it. Do not
normalize line endings, trim whitespace or rebuild source from a model before
using source byte offsets. Transformed text is a different coordinate space.

`parse_source_with_parser` binds the original source and its parse in
`ParsedSourceChat`. Calling `admit` consumes that state and checks complete
rules and tier alignment before returning `AdmittedSourceChat`, which couples
unchanged source bytes with an immutable admitted model. There is no public
constructor that combines arbitrary text with an unrelated model proof.

`into_product` releases recovery data without that admission authority;
`into_valid_file` relinquishes the source-byte binding. A transform that removes
and regenerates tiers uses its separate replacement admission, not unchanged
source preservation. See the [library guide](../chatter/integrating/library-usage.md).

Fragment source admission checks input length and document extent. Model
rebasing is a separate consuming admission: `FragmentSource::rebase` and
`rebase_from` return `Result<T, FragmentRebaseError>` and reject every located
span outside the admitted input. This check also runs when the document origin
is zero. `SpanShift::try_map_spans` owns the value for the whole pass and
translates each span where it lies (nothing is moved or rebuilt), then returns
the value or a failure; on failure the partly translated value is dropped, never
lent to the caller. Implementations write `SpanShift::shift_spans`, which only a
pass can call: it needs a `SpanShiftPass` token, branded to that pass, that only
`try_map_spans` makes. Skipped fields and independently owned diagnostic
snippets retain their own coordinates.

Tree-sitter wrappers may explicitly project their own container extents and
diagnostic ranges onto the caller input before translation. Payload spans are
checked, not blanket-clipped. `try_map_spans` is the model's only span
operation callers can start; an edit-style shift is a closure over it, kept with
the tests that need one.
When a diagnostic cannot be translated, the sink reports an internal failure with the
original message and snippet and no fabricated document location or labels.

For fragments, respect the API's source origin and contextual policy. A
document-relative offset is not an index into a fragment string. Legacy
synthetic wrappers and native fragments are not interchangeable evidence.
See the [diagnostic contract](../chatter/integrating/diagnostic-contract.md)
for checked presentation and client coordinate conversion.

### Typed dependent-tier fragments

Each typed request selects the generated registry label, the wrapper
ending and the returned payload together. A whole tier selects its own
payload type. A MOR word, grammatical relation or phonological word
projects a single item before rebasing. A lone MOR word uses the
wrapper's terminator and returns only the authored word.

```mermaid
flowchart TD
    Request[Typed tier or item request] --> Envelope[Registry label and wrapper ending]
    Input[Caller source and origin] --> Envelope
    Envelope --> Tier[One lowered tier covers the caller input]
    Tier --> Payload[Consume the requested typed payload]
    Payload --> Placed[Rebase the selected result into caller coordinates]
```

The wrapper selects a single tier directly from the lowered document's
iterator. A second tier refuses the fragment. The phonological word
route admits the original source once and shifts only the word it
returns. Producer kind failures and invalid source shapes still have
separate diagnostics.

## Serialization and downstream consumers

CHAT serialization writes the model's representation. Semantic equivalence,
byte-exact source preservation and validity are separate properties; state which
one a test establishes. Derived word spelling is not an original source slice.

Downstream alignment and transformation code should consume typed projections
and explicit admission results. Parse-health metadata helps identify recovery;
it is not a replacement for whole-document validation or an acoustic-quality
judgment. The [JSON contract](../chatter/integrating/json-output.md) likewise
distinguishes computed display fields, model structure and schema checks.

String representation is an implementation choice, not a universal storage
restriction or allocation guarantee. Consult the owning types and
[memory architecture](memory-and-ownership.md) instead of copying layouts into integrations.

## Review and verification

For a boundary change, inspect its producers, consumers and failure paths
together. Keep constructor, wire-format and policy controls even when typestate
prevents an invalid transition later in the pipeline. Exercise the actual public
API and observe diagnostics, model content and output where each matters.

Use the [spec workflow](../contributing/spec-workflow.md) and
[development checks](../contributing/dev-checks.md) for current verification.
A signature-name scan cannot prove honest recovery, complete validation or
backend conformance. Compatibility promises for 1.0 remain a separate
[readiness requirement](../contributing/one-zero-readiness.md).
