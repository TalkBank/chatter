# JSON Schema

**Status:** Current
**Last modified:** {{git-dates:page}}

This repository generates JSON Schema from Rust-owned types with
[schemars](https://docs.rs/schemars) for the transcript model that
`chatter convert to-json` writes. Model JSON describes valid transcripts only,
so the schema is generated from `ValidChatFile`, the validity proof: its shape
uses the authored `ChatFile` model and its derived output fields. It omits
recovery-only variants. The Rust envelope shared by import and export permits
one top-level field, `lines`. Schema validation likewise rejects extra
root fields.

```mermaid
flowchart LR
    json["External JSON"] --> root{"Closed document envelope"}
    root -->|Extra or missing field| refusal["Malformed input"]
    root -->|Lines| construction["Admit and validate model"]
    construction --> proof["ValidChatFile"]
    proof --> export["Stream lines through the same envelope"]
    export --> schema["Generate JSON Schema from the export type"]
```

Keeping that schema generated from the Rust source of truth lets cross-language
integrations consume the revision's model contract without re-deriving the
shapes by hand. Pin the schema and producer revision together; the identifier
alone is not a compatibility or deployment guarantee.

## Available schemas

| Schema | Canonical URL | Repository | Generator |
|----------|------------|------------|------------|
| Valid transcript model (`ValidChatFile`) | `https://talkbank.org/schemas/v0.3/chat-file.json` | `schema/chat-file.schema.json` | `just schema-gen` |

The generated schema declares both `$schema` (JSON Schema 2020-12) and `$id`
(the canonical URL above). Use the checked-in artifact from the producer's
revision for reproducible validation. Its `$id` does not prove that a hosted
copy has been updated to that revision. There is no `/latest/` alias in the
generated artifacts.

## Transcript schema: valid transcripts

`chatter convert to-json` converts CHAT transcripts into a structured JSON form backed
by the same `ChatFile` model used by the parser, validator, and serializer, and
writes it only for a transcript that validated.

### What changed in `v0.2`

`v0.1` was generated from `ChatFile` and described recovered models too.
`v0.2` is generated from `ValidChatFile` and omits the states validation
always refuses, so a document that uses one does not conform:

- headers that did not parse (`UnparsedLanguages`, `UnparsedParticipants`,
  `UnparsedID`) and headers written empty (`EmptyContent`);
- dependent tiers that did not parse (`UnparsedMor`, `UnparsedGra`,
  `UnparsedPho`, `UnparsedMod`, `UnparsedSin`, `UnparsedWor`,
  `UnparsedPhoaln`, `UnparsedModsyl`, `UnparsedPhosyl`, `UnparsedPhoint`) and
  `UnreadableText`;
- rejected media bullets (the `unparsed` form of a bullet, and
  `UnparsedBullet` in bullet-bearing tiers);
- orphan annotations, in utterance content and inside groups.

Every file the schema describes has its `alignments` computed: validation
always runs the alignment phase first.

### What changed in `v0.3`

A main tier's ending is one `ending` value instead of the separate
`terminator` and `postcodes` fields. Chatter writes it as
`{"terminated": {"terminator": ..., "postcodes": [...]}}` and omits it when
nothing terminated the tier; on reading, an absent `ending` and the string
`"unterminated"` both mean no terminator. A postcode is
defined as following the terminator, so the schema describes no postcode
without one. `TierContent` is closed (`additionalProperties: false`): a
document that still carries the `terminator` or `postcodes` keys does not
conform, rather than being read as an unterminated tier.

### How `chatter convert to-json` uses it

`chatter convert to-json` serializes valid files only. Each transcript is
parsed, aligned and validated under every rule, under the name its path gives,
so filename-dependent rules such as E531 (`@Media` name mismatch) run for
single files and directory conversions alike. There are no flags that skip
any of this. A file that is not valid writes no JSON; its diagnostics record
goes to standard output instead (see [JSON output](json-output.md)). A
directory run converts every valid sibling and exits unsuccessfully if any
file was refused.

The emitted JSON is not checked against the schema at run time: the writer
serializes a validated model, and the workspace tests check that every
reference transcript's JSON conforms to the schema, which is where a drift
between the model and the schema is caught.

Library callers use `talkbank_transform::chat_to_json(content, name,
layout)` with a `TranscriptName` and `JsonLayout::{Pretty, Compact}`. It
returns the JSON of a valid transcript or a `JsonRefusal` carrying every
diagnostic reported for it.

Each utterance also has a derived `language_analysis` object. Its
`word_languages` array follows canonical main-tier word traversal order,
including nested words. Each entry carries the resolved language value and its
source. The optional `tier_language` is the utterance baseline when the
authored declaration or tier precode establishes one. The main-tier markers
also remain in the authored model.

`chatter convert from-json` reads JSON back as a valid transcript and writes
it as CHAT. A document that describes a file with parse errors (it holds an
unparsed header or structured tier, or an `UnreadableText` marker) is refused,
naming the first such line. Any other document is validated under every rule
with tier alignment, under the name of the file it becomes; an invalid one
writes no CHAT and its diagnostics record goes to standard output. The
derived `alignments` and `language_analysis` fields have no admission
authority. The tiers establish alignment, and authored language data
supplies the next export's assignments. Library callers import through
`ValidChatFile::from_json(text, name)`.

### Roundtrip expectations

The CHAT-to-JSON-to-CHAT pipeline is intended to preserve the `ChatFile` model:

```bash
chatter convert to-json input.cha -o intermediate.json
chatter convert from-json intermediate.json -o output.cha
diff input.cha output.cha
```

Both directions go through the same typed model. When changing the parser,
serializer, or schema generation, confirm roundtrip behavior with the existing
roundtrip test suites rather than assuming byte-for-byte identity.

### Using the schema externally

#### Validate JSON in Python

```python
import json
import jsonschema

# Run from a checkout matching the producer revision.
with open("schema/chat-file.schema.json") as f:
    schema = json.load(f)

with open("transcript.json") as f:
    data = json.load(f)

jsonschema.validate(data, schema)
```

#### IDE autocompletion

Associate transcript JSON files with that same local schema in your editor's
JSON settings. A schema association supplies completion and shape diagnostics;
it does not run Chatter's cross-header, language, timing, or alignment rules.

#### Generate types from the schema

Tools like [quicktype](https://quicktype.io),
[json-schema-to-typescript](https://github.com/bcherny/json-schema-to-typescript),
and [datamodel-code-generator](https://github.com/koxudaxi/datamodel-code-generator)
can generate typed structs or classes from the schema for TypeScript, Python,
Go, and other languages.

## Regenerating the schema

After changing transcript-model types in `talkbank-model`:

```bash
cd chatter
just schema-gen
```

This writes the checked-in schema artifact in `schema/`. CI already checks that
generated artifacts stay in sync.

## Code references

- `schema/chat-file.schema.json`: generated schema
- `crates/talkbank-transform/src/json.rs`: schema loading and validation
- `crates/talkbank-model/src/model/`: Rust data model
- `crates/talkbank-transform/tests/integration/generate_schema/`: shared schema generation helpers

Schema generation is an explicit operation: `just schema-gen` selects the
ignored generator, and `just regen` includes it. Ordinary tests only check
currency, so they do not rewrite the schema while checking the version embedded
at compile time. Identical output preserves the file's modification time to
avoid invalidating builds that embed it. A currency mismatch reports the repair
command without dumping the entire schema into the test log.

The generator preserves schemars' Draft 2020-12 structure. In this dialect,
[`$ref` permits sibling keywords](https://json-schema.org/draft/2020-12/json-schema-core#section-8.2.3.1),
including the tag constraints for internally tagged enums. No `allOf` rewrite
is required: a rewrite that recursed through the schema would also traverse
literal `const` values and could change their meaning, so the generator
leaves the structure as emitted. The generated schema regression verifies
both the tag and the referenced payload constraints.
