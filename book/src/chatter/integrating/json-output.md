# JSON Output Reference

**Status:** Reference
**Last updated:** {{git-dates:page}}

This document describes the structure of JSON produced by `chatter convert to-json`.
For the formal JSON Schema, see [JSON Schema](json-schema.md).
Examples below are selected fields, not complete transcript fixtures. Ellipses
are schematic placeholders, not JSON syntax; omitted fields and source spans
must not be inferred from these illustrations.

## Quick Start

```bash
# Parse, align and validate, then print pretty-printed JSON
chatter convert to-json file.cha

# Write to file
chatter convert to-json file.cha -o file.json

# A directory tree, mirrored under --output-dir
chatter convert to-json corpus/ --output-dir corpus-json/
```

Model JSON describes **valid files only**. Every transcript is parsed,
aligned and validated under every rule before it is serialized, and there is
no flag that skips any of it. A file that is not valid writes no JSON.
Instead its diagnostics record goes to standard output, one line, the same
`type: file` record `chatter validate --format json` writes for it (see
[the diagnostic contract](diagnostic-contract.md)):

```json
{"type":"file","status":"invalid","file":"broken.cha","error_count":1,"errors":[{"code":"E316","severity":"Error","message":"...","line":7,"column":12}]}
```

The command then exits 1 (3 when the tool itself failed on the file, with a
`status: internal_failure` record). In directory mode each refused file gets
its record, any JSON an earlier run wrote for it is removed, and the summary
on stderr counts the files that were not valid separately from those that
failed. `chatter validate` explains each diagnostic in full.

Because only valid files are written, the JSON never holds a recovery shape
(a header or tier that did not parse, a rejected bullet, an orphan
annotation), and the published schema (`v0.3`) omits them; see
[JSON Schema](json-schema.md#what-changed-in-v02).

## Top-Level Structure

```json
{
  "lines": [ ... ]
}
```

A `ChatFile` serializes one top-level field, `lines`, which preserves file
order. Participant declarations, ID metadata, languages, options and media
remain in their header lines; there are no separate top-level copies. Rust
metadata accessors derive their views from the current headers. The source
coordinate indexes belong to separate source owners. Each line has a `line_type` discriminator:

| `line_type` | Description |
|-------------|-------------|
| `"header"` | File header (`@Begin`, `@Languages`, `@Participants`, etc.) |
| `"utterance"` | Main tier + dependent tiers + alignment |

`@Comment:` is a `"header"` line whose `header.type` is `"comment"`, not
a third line variant. Its payload is structured `content` (`BulletContent`),
not a plain `text` field.

## Word Fields

Words are the fundamental unit. Every word in the main tier `content` array
carries these fields:

| Field | Type | Always? | Description |
|-------|------|---------|-------------|
| `type` | `"word"` | yes | Discriminator |
| `raw_text` | string | yes | Current CHAT spelling derived from typed structure, including markers |
| `cleaned_text` | string | yes | NLP-ready text (shortenings restored, markers stripped) |
| `content` | array | yes | Structured breakdown of word parts (see below) |
| `category` | string | no | `"omission"`, `"filler"`, `"nonword"`, `"fragment"`, `"ca_omission"` |
| `form_type` | string | no | Special form code: `"c"`, `"d"`, `"f"`, `"x"`, etc. |
| `lang` | object | no | Language marker (see Language-Switched example) |
| `untranscribed` | string | no | `"unintelligible"` (xxx), `"phonetic"` (yyy), `"untranscribed"` (www) |

Word content items use `"content"` for the text value:

```json
{ "type": "text", "content": "dog" }
```

### Computed Fields

`raw_text`, `cleaned_text` and `untranscribed` are computed views, not
independently authoritative input fields. Imported values cannot override the
typed content, category, form, language or part-of-speech markers. Import still
requires model validation; ignoring a stale display field does not admit
malformed structural fields.

`raw_text` is not a byte-exact source slice. In particular, recovery may retain
a partial typed word while separately reporting rejected source material.
Source-coordinate consumers must retain the original source and use its spans;
they must not index derived spelling with offsets into that source.

Rust callers use `Word::new(location, WordText)` for a nonempty plain-text model, then
explicit typed builders for markers. Nonempty construction alone is not full
CHAT admission. For external CHAT/ASR tokens, use `ChatParser::parse_word`
and handle rejection explicitly instead of falling back to unchecked construction.
There are no independent raw/cleaned constructor arguments and no `set_raw_text`.
`raw_text()` returns an owned string; use `WriteChat::write_chat` or
`Display` when streaming avoids an intermediate allocation. JSON serialization
streams that display projection directly. The cleaned-text cache is
invalidated by content mutation; no raw-text cache can become stale after
public marker mutation.

- **`cleaned_text`**: Concatenates spoken `Text` and `Phonetic` elements from
  `content`, including the text of each `shortening` item's body (an array
  of `text` and `linkage_marker` items), and writes each `linkage_marker` as
  `_`. Text inside CA segment-repetition delimiters
  (`↫ ... ↫`) is retained in the model but excluded from this projection.
  Excludes lengthening markers (`:`), stress markers, CA elements, overlap points,
  compound markers, and underline markers. Example: `sit(ting)` → `"sitting"`.

