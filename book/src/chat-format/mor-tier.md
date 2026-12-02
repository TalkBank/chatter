# The %mor Tier: Morphological Analysis

**Status:** Reference
**Last updated:** {{git-dates:page}}

The `%mor` tier records morphological analysis. Chatter parses, represents,
validates and serializes that analysis; it does not itself infer the correct
analysis from speech. A successful parse or alignment check does not certify
linguistic accuracy.

## Format Overview

```text
*CHI:	I want cookies .
%mor:	pron|I-Prs-Nom-S1 verb|want-Fin-Ind-Pres-S1 noun|cookie-Plur .
```

A morphological word has the shape `POS|lemma[-Feature]*`:

- `POS` is a category string, such as `noun`, `verb` or `pron`.
- `|` separates the category from the lemma.
- The lemma is the lexical payload.
- Each `-` introduces a feature, such as `Plur` or `Number=Plur`.

Items are space-separated. A MOR item contains a main morphological word and
zero or more post-clitics. The tier ends with a typed terminator.

## The UD MOR Format

UD-style annotation often uses lowercase category names and flat feature
values, as in the example above. This is not a claim that Chatter's model is
a complete Universal Dependencies interchange format.

The parser also accepts colon-refined categories such as `pro:sub` and
`v:aux`. `PosCategory` retains the entire tag; `category()` returns its
head and `subcategories()` iterates the refinements. Do not discard those
refinements merely because a particular producer emits flat UPOS-like tags.

### What a part of speech may hold

A part of speech is ASCII letters and digits in nonempty parts joined by
single colons: `noun`, `n:prop`, `pro:poss:det`,
`L2`, `NOUN`. Every part of speech in the CHAT manual, the CLAN MOR codes and
the UD names is of that form. The symbol registry states it as a positive
class (`mor_pos_part_symbols`, the 62 ASCII letters and digits, and
`mor_pos_separator_symbols`, the colon, in `spec/symbols/`), not as a list of
forbidden characters, so anything else is refused: `_`, `*`, `'`, `/`, `^`,
`;`, `,`, any whitespace or control character, a non-ASCII letter (`nóun`),
an emoji.

The grammar's `mor_pos` and the re2c lexer's `mor_pos_char` read the letters,
digits and the colon; `PosCategory::new` admits the same characters (the
generated `is_mor_pos_part_byte`) and also requires a nonempty part on each
side of every colon, which no character class states. So a part of speech a
parser lexes can be refused only by the colon rule: `n:`, `n::x` and `:n`
are the transcript's unreadable item (E702 on both parsers; CHECK's errors
65 and 11), and `subcategories()` never yields an empty part. Any other
refusal of a lexed part of speech would be the lexer and the model
disagreeing, reported as a parser fault (E342). A character outside the class
stops the lexer, and both parsers report the item as unreadable (E702)
through the model's one constructor for an item no parser could lex
(`unlexed_mor_item`), at the same span and quoting the same text: the whole
whitespace-delimited item. Tree-sitter widens its recovery ERROR inside the
tier to the item holding it; re2c reads its body as runs between whitespace
and names a run whose tokens are not an item's. The same holds for the other
items that do not lex (no pipe, a second pipe, an empty part of speech such
as `|we`, a comma lemma, a clitic joiner with nothing after it). re2c reads
every item of a line once, reports each fault in it, and reports the line's
own E316 only for its structure: no terminator, a terminator glued to the
last item, or anything after the terminator.

CLAN CHECK rejects some of these (the semicolon, its errors 80 and 140; the
empty colon parts) and accepts the rest (`n_x`, `n*x`, `n'x`, `n/x`, `n^x`,
`nóun`, a no-break space); Chatter is stricter there.

JSON imports go through the same `PosCategory::new`, and the JSON Schema
carries the same rule as a pattern, so an imported model cannot hold an
ill-formed part of speech either. A producer that writes a fixed set of tags
can check them when it is compiled instead: `pos_category!("noun")` builds a
`PosCategoryLiteral` in a `const` item from the same check, a refused literal
does not compile, and `PosCategory::from` converts it without a refusal path.
The check is a byte test, since the class is ASCII.

