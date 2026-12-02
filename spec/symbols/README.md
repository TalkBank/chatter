# Symbol Registry

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/symbols/README.md)

`symbol_registry.json` is the single owner of what each CHAT symbol MEANS and
how it parses. Everything downstream is generated from it.

## Two kinds of entry, deliberately different shapes

- **`symbols` are ENTITIES.** Each carries an identity (`codepoint`), a name
  (`id`), a `gloss`, a `parse_role`, a `notation_family` and a runnable
  `example`, and each maps 1:1 to a Rust enum variant.
- **`character_classes` are SETS.** Bags of characters with no individual
  identity, used to build the grammar's word and event regexes.

The `paired_stretch_symbols` and `word_attached_symbols` arrays the grammar and
the model consume are **derived** from `parse_role` and appear nowhere in the
file. They are named for the role they are derived FROM: until 2026-08-25 they
were `ca_delimiter_symbols` and `ca_element_symbols`, which named provenance on
a value holding a parse role.

**`parse_role` is not provenance.** It says what the grammar does with a symbol;
`notation_family` says where the symbol comes from. Two of the 25 are disfluency
marks rather than Conversation Analysis notation, and CLAN names them
`NOTCA_CROSSED_EQUAL` and `NOTCA_LEFT_ARROW_CIRCLE`. Never read provenance off
the name of a `ca_*` array.

Most classes say which characters a word or event segment may not contain.
`word_segment_forbidden_start_extra_symbols` adds what only a segment's
FIRST character may not be (`0`, the omission prefix): grammar.js
(`WORD_SEGMENT_FIRST_RE`), lexer.re (`ws_first`) and the model
(`is_word_segment_start_char`, applied by word text admission, and
`WORD_SEGMENT_FORBIDDEN_START_PATTERN` in the JSON Schema) all read it.
`compound_part_forbidden_alone_symbols` says which may not make up a whole
compound part by themselves (`/`, since `+/.` and its kin are terminators);
grammar.js (`COMPOUND_PART_TEXT_RE`) and lexer.re (`w_plus_text`) both
build the text after a compound `+` from it.
`pho_word_forbidden_symbols` is every character a `%pho` or `%mod` word
cannot hold; grammar.js (`pho_word`), lexer.re (`pho_word_char`) and the
model (`is_pho_word_forbidden`, read by `PhoWordForbidden::of`) are all
generated from it.
The `%mor` lemma's two classes are `mor_lemma_forbidden_rest_symbols` (the
`%mor` delimiters, whitespace of every kind, NUL and the other C0 controls)
and `mor_lemma_forbidden_start_extra_symbols` (the CHAT markers a lemma may
hold only after its first character). Their union is **composed** in
`registry.js` as `mor_lemma_forbidden_first_symbols`. grammar.js
(`mor_lemma`, `mor_feature_value`), lexer.re (`mor_lemma_first`,
`mor_lemma_rest`) and the model (`is_mor_lemma_first_char`,
`is_mor_lemma_rest_char`, read by `MorStem::new` and the feature types) read
those two sets, and the generator emits `MOR_STEM_PATTERN` for the JSON
Schema from them.
A part of speech is a **positive** class:
`mor_pos_part_symbols` (the ASCII letters and digits) and
`mor_pos_separator_symbols` (the colon). `registry.js` refuses a non-ASCII
member or a second separator, and composes their union as `mor_pos_symbols`
for grammar.js (`mor_pos`) and lexer.re (`mor_pos_char`). The model reads the
parts as a byte test (`is_mor_pos_part_byte`) with `MOR_POS_SEPARATOR`, and
the JSON Schema gets `MOR_POS_PATTERN`.
Every composed union fails to load if two of its parts share a character, and
no generator recomposes one inline.

## Where the checking lives

`registry.js` is the one reader, and it validates on load: required fields,
snake_case unique ids, well-formed unique codepoints, `parse_role` and
`notation_family` from their closed sets, every example containing its own
symbol, and single-scalar non-duplicate character classes. A malformed registry
therefore cannot reach a generator whether or not anyone runs a script.

`validate_symbol_registry.js` is a **report**, not a gate:

```bash
node spec/symbols/validate_symbol_registry.js
```

Two things this README claimed until 2026-08-20 and that were never or are no
longer true: lexicographic ordering is **not** enforced in any category (and the
architecture page explains why forcing it buys nothing), and the CA
delimiter/element disjointness check is **gone**, because both sets derive from
one `parse_role` field and a symbol in both is unrepresentable.

## Generated output

- `grammar/src/generated_symbol_sets.js`
- `crates/talkbank-model/src/generated/symbol_sets.rs`
- `spec/tools/src/generated/symbol_sets.rs`
- `crates/talkbank-model/src/generated/ca_symbols.rs`
- `book/src/chat-format/generated/ca-symbols.md`

Every symbol's `example` is additionally parsed and validated by
`crates/talkbank-parser/tests/integration/symbol_registry_examples.rs`, so a
documented usage that stops being valid CHAT fails the build.

## Regeneration

Tier identities have separate owners in this directory:

- `phon_tier_labels.json` owns the four canonical Phon companion labels. Its
  generator emits the grammar prefixes and `PhonTierKind`.
- `dependent_tier_labels.json` owns the other supported standard labels.
  `generate_dependent_tier_labels.js` combines these disjoint populations into
  `StandardDependentTierKind`, shared by model keys and custom-label warnings.

The standard-label shadow lookup is diagnostic only. An x-prefixed custom label
keeps its exact spelling and opaque payload; recognition never dispatches it
to a standard tier parser. Label admission records the meaning once, including
on JSON import, and shared validation consumes it for W111.

```bash
just symbols-gen
```

Each generator finishes rendering and checks its destinations before it
writes. Changed files are synchronized to temporary siblings and installed
atomically. Resolve any reported path or write error and rerun the command.

Do not edit generated files manually. The drift gate
(`generated_symbol_sets_are_current`) runs every generator in `--check` mode.
It compares the same rendered bytes and reports stale paths without writing.