- **`untranscribed`**: Present only when `cleaned_text` is `"xxx"`, `"yyy"`, or `"www"`.

## Word Examples

### Simple Word

```text
dog
```
```json
{
  "type": "word",
  "raw_text": "dog",
  "cleaned_text": "dog",
  "content": [{ "type": "text", "content": "dog" }]
}
```

### Filler

```text
&-uh
```
```json
{
  "type": "word",
  "raw_text": "&-uh",
  "cleaned_text": "uh",
  "content": [{ "type": "text", "content": "uh" }],
  "category": "filler"
}
```

### Untranscribed

```text
xxx
```
```json
{
  "type": "word",
  "raw_text": "xxx",
  "cleaned_text": "xxx",
  "content": [{ "type": "text", "content": "xxx" }],
  "untranscribed": "unintelligible"
}
```

### Compound

```text
ice+cream
```
```json
{
  "type": "word",
  "raw_text": "ice+cream",
  "cleaned_text": "icecream",
  "content": [
    { "type": "text", "content": "ice" },
    { "type": "compound_marker", "content": {} },
    { "type": "text", "content": "cream" }
  ]
}
```

### Omission

```text
0she
```
```json
{
  "type": "word",
  "raw_text": "0she",
  "cleaned_text": "she",
  "content": [{ "type": "text", "content": "she" }],
  "category": "omission"
}
```

### Nonword

```text
&~baba
```
```json
{
  "type": "word",
  "raw_text": "&~baba",
  "cleaned_text": "baba",
  "content": [{ "type": "text", "content": "baba" }],
  "category": "nonword"
}
```

### Special Form

```text
doggy@c
```
```json
{
  "type": "word",
  "raw_text": "doggy@c",
  "cleaned_text": "doggy",
  "content": [{ "type": "text", "content": "doggy" }],
  "form_type": "c"
}
```

### Language-Switched

```text
maison@s:fra
```
```json
{
  "type": "word",
  "raw_text": "maison@s:fra",
  "cleaned_text": "maison",
  "content": [{ "type": "text", "content": "maison" }],
  "lang": { "type": "explicit", "code": "fra" }
}
```

The `lang` field has variants: `{"type": "shortcut"}` (bare `@s`),
`{"type": "explicit", "code": "fra"}` (`@s:fra`), and
`{"type": "multiple", "code": ["eng", "zho"]}` (`@s:eng+zho`).
The distinct `"ambiguous"` variant uses the same array shape for
`@s:eng&zho`; it does not mean the languages were mixed.

A multi-word switch is an ANNOTATION on the group, not a field on each word:
`<how to do it> [@s]` serializes as an annotation
`{"type": "code_switch", "kind": "shortcut"}`, and `[@s:hin]` as
`{"type": "code_switch", "kind": "explicit", "code": "hin"}`. The words inside
omit `lang` unless they carry a suffix of their own, so a consumer
reading only `lang` will under-report language switches. Rust consumers use
`ChatFile::analyze_languages()` for resolved word assignments and their actual
provenance. The analysis borrows the document and retains its completed results.

## Utterances

An utterance line contains:

```json
{
  "line_type": "utterance",
  "main": {
    "speaker": "CHI",
    "content": {
      "content": [ ... ],
      "ending": {
        "terminated": {
          "terminator": { "type": "period" },
          "postcodes": [ { "text": "bch" } ]
        }
      },
      "bullet": { "start_ms": 0, "end_ms": 3042 }
    }
  },
  "dependent_tiers": [ ... ],
  "alignments": { ... }
}
```

Key structural points:

- The utterance body is under `"main"`, not `"utterance"`.
- `content`, `ending`, and `bullet` are nested inside `main.content`.
- `ending` holds the terminator and the postcodes written after it, as
  `{"terminated": {"terminator": ..., "postcodes": [...]}}`. It is
  **omitted** when the tier has no terminator (possible only under
  `@Options: CA`); a postcode cannot appear without a terminator, so there
  is no separate `postcodes` key. `postcodes` is omitted when empty.