### Multi-Word Tokens (Clitics)

```text
*CHI:	it's red .
%mor:	pron|it~aux|be-Fin-Ind-Pres-S3 adj|red .
```

Here the first MOR item has two morphological words: its main word and one
post-clitic separated by `~`. It still occupies one main-to-MOR item slot,
but contributes two MOR chunks for `%gra`.

### Terminator

`MorTier` requires a `Terminator`; its constructors cannot represent an
absent MOR terminator. Missing terminators in raw input are rejected during
parsing (E305), not filled in by the model. Terminator value agreement with
the main tier is checked separately from item counts (E716).

Because `%mor` carries the utterance's terminator as its last item, `%mor`
and `%gra` exist only for an utterance whose main tier has a terminator. A
CA utterance written without one (`@Options: CA`) carries neither tier, in
any form: one validation edge in the utterance's dependent-tier inventory
reads the main tier's terminator once and reports E707 on the first `%mor`
or `%gra` tier of an unterminated utterance, whether that `%mor` invents a
period, honestly has none, or is absent beside a lone `%gra`. CLAN CHECK
rejects the invented period (its error 140) but accepts the honest form
under its CA waiver of delimiters; Chatter is stricter there, recorded in the
CHECK parity manifest.

The terminator contributes one chunk to `%gra`. Thus the example above has
two MOR items and four chunks: `pron|it`, the auxiliary post-clitic,
`adj|red`, and the period.

## Feature Values and Keys

A feature is written in one of two shapes, and the model has a type for
each: a `FlatFeature` is a bare value (`Plur`, `S1`, `Int,Rel`), and a
`KeyedFeature` is a key and a value (`Number=Plur`) whose value is a
nonempty list of letter runs joined by single commas (`Int,Rel`); a letter
is Unicode Alphabetic and may carry combining marks. `MorFeature` is either
one, read from its written text in one pass by `MorFeature::from_written`,
where the first `=` ends the key:

| Written feature | Shape | Key | Value |
| --- | --- | --- | --- |
| `Plur` | flat | | `Plur` |
| `S1` | flat | | `S1` |
| `Number=Plur` | keyed | `Number` | `Plur` |
| `PronType=Int,Rel` | keyed | `PronType` | `Int,Rel` |

Every constructor is fallible. `FlatFeature::new` refuses with
`FlatFeatureRefusal` (empty, a `%mor` delimiter or whitespace, an equals
sign, a comma without a part on each side); `KeyedFeature::new` refuses with
`KeyedFeatureRefusal` (an empty or reserved key, an equals sign in the key,
an empty value, a value character that is not a letter, a comma without a
part on each side); `from_written` refuses with `MorFeatureRefusal`, the
union of the two. In a lemma too, a comma separates two nonempty parts
(`MorStem` refuses `a,,b` and `a,`). None consults a UD feature inventory.

A word holds its features as `MorFeatures`: the flat ones in order, then at
most one keyed feature, last (`-Plur-Number=Sing`). The keyed feature has
its own slot, so a keyed feature before another (`-Mood=Ind-Polarity=Pos`,
`-Number=Sing-Plur`) has no representation. `MorFeatures::new` builds a list
from parts and cannot fail; `MorFeatures::from_written` reads the written
sequence and refuses with `MorFeaturesRefusal`. Both parsers and JSON import
go through `from_written`, and both parsers report a refusal as an
unreadable item (E702), the rule CLAN CHECK enforces as its error 65.

Commas remain part of the value string; Chatter does not turn `Int,Rel`
into a set of two semantic values. Likewise, it does not reconstruct missing
feature keys or interpret a producer's composite code such as `S3`.
A consumer needs the producer's convention for those interpretations.

Accepting keyed features syntactically does not prove that changing a
producer from flat to keyed features is compatible with every consumer.

## Compound Lemma Boundaries

The lemma is stored as an opaque `MorStem`. The current grammar permits
characters such as `=`, `!`, `_`, and `#` in interior positions,
with stricter restrictions on the first character. Structural delimiters
such as `|`, `-`, `~`, `+`, whitespace, period and question mark
still constrain tokenization; arbitrary Unicode text is not automatically
a valid MOR lemma.

