# Grammar

**Status:** Current
**Last updated:** {{git-dates:page}}

The CHAT grammar is defined in `grammar/grammar.js` using the Tree-sitter
parser generator. It recognizes document and fragment syntax with error
recovery. Recognition is not proof of complete CHAT support or semantic validity.

## Design Principles

### Explicit Whitespace

Unlike most tree-sitter grammars, CHAT does not use `extras` for whitespace. All whitespace is grammar-visible because CHAT's structure is whitespace-sensitive:

- Tab separates tier prefix from content
- Newline ends tiers
- Line continuation uses tab-at-start-of-line
- Space separates words and annotations

### Deterministic child positions

Tree-sitter resolves source tokens with its LR parser. The generated typed
traversal consumes the resulting CST child kinds. A deterministic child body
lets each next kind select one grammar position without inspecting later
children. Native parse success and CHAT model validity remain separate
obligations.

Repeated separators and trailing padding need distinct roles. Three named
aliases retain Tree-sitter's completed positional choice while using the same
`whitespaces` token expression.

| CST kind | Position |
| --- | --- |
| `participant_word_separator` | Before a participant name or role word |
| `mor_item_separator` | Before an additional MOR item |
| `mor_terminator_separator` | Before the optional final MOR terminator |

Trailing padding keeps `whitespaces`. These aliases add no wrapper node and
change no source token pattern, repetition or optionality. Erasing the alias
annotations recovers the original rule expressions exactly. Consumers
retain the generated role-specific types through source and range admission.

For each optional `@ID` field, leading padding precedes an optional sequence
containing the concrete field and its trailing padding. An empty field has
one padding position. A present field occurs at most once. The generated
carrier therefore owns an `Option` of that sequence, eliminating repeated
field searches and the widened whitespace-or-field vectors.

Writing `W` for the existing whitespace token and `F` for a field, the source
factorization is `W? F? W?` to `W? (F W?)?`. The token is a repetition of one
or more whitespace units, so concatenating two `W` spellings still belongs
to `W`. This establishes the same source language, including continuation
whitespace. Field token patterns and required pipe positions stay intact.
Native recovery choices still require review against real parser observations.

```mermaid
flowchart TD
    source["CHAT source bytes"] --> native["Native Tree-sitter parse"]
    native --> roles["Separator role aliases<br/>participant, MOR, ending"]
    native --> id["ID field sequence<br/>leading padding? + (field + trailing padding?)?"]
    roles --> typed["Exact generated child carriers"]
    id --> typed
    typed --> ranged["Consume source-range admission"]
    ranged --> present["Readable typed fields<br/>Model lowering and name review"]
    ranged --> recovery["Retained ERROR, MISSING or displaced evidence<br/>Report or reject at its owning boundary"]
```

Authored CST expectations name the separator roles explicitly. Source/model,
diagnostic and writer comparisons check the native integration. The grammar
contract and traversal must also agree on the exact child language. A widened
repeat can hide ambiguity while admitting duplicate fields, so a deterministic
traversal alone is insufficient. Regenerate both producers through the
[grammar workflow](../contributing/grammar-workflow.md) and review their exact
contract together.

### Two-Level Structure

The grammar has two structural levels:

1. **Document level**: headers, utterances, `@Begin`/`@End`
2. **Tier level**: main tier content, dependent tier content (each with distinct rules)

### Opaque Lemmas

In the `%mor` tier rules, lemmas are constrained lexical strings retained as
opaque model values. Neither the grammar nor the model decomposes them into
typed compound boundaries or translation glosses. POS, lemma and feature
boundaries are separate syntax. See [MOR](../chat-format/mor-tier.md).

## Key Grammar Rules

### Document Structure

```text
source_file → full_document | utterance | main_tier | dependent_tier | header | pre_begin_header | standalone_word
full_document → utf8_header?, pre_begin_header*, begin_header, line*, end_header
line → header | utterance
utterance → main_tier, dependent_tiers...
```