- `terminator` is an object with a `type` field (`"period"`, `"question"`,
  `"exclamation"`, etc.), not a bare string.
- `bullet` (utterance-level timing) is inside `main.content`, **omitted
  when absent** (not present as `null`).
- `dependent_tiers` and `alignments` are top-level siblings of `main`. Empty
  `dependent_tiers` and `alignments` are omitted when there is nothing
  to report.

### Completed language analysis

Language analysis is requested through `ChatFile::analyze_languages()` and
retained in `DocumentLanguages`. Transcript JSON contains the authored markers.
The runtime analysis owns completed baseline and word-resolution values outside
the mutable AST. The obsolete `utterance_language` and `language_metadata`
transcript fields were retired for 0.35.

`ResolvedUtteranceLanguages::metadata()` supplies a `LanguageMetadata` value.
An application serializing that explicit analysis value receives this shape.

```json
{
  "tier_language": "zho",
  "word_languages": [
    { "languages": { "Single": "zho" }, "source": "default" },
    { "languages": { "Single": "eng" }, "source": "word_shortcut" }
  ]
}
```

Resolution can complete with unresolved words. Read each assignment's language
state. The case-sensitive forms are `{"Single": "eng"}`,
`{"Multiple": ["eng", "zho"]}`, `{"Ambiguous": ["eng", "zho"]}` and
`"Unresolved"`.

Properties of computed metadata:

- **Every word at any depth**, including words inside quotations,
  phonological groups, sign groups and retraces. A retraced word was spoken
  and has a language, so it gets an entry.
- **The produced form only.** For `dog [: cat]` the entry describes `dog`,
  what the speaker actually said, not the correction.
- **`source` says which mark decided the language.** A span and a word suffix
  can resolve to the identical CODE, so a consumer asking "did the transcriber
  mark this word, or the stretch around it?" can only answer from this field.
  Precedence is innermost-first: the word's own mark beats an enclosing span,
  which beats the utterance. `LanguageSource` in the model API documents each
  provenance value.
- **Position is the array subscript**, and nothing else. There is no index
  field: read it with the equivalent of `enumerate()`. In particular this
  order is **not** an alignment index. The tier domains disagree about what
  they count (`%mor` excludes retraces, `%pho` counts them), so correlating
  with `%mor` or `%gra` positions must go through `alignments`, not through
  this order. There is no `word_index` field, because it would be derivable and misleading.

### Content Items

`main.content.content` is a heterogeneous array. Each item has a `type` discriminator:

| Type | Description |
|------|-------------|
| `"word"` | A word token (see Word Fields above) |
| `"event"` | Non-verbal action (`&=laughs`) |
| `"pause"` | Timed or untimed pause (`(.)`, `(0.5)`) |
| `"group"` | Bracketed group (`<word word>`) |
| `"separator"` | Tag markers, linkers, etc. |

## Dependent Tiers

When present, `dependent_tiers` is an **array** of tagged objects:

```json
"dependent_tiers": [
  {
    "type": "Mor",
    "data": {
      "tier_type": "Mor",
      "items": [
        {
          "main": { "pos": "pron", "lemma": "I" }
        },
        {
          "main": { "pos": "verb", "lemma": "want", "features": ["Fin", "Ind", "Pres"] }
        }
      ],
      "terminator": { "type": "period" }
    }
  },
  {
    "type": "Gra",
    "data": {
      "tier_type": "Gra",
      "relations": [
        { "index": 1, "head": 2, "relation": "NSUBJ" },
        { "index": 2, "head": 0, "relation": "ROOT" }
      ]
    }
  }
]
```

| `type` | Tier | Description |
|--------|------|-------------|
| `"Mor"` | `%mor` | Morphological analysis (POS tags, lemmas, features, clitics) |
| `"Gra"` | `%gra` | Grammatical relations (dependency arcs) |
| `"Pho"` | `%pho` | Phonological transcription |
| `"Sin"` | `%sin` | Gesture and sign annotation |
| `"Wor"` | `%wor` | Word-level timing (items with `inline_bullet`) |
| Other | `%xxx` | User-defined dependent tiers |

### %wor Tier

The `Wor` tier contains word items with timing:

```json
{
  "type": "Wor",
  "data": {
    "items": [
      {
        "kind": "word",
        "raw_text": "hello",
        "cleaned_text": "hello",
        "content": [{ "type": "text", "content": "hello" }],
        "inline_bullet": { "start_ms": 100, "end_ms": 300 }
      }
    ],
    "terminator": { "type": "period" }
  }
}
```