Chatter does not give an interior `=` a separate translation-gloss field.
For example, a retained `perro=dog` lemma is one string, not a typed pair of
lemma and translation. Nor does the model interpret an interior marker as a
language-specific compound boundary.

A downstream generator may normalize or remove characters before Chatter
sees them. That is a separate transformation contract: inspect its exact
implementation and output rather than attributing that behavior to this
parser. Parsing cannot recover information already removed by a producer.

## Data Model

Use the public types and accessors rather than copying their declarations:

| Type | Responsibility |
| --- | --- |
| `MorTier` | Tier kind, item collection, required terminator and source span |
| `Mor` | Main morphological word and ordered post-clitics |
| `MorWord` | Category, lemma and ordered features |
| `MorFeatures` | Flat features in order, then at most one keyed feature |
| `FlatFeature` / `KeyedFeature` | One feature of each written shape |
| `PosCategory` / `MorStem` | Interned, validated string values: `new` returns a `Result` |

`MorTier::items()` exposes item order; `items_mut()` exposes the existing
items as a mutable slice. `chunks()` exposes main words, post-clitics and the
terminator in their serialized order. `count_chunks()` includes all of them.
Use the chunk projection for GRA consumers rather than counting only items.

The model's ability to hold a value is not proof that it is syntactically
valid CHAT or a linguistically valid analysis. See the
[validation architecture](../architecture/errors-and-validation/validation.md) for admission boundaries.

## Grammar and Parser

The grammar owner is `grammar/grammar.js`, particularly `mor_content`,
`mor_word`, `mor_pos`, `mor_lemma` and `mor_feature_value`. The
Tree-sitter consumer lives under
`crates/talkbank-parser/src/parser/tier_parsers/mor/`; the model lives under
`crates/talkbank-model/src/model/dependent_tier/mor/`.

The grammar recognizes features as surface strings. The model splits keyed
features; this does not validate their UD meaning. Recovery diagnostics must
be considered separately from any model produced by a parser.

Reference fixtures, spec examples and focused parser/model tests provide
different correctness evidence. Merely accepting a legacy-looking string
does not establish full support for a historical MOR dialect, its semantic
structure, or every downstream analysis.

## Validation

- **E702:** an unreadable item, which includes a feature list the model
  refuses (a keyed value that is not letters and commas, an empty value, a
  feature after a keyed one, a comma without a part on each side), a
  lemma that starts with a comma or has one without a part after it, and a
  part of speech holding a character it cannot (`;`, `,`, whitespace). This is
  not a UD vocabulary check. An empty part of speech (`|we`) is E702 too, on
  both parsers (E760, its former re2c-only name, is retired).
- **E705 / E706:** too few / too many MOR items for the main-tier MOR
  projection. That projection is not the raw content array: retraces,
  replacements and tag markers need the documented domain rules.
- **E707:** `%mor` or `%gra` on an utterance whose main tier has no
  terminator (a CA utterance), whatever the tier holds.
- **E716:** mismatched terminator values.
- **E720:** MOR chunk count differs from GRA relation count, including the
  MOR terminator and post-clitics.

See [dependent tiers](dependent-tiers.md) for tier domains and GRA checks, and
the [validation error guide](../chatter/user-guide/validation-errors.md) for diagnostic lookup.

## JSON Serialization

Features serialize as strings whether flat or keyed. The terminator is an
object, not a punctuation string. This selected-field example illustrates one
MOR item; it is not a complete transcript:

```json
{
  "tier_type": "Mor",
  "items": [
    {
      "main": {
        "pos": "noun",
        "lemma": "cookie",
        "features": ["Plur"]
      }
    }
  ],
  "terminator": { "type": "period" }
}
```

Use the revision-matched generated schema for complete shapes and the
[JSON integration guide](../chatter/integrating/json-schema.md) for validation
and import boundaries. Preserving surface strings does not promise lossless
conversion of arbitrary UD or traditional MOR analyses.