These are schematic summaries, not a second grammar. The actual root is
`source_file`. Missing required headers may be represented through recovery
and diagnosed later; this does not make their absence valid.

### Main Tier

```text
main_tier → star, speaker, colon, tab, tier_body
tier_body → contents, utterance_end
contents → every main-tier item, in written order: content items, separators,
           overlap points, annotations, replacements, terminators, postcodes
utterance_end → newline
```

The grammar does not attach an annotation to its host or order the ending;
the typed pass in the Rust lowering does (`main_tier/content/attach.rs`; see
[parsing](../architecture/parsing.md)). A clean tree is therefore not a
validity claim.

### MOR Tier (UD-style)

```text
mor_contents → (mor_content, (mor_item_separator, mor_content)*, (mor_terminator_separator, terminator)?) | terminator
               followed by optional trailing whitespace
mor_content → mor_word, mor_post_clitic*
mor_word → mor_pos, pipe, mor_lemma, mor_feature*
mor_post_clitic → tilde, mor_word
mor_feature → hyphen, mor_feature_value
```

POS tags may contain colon-separated refinements such as `pro:sub`. Lemmas
remain opaque strings. Features are hyphen-separated values that may contain
`=` for key/value pairs and `,` within a multi-value spelling; the model does
not infer a UD feature set from the latter.

## Grammar Change Workflow

`parser.c` is generated from `grammar.js`, never edit it directly.

Use `just regen` for the consolidated generation batch, review generated
changes and diagnostic observations, then run affected grammar/parser/model
contracts. The [Grammar Workflow](../contributing/grammar-workflow.md) owns the
details, including the pinned external traversal generator and its current
public-bootstrap limitations. A finite reference sweep is not completeness
evidence; do not copy old test or corpus counts into acceptance criteria.

## Conflict Resolution

The grammar uses lexical/syntactic precedence and explicit conflicts. Inspect
the owning rule rather than relying on copied numeric precedence values.
A change can alter which token the compiled lexer selects, especially for a
strict prefix versus a longer malformed value. See
[token governance](grammar-governance.md#date-and-time-token-selection).

## Generated Artifacts

Running `just grammar-gen` produces, through the pinned upstream Tree-sitter
release:
- `src/parser.c`: the C parser
- `src/grammar.json`: the grammar as Tree-sitter reads it
- `src/node-types.json`: node type metadata

The typed traversal generator reads the last two.

`crates/talkbank-parser/src/node_types.rs` is GENERATED from
`src/node-types.json`, by
`scripts/generate-node-types.js`, which also reads `scripts/node-type-docs.json`
for the per-constant doc comments:

```sh
just node-types-check   # generate to staging and compare; do not rewrite the tracked file
```

The doc file is the hand-written half and the only part a human edits; the kind
list comes from the grammar. Both are gated, because both have drifted: the
script was left behind in the repository chatter was extracted from, so for
three months `node_types.rs` carried a "DO NOT EDIT, auto-generated by
scripts/generate-node-types.js" banner naming a script this repo did not have,
and it drifted to 8 missing kinds and 6 constants for kinds the grammar no
longer had.

The description catalog covers the current named kinds, including Phon tier
prefixes and envelopes, fragment/document roots and explicit recovery tokens.
An envelope description does not certify its payload: shared-model Phon
admission still checks the body. Retire descriptions when their grammar kinds
are removed; do not preserve obsolete names as aliases. The checker rejects
stale entries and reports missing descriptions, whose generated name-only
placeholder supplies no explanation. Keep the grammar's named-kind set and
this prose catalog synchronized through their existing owners.

The two inputs have distinct owners: generated syntax supplies the named-kind
set, and authored prose explains each kind. Both reach the generator and the
existing catalog-currency check:

```mermaid
flowchart TB
    kinds["grammar/src/node-types.json"] --> generate["generate-node-types.js"]
    prose["node-type-docs.json"] --> generate
    generate --> output["node_types.rs: constants and docs"]
    kinds --> check["check-node-type-docs.js"]
    prose --> check
```