`WorItem` uses `"kind"` instead of the main-tier content discriminator
`"type"`. A `%wor` tier can also contain untimed separators, for example
`{"kind": "separator", "text": ","}`; not every item is a timed word.

## Alignment Data

When validation runs (the default), the `alignments` object contains:

- `units`: per-tier index arrays (for internal bookkeeping)
- Named tier pairs (e.g., `mor`, `gra`) with alignment mappings

```json
"alignments": {
  "units": {
    "main_mor": [{"index": 0}, {"index": 1}],
    "main_pho": [{"index": 0}, {"index": 1}],
    "main_sin": [{"index": 0}, {"index": 1}],
    "main_wor": [{"index": 0}, {"index": 1}],
    "mor": [{"index": 0}, {"index": 1}]
  },
  "mor": {
    "pairs": [
      { "source_index": 0, "target_index": 0 },
      { "source_index": 1, "target_index": 1 }
    ],
    "errors": []
  }
}
```

For `%mor`, each pair links positions in the main-tier alignable sequence
(`source_index`) and the MOR item sequence (`target_index`). These are not
raw content-array or language-metadata indices. Other tier pairs have their
own domains: `%gra` aligns MOR chunks to grammatical relations; `%wor`
uses `wor_timings`, a timing sidecar, rather than a structural alignment pair.
Placeholder pairs can have a null index on one side. `errors` contains any
alignment-level diagnostics (count mismatches, etc.) and is `[]` when
alignment validated cleanly.

## Headers

Headers use the `header` object with a `type` discriminator:

| Type | Header | Key Fields |
|------|--------|------------|
| `"utf8"` | `@UTF8` | none |
| `"begin"` | `@Begin` | none |
| `"end"` | `@End` | none |
| `"languages"` | `@Languages` | `codes` |
| `"participants"` | `@Participants` | `entries` (`speaker_code`, `details`) |
| `"id"` | `@ID` | `language`, `corpus`, `speaker`, `role`, `age`, `sex`, ... |
| `"media"` | `@Media` | `filename`, `media_type`, `status` |
| `"comment"` | `@Comment` | `content` (`CommentContent`: the `BulletContent` object, never blank) |
| `"date"` | `@Date` | `date` |
| `"options"` | `@Options` | `options` (array of option strings, at least one) |
| `"empty_content"` | any colon-bearing header written with nothing after its colon | `header` (the header kind), plus `participant` for `birth`, `birthplace` and `l1_of` |
| `"unknown"` | a header line that could not be read in full, or a header name Chatter does not support | `text` (the line as written), `parse_reason`, `suggested_fix` |

See the [JSON Schema](json-schema.md) for the complete list of header types and fields.

An empty header is one object whatever the header, for example
`{"type":"empty_content","header":"date"}` or
`{"type":"empty_content","header":"birth","participant":"CHI"}`. Validation
always refuses it (E553). Deserialization refuses a qualified kind without its
participant and a participant on a plain kind. Header payload strings are
never blank: every header-content string, `date`, the `@Time Duration` and
`@Time Start` values, the closed vocabularies (`@Number`,
`@Recording Quality`, `@Transcription`, the `@Media` type and status, each
`@Options` flag) and the `@L1 of` language are refused when empty or only
whitespace, and their schemas say `minLength: 1`. A `@Comment` whose
`BulletContent` writes nothing but whitespace and continuations is refused
too. To express a header with no content, use `empty_content`; to express no
header, omit it.

Participant declarations keep the observed name and role inside `details`:

```json
{
  "speaker_code": "CHI",
  "details": { "state": "complete", "role": "Child" }
}
```

The `"complete"` state may also include a `name`. A declaration containing only
a speaker code has `"details": {"state": "missing_role"}`; it does not acquire
a role from an `@ID` header or a default value. This is a recovery state, not a
valid declaration. Matching ID metadata remains in a separate `"id"` header.
Rust callers can obtain a borrowed `ParticipantView` from current headers or
explicitly create an owned `Participant` snapshot; neither is a top-level
field of transcript JSON. Deserialization and schema shape checks do not
replace transcript validation.

## Timing

Utterance-level timing appears in `main.content.bullet`:

```json
"bullet": {
  "start_ms": 1234,
  "end_ms": 5678
}
```

Word-level timing (from %wor tier) appears in `inline_bullet` on individual
words within the `Wor` dependent tier.
