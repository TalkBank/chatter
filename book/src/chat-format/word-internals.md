# The CHAT Word

**Status:** Current
**Last modified:** {{git-dates:page}}

"Word" is the most complex and most misunderstood concept in CHAT. This
chapter documents what a word actually is, how the grammar parses it, and
how the Rust model represents it. If you maintain this codebase, you will
encounter word-level bugs. This chapter exists so you can understand them.

## Whitespace and structured content

Whitespace is explicit in the grammar and usually separates main-tier content
items. It is not a universal tokenizer: a contiguous sequence can contain
several grammar tokens, and annotations or groups have their own structure.
Do not derive CHAT words by splitting text on whitespace.

```text
*CHI:   hello world .
        ^^^^^              word: "hello"
              ^^^^^        word: "world"
```

The grammar uses `extras: $ => []` -- no implicit whitespace. Whitespace
nodes (`whitespaces`, `space`) are explicit in the CST. Tree-sitter does
not skip whitespace between tokens. This is the foundation of every
tokenization decision in the grammar.

Adjacency matters, but it works together with the grammar's alternatives and
precedence rules. A recognized structure can still require a validation error.

## Word Structure

A word in the grammar is `standalone_word` -- a sequence of an optional
prefix, a required body, optional suffixes, and an optional POS tag.

The following diagram is an orientation to the structure, not an exhaustive
grammar or a claim that its children may appear in any order.

```mermaid
flowchart TD
    sw["standalone_word<br/>(grammar.js, prec.right 6)"]

    zero["zero<br/>'0' -- omission prefix"]
    wp["word_prefix<br/>'&amp;-' filler | '&amp;~' nonword | '&amp;+' fragment"]

    wb["word_body<br/>(required)"]
    fm["form_marker<br/>@b, @c, @d, @z:label, ..."]
    wls["word_lang_suffix<br/>@s, @s:eng, @s:eng+fra"]
    pos["pos_tag<br/>$n, $v, $adj, ..."]

    sw -->|"optional prefix"| zero & wp
    sw -->|"required"| wb
    sw -->|"optional suffix"| fm & wls
    sw -->|"optional"| pos

    ws["word_segment<br/>pure spoken text"]
    short["shortening<br/>'(' text and '_' items ')' omitted sound"]
    sm["stress_marker<br/>primary or secondary"]
    len["lengthening<br/>':' one or more colons"]
    op["overlap_point<br/>one of four brackets"]
    cae["ca_element<br/>single CA marker"]
    cad["ca_delimiter<br/>paired CA marker"]
    ub["underline_begin<br/>control char pair"]
    ue["underline_end<br/>control char pair"]
    cm["'+'<br/>compound marker"]

    wb -->|"examples of ordered children"| ws & short & sm & len & op & cae & cad & ub & ue & cm
```

The exact alternatives are owned by `standalone_word`, `word_body` and
`_word_marker` in
[`grammar/grammar.js`](https://github.com/TalkBank/chatter/blob/main/grammar/grammar.js).
In particular, the form position also admits `repeated_form_marker` for
diagnosis; parsing that shape does not certify a valid form combination.

`word_body` has two branches:

1. **Standard start**: the word begins with `word_segment`, `shortening`,
   or `stress_marker`, followed by any number of body children.
2. **Marker-initial**: one or more leading overlap, CA, underline or syllable-pause
   markers precede a word segment, shortening or stress marker. Repetition
   permits stacked notation such as `°↑hello°`; the leading prefix alone does
   not satisfy this branch. A leading syllable pause is represented for diagnosis,
   not silently accepted as valid placement.

Lengthening and `+` (compound marker) are excluded from starting a word
body. This is how standalone `:` falls through to `separator(colon)` --
see [Tokenization Ambiguities](#the-six-tokenization-ambiguities) below.

## The word_segment Purity Invariant

**`word_segment` excludes the structural characters assigned separate grammar
roles.** Word-internal markers are separate children in `word_body`, not hidden
inside a segment. This is a structural invariant, not proof that every parsed
segment is valid lexical material or an accurate transcription.

This is a hard invariant with three consequences:

1. **Lexical projection uses typed leaves.** `cleaned_text()` consumes
   `lexical_parts()`, including its segment-repetition state, rather than
   stripping characters from raw source.
2. **Ordinary word markers have typed model variants.** Validation can inspect
   them without another text parser. The `@u` phonetic folding described below
   is a distinct conversion path, not a one-to-one marker mapping.
3. **Editors can use structured CST nodes.** The availability of a node is not
   proof that every editor feature has been implemented for it.

### How it works

`word_segment` is a DFA token at `prec(5)` with a regex that _excludes_
all structural characters. The exclusions are generated from the **symbol
registry** (`grammar/src/generated_symbol_sets.js`) -- never hand-written.

```javascript
word_segment: $ => token(prec(5, seq(
  WORD_SEGMENT_FIRST_RE,    // generated: excludes structural chars + '0' at start
  WORD_SEGMENT_REST_RE,     // generated: excludes structural chars
))),
```

### Examples of excluded character classes

The following classes illustrate why a segment is not an opaque word token.
Some start annotations or groups instead of becoming word-internal nodes.
The generated exclusion sets, not this overview, own the complete inventory.

| Category | Characters | CST node type |
|----------|-----------|---------------|
| Overlap markers | `⌈` `⌉` `⌊` `⌋` | `overlap_point` |
| CA elements | `↑` `↓` `≠` `∾` `⁑` `⤇` `∙` `⍨` `↻` `⤆` | `ca_element` |
| CA delimiters | `∆` `∇` `°` `▁` `▔` `☺` `♋` `⁇` `∬` `⍥` `∮` `↫` `⁎` `◉` `§` | `ca_delimiter` |
| Stress markers | `ˈ` `ˌ` | `stress_marker` |
| Colons | `:` | `lengthening` |
| Underline markers | `\x02\x01`, `\x02\x02` | `underline_begin` / `underline_end` |
| Brackets | `[` `]` `<` `>` `(` `)` `{` `}` | structural (annotations, groups) |
| Punctuation | `.` `!` `?` `,` `;` `+` | terminators, separators, compound |
| CHAT prefixes | `@` `$` `&` `*` `%` | headers, events, speakers |
| Intonation contours | `⇗` `↗` `→` `↘` `⇘` `≈` `≋` `∞` `≡` | content-level markers |
| Group delimiters | `‹` `›` `"` `"` `〔` `〕` | pho/sin groups, quotes |
| Control chars | `\x01`-`\x08`, `\x15` | bullets, underline |

**One first-character-only exclusion:** `0` is excluded from the first
character of `word_segment` (it is the omission prefix). `0` in
non-initial positions can be represented: `200`, `h0me`, `abc0` can parse.
Their lexical validity still depends on the applicable language and word rules.
The exclusion is the symbol registry's
`word_segment_forbidden_start_extra_symbols` class, read by `grammar.js`
(`WORD_SEGMENT_FIRST_RE`), `lexer.re` (`ws_first`) and the model
(`is_word_segment_start_char`, which `WordText::new` and `word_text!` apply
to the first character, refusing `0ab` with `WordTextRefusal::Start`).

## The Rust Data Model

### Word struct

The `Word` struct (`crates/talkbank-model/src/model/content/word/word_type.rs`)
is the canonical typed representation. Construct it from admitted text and
typed annotations, rather than supplying independent raw and cleaned strings:

```rust
use talkbank_model::{Location, Word, WordPosTag, WordText};
let word = Word::new(Location::Unlocated, WordText::new("name")?)
    .with_part_of_speech(WordPosTag::new("N:PROP")?);
assert_eq!(word.to_chat(), "name$N:PROP");
# Ok::<(), Box<dyn std::error::Error>>(())
```

Key fields:

- **`raw_text()`**: a derived spelling, including typed markers, also emitted
  as the JSON `raw_text` field. It is not stored independently and is not an
  exact source slice. See the [computed-field contract](../chatter/integrating/json-output.md#computed-fields).
- **`content`**: a `WordContents` (SmallVec-backed sequence of `WordContent`
  elements). This is the structured decomposition. Most words have 1-2
  elements; SmallVec avoids heap allocation for the common case. Access it with
  `content()` and typed mutation methods, which invalidate cached cleaned text.
- **`category`**: optional prefix (`Omission`, `CAOmission`, `Filler`,
  `Nonword`, `PhonologicalFragment`).
- **`suffix`**: `Option<WordSuffix>`, the single owner of either a form marker
  (`WordSuffix::Form`) or a language marker (`WordSuffix::Language`). Use
  `form_type()` and `language_marker()` to inspect it, `language_slot_mut()`
  and `LanguageSlot::write_language` to write a language marker (the one
  writer; it takes a `WordLanguageMark`), and `with_suffix` to select a
  suffix.
  Both markers cannot coexist in one Rust word. Form markers include `@c`
  (child-invented), `@d` (dialect) and `@z:label` (user-defined); the latter
  requires a colon and checked label. Undeclared recovery such as `@zzz`
  remains E203-invalid under shared-model validation, including after JSON
  readback. The parser retains rejected suffixes; it does not emit a duplicate
  of that model-owned finding. Language markers include bare `@s`, explicit, mixed
  and ambiguous codes. JSON retains the separate `form_type` and `lang` wire
  names, but rejects two non-null fields instead of discarding either marker.
- **`part_of_speech`**: an optional `WordPosTag` payload after `$`. Admission
  requires nonempty ASCII letters/colons without choosing a POS vocabulary;
  `None` represents absence. JSON uses the same string admission.

### WordContent enum

`WordContent` (`crates/talkbank-model/src/model/content/word/content.rs`)
is the enum of everything that can appear inside a word body. Each variant
records typed content. Most ordinary marker variants correspond to grammar
children; phonetic folding is a context-dependent conversion rather than a
one-to-one node mapping.

| Grammar node | `WordContent` variant | Rust type | Example |
|---|---|---|---|
| `word_segment` | `Text` | `WordText(RecoveryText)` | `hello`, `want` |
| folded body of a `@u` word | `Phonetic` | `WordPhonetic(RecoveryText)` | `rɛmbə˞` in `rɛmbə˞@u` |
| `shortening` | `Shortening` | `WordShortening` (two `ShorteningMarker`s, a `NonEmptyVec<ShorteningItem>` body) | `(be)` in `(be)cause`; `(a_b)` holds a `Linkage` item |
| `overlap_point` | `OverlapPoint` | `OverlapPoint` | `⌈`, `⌉2` |
| `ca_element` | `CAElement` | `CAElement` | `↑`, `↓` |
| `ca_delimiter` | `CADelimiter` | `CADelimiter` | `∆`, `°` |
| `stress_marker` | `StressMarker` | `WordStressMarker` | `ˈ` primary, `ˌ` secondary |
| `lengthening` | `Lengthening` | `WordLengthening { count: NonZeroUsize, ... }` | `:` = 1, `::` = 2, `:::` = 3 |
| (caret in word) | `SyllablePause` | `WordSyllablePause` | `^` in `o^ver` |
| `underline_begin` | `UnderlineBegin` | `UnderlineMarker` | `\x02\x01` |
| `underline_end` | `UnderlineEnd` | `UnderlineMarker` | `\x02\x02` |
| `+` (compound) | `CompoundMarker` | `WordCompoundMarker` | `+` in `ice+cream` |
| `~` (clitic boundary) | `CliticBoundary` | `WordCliticBoundary` | `~` in `le~ha` |
| `underscore` | `LinkageMarker` | `WordLinkageMarker` | `_` in `Santa_Claus` |

### cleaned_text()

`Word::cleaned_text()` concatenates each contribution's
`cleaned_spelling()` from `lexical_parts()`: the text of every `Spoken` and
`Omitted` contribution, and `_` for each `Linkage` join, since a linkage stays
one token (`Santa_Claus`). That iterator classifies `Text` and `Phonetic`
leaves and linkage joins in their segment-repetition and shortening context:
text between a shortening's parentheses is `Omitted` (restored in the cleaned
spelling, but not pronounced), text inside a `↫...↫` pair is `Repeated`, not
`Spoken`, and is excluded from the cleaned projection, and a linkage there is
`Structural`. Other structural leaves contribute no text.
`LexicalContribution::is_pronounced()` (spoken or repeated text) is the one
statement of what counts as material for prosodic placement (E245, E246,
E252), for "the word has spoken material" (E209) and for a word part. For example, `↫b-b-b↫boy` projects to
`boy`, while `∆fast∆` retains `fast`.

`WordBody` in `word/body.rs` retains the result of `WordLexicalParts` along
with its nonempty and marker-spelling evidence. Consumers needing repeated
sounds or compound and clitic boundaries can read the typed leaves through
`lexical_parts()`. Use `WriteChat` for canonical CHAT spelling.

### Parts and joins: `Word::parts()`

A word can be written in parts: a compound joins them with `+`
(`ice+cream`), a linkage with `_` (`Santa_Claus`), a clitic boundary with `~`
(`le~ha`). Each join is a word item, so the parts are parsed structure, and
`Word::parts()` (`word/parts.rs`) is the one reader of them. A consumer picks
its own rendering from the typed parts (one token, the parts, or the parts
joined by spaces) and never scans text for `+`, `_` or `~`.

```mermaid
flowchart LR
    W["Santa_Claus"] --> P["Word::parts()"]
    P --> A["part 0: Santa"]
    P --> B["Linkage, part 1: Claus"]
    P --> C["composition: Linkage"]
```

- `WordParts` is nonempty by construction: a first part, then each later part
  with the `Join` (`Compound`, `Linkage`, `Clitic`) before it.
- Each `WordPart` holds the word items it touches, their `item_range()` (a
  part that begins or ends inside a shortening touches that whole item), and its
  `material()`, built from `lexical_parts()`: `Spoken` with a spelling, in
  which a shortening is restored and CA repetition is left out (`(be)cause` is
  one part spelled `because`), `Omitted` with its written spelling for a wholly
  omitted linkage component, or `Repeated` for a part whose only material is
  CA repetition (the filler `&-↫w-w-w↫`).
- `PartIndex` is minted only by `WordParts`, so a consumer that renders parts and
  folds results back indexes the same parts it was given.
- `composition()` names the whole: `Simple`, `Compound`, `Linkage`,
  `Cliticized` or `Mixed` (`ice+cream_truck`).
- `parts()` refuses missing components (`un++do`, `Lady_and_`, `ice+ˈ`)
  with `WordPartsRefusal::EmptyPart`, which names the part.
  A wholly omitted component is admitted within a linkage (`how_(about)`)
  and requires linkage joins at every adjoining boundary. `(a_b)c` retains
  omitted `a` and partly spoken `bc`. Compound and clitic joins require
  pronounced material on each side.
- `parts()` refuses a linkage whose every component is omitted
  (`(how)_(about)`) with `WordPartsRefusal::NothingPronounced`, so a
  `WordParts` always holds a pronounced part and no consumer looks for one.
  Validation reports that word as E209. Use `0how_about` for a completely
  omitted linkage.
- The same slot reading supplies E232/E233. Each nonempty lexical
  contribution enters the slot fold as spoken, omitted or repeated material.
  The fold retains that classification in `PartMaterial<S>`, and
  `WordPart::material()` lends the result as `PartMaterial<&str>`.
- `as_linkage()` checks each join and part together. An admitted `Linkage`
  carries the first two spoken parts directly and allocates storage only
  for any further parts. Each join is `_`.
- Lexical consumers can read the written spelling of omitted components.
  Acoustic consumers can skip those components while keeping their source
  positions, and use `LexicalContribution` for the spoken sounds of a
  partly pronounced component. Apply the word's category first to exclude
  whole-word omissions such as `0how_about`.

```mermaid
flowchart LR
    leaves["Classified lexical leaves"] --> material["Admit spoken, omitted or repeated material"]
    material --> slots["Fold material into slots with adjacent joins"]
    slots --> admission{"Material admitted at this position?"}
    admission -->|Pronounced| present["Spoken spelling or repeated material"]
    admission -->|Omitted linkage component| omission["Omitted spelling"]
    admission -->|Missing or disallowed| refused["E232 or E233"]
    slots --> evidence["Whole-word pronunciation"]
    evidence -->|Unspoken ordinary word| e209["E209"]
    present --> parts["WordParts when decomposed"]
    omission --> parts
    parts --> linkage["Linkage requires two or more spoken parts joined by underscores"]
```

Producers build the same shape with `Word::joined(location, first, rest)` from
`LexicalPart`s, which refuse any character the symbol registry reserves for
word structure, so a part cannot smuggle in a join as text.

`WordText` itself refuses a join, `@`, `(` and `)` on every route in:
`WordText::new`, a compile-time `word_text!("hello")` literal and JSON import
all share one rule per character (`admit_word_scalar` in `word/content.rs`,
read by `admit_word_text` at run time and by `admit_literal_word_text` in a
constant), and
compile-time checks tie those characters to the registry's word-segment
class, which both parsers lex word text by. So a join, a suffix and a
shortening are always structure. `WordText` does not refuse the whole
segment class, because it also carries the text of a `@u` word before
spelling admission folds it into a phonetic form (`tʃɛ:`); `LexicalPart` is
that admission plus the class, the stricter producer admission. A generated
`%wor` word is built from its main-tier word's own admitted text runs, each
linkage join kept as an item, or, for a word spelling admission read as
phonetic, as its phonetic form with `@u`, so it is the word a parser reads
back.

### `@u` phonetic forms are typed phonetic content

An `@u` word carries a phonetic transcription in a word slot. For example,
`rɛmbə˞@u [: remember]` records the spoken form with its orthographic target.
Because its content obeys phonetic conventions rather than orthographic
word conventions, shared word admission folds a `@u` word's body into a single
`WordContent::Phonetic(WordPhonetic)` leaf. The phonetic spelling supplies its
own marker, and whole-body edits preserve the `@u` interpretation. Orthographic
hygiene checks work on text leaves.
The model stores the supplied spelling as opaque nonempty text. In `to-json`
output the node appears as `{"type": "phonetic", "content": "..."}`.
`cleaned_text` returns the phonetic string verbatim. Sibling special forms
such as `@b` and `@o` use orthographic word content.

When reading model JSON, Chatter admits a phonetic leaf and its `form_type: "u"`
together. If the leaf and marker disagree, validation reports E212 and the model
retains the submitted fields. `Word::content()` returns a borrowed slice for
either a phonetic leaf or a sequence of structured leaves.

Both parser lowerers append typed written leaves to
`WrittenWordBodyBuilder`. Text admits its nonempty segments before it enters
the builder, and a shortening enters whole, as one `WordShortening` item:
its two parentheses and a nonempty body of `ShorteningItem`s
(text or linkage). When a producer supplies adjacent text pieces, the
shortening builder combines them at the body's guaranteed last item; a
linkage remains a separate item. An unpaired, nested, crossed or empty
shortening cannot be built on any route, the content constructors and JSON
included, so no pairing check exists. Lexical walks (`lexical_parts()`, `parts()`,
`cleaned_text()`) step into the body through `WordLeaf`: a shortening's
opening parenthesis, each body item and its closing parenthesis, so a `_`
inside one still splits parts. Its finished buffer can go directly into
`Word::from_written_body`. Tree-sitter also uses the recorded text presence
to select the existing recovery outcome when lowering leaves no text.

Examples:

| Input | `content` | `cleaned_text()` |
|---|---|---|
| `hello` | `[Text("hello")]` | `hello` |
| `(be)cause` | `[Shortening[Text("be")], Text("cause")]` | `because` |
| `(a_b)c` | `[Shortening[Text("a"), Linkage, Text("b")], Text("c")]` | `a_bc` |
| `no::` | `[Text("no"), Lengthening(2)]` | `no` |
| `ice+cream` | `[Text("ice"), CompoundMarker, Text("cream")]` | `icecream` |
| `le~ha` | `[Text("le"), CliticBoundary, Text("ha")]` | `leha` |
| `Santa_Claus` | `[Text("Santa"), LinkageMarker, Text("Claus")]` | `Santa_Claus` |
| `ja^ja` | `[Text("ja"), SyllablePause, Text("ja")]` | `jaja` |
| `he↑llo` | `[Text("he"), CAElement(PitchUp), Text("llo")]` | `hello` |
| `°soft°` | `[CADelimiter(Softer), Text("soft"), CADelimiter(Softer)]` | `soft` |
| `ˈhello` | `[StressMarker(Primary), Text("hello")]` | `hello` |
| `⌈hello⌉` | `[OverlapPoint(TopBegin), Text("hello"), OverlapPoint(TopEnd)]` | `hello` |

The result is cached via `OnceLock` on first access.

### What is included in cleaned_text vs what is stripped

The following table describes lexical contributions. Text-bearing leaves are
included only outside segment-repetition spans; the iterator, not a second
character-filtering implementation, owns that context.

| `WordContent` variant | Character(s) | In `cleaned_text`? | Rationale |
|---|---|---|---|
| `Text` | lexical text | Yes, outside repetition | Lexical spelling |
| `Phonetic` | phonetic text | Yes, outside repetition | Typed phonetic spelling |
| `Shortening` body text | `be` of `(be)` | Yes, outside repetition | Restores the omitted portion to the full form |
| `Shortening` parentheses | `(` `)` | No | The parentheses mark the omitted portion |
| `CompoundMarker` | `+` | No | Structural boundary, not spoken |
| `CliticBoundary` | `~` | No | Morphological boundary, not spoken |
| `LinkageMarker` | `_` | Yes, outside repetition | A linkage is one lexical token (`Santa_Claus`), as CLAN FREQ counts it; consumers read its parts from the typed leaves |
| `SyllablePause` | `^` | No | Pause between syllables, not spoken |
| `Lengthening` | `:` `::` `:::` | No | Prosodic marker, not spoken |
| `StressMarker` | `ˈ` `ˌ` | No | Prosodic marker, not spoken |
| `OverlapPoint` | `⌈` `⌉` `⌊` `⌋` | No | Timing marker, not spoken |
| `CAElement` | `↑` `↓` `≠` `∾` `⁑` `⤇` `∙` `⍨` `↻` `⤆` | No | Prosodic annotation |
| `CADelimiter` | `∆` `∇` `°` `▁` `▔` `☺` `♋` `⁇` `∬` `⍥` `∮` `↫` `⁎` `◉` `§` | No | Voice quality annotation |
| `UnderlineBegin` | `\x02\x01` | No | Formatting marker |
| `UnderlineEnd` | `\x02\x02` | No | Formatting marker |

**Examples of characters that can remain in a segment:**

- Letters (all Unicode)
- Digits (in non-initial position; `0` in initial = omission prefix)
- Hyphen (`-`), part of word text, e.g., `ice-cream`, `self-conscious`
- Apostrophe (`'`), contractions, e.g., `don't`, `it's`
- Hash (`#`), appears in some transcription conventions
- Underscore (`_`), compound boundary in some conventions

**Characters NOT in word_segment (excluded by symbol registry):**
See the full exclusion table in
[Precedence Decisions](https://github.com/TalkBank/chatter/blob/main/grammar/docs/precedence-decisions.md#word-segment-purity-invariant)
in the grammar docs.

### Consumer boundary

Do not replace the typed projection with a downstream list of characters to
strip. Such a list loses segment-repetition context and can remove legitimate
lexical or phonetic content. Check a downstream consumer's actual input
contract separately; similarity to an older tool's cleanup function does not
establish equivalent behavior.

## The Six Tokenization Ambiguities

CHAT was designed for human readability, not machine parsing. Six
characters have context-dependent meanings that the grammar must
disambiguate. Full details with proof grammars are in
`grammar/docs/tokenization-rules.md` and `grammar/docs/precedence-decisions.md`.
What follows is a summary for orientation.

### 1. Overlap markers (⌈⌉⌊⌋)

Adjacent to text = part of the word. Space-separated = standalone
`overlap_point`. A historical alternative would put edge markers at the
top level while keeping interior markers in-word. Its design history and
experimental observations, not an approved implementation plan, are
documented in [Overlap Marker Binding](../architecture/overlap-binding.md).

```text
Yeah⌋⌈2 hey      two words: "Yeah⌋⌈2", "hey"
Yeah ⌋ ⌈2 hey    four content items: "Yeah", ⌋, ⌈2, "hey"
```

The enclosing `word_body` owns adjacent markers as separate `overlap_point`
children. `word_segment` never consumes those characters. A space-separated
marker can instead be a top-level content item; CST kind and structural
ownership are different questions.

### 2. Zero/omission prefix (0)

Adjacent to word body = omission prefix. Space-separated = action marker.

```text
0die              ONE word: standalone_word(zero, word_body("die"))
0 die             TWO tokens: nonword(zero), word("die")
```

`standalone_word` at `prec.right(6)` beats `nonword` at `prec(1)`.
The `extras: []` setting prevents whitespace from being skipped between
`zero` and `word_body`. The `zero` token is inlined directly into
`standalone_word` (not through `word_prefix`) because tree-sitter's
precedence does not propagate through intermediate rules. This was proven
empirically with a minimal test grammar -- see `grammar/docs/precedence-decisions.md`.

### 3. CA parenthetical vs shortening

In CA mode (`@Options: CA`), a fully parenthesized word `(word)` is an
uncertain/omitted word (`CAOmission`), semantically equivalent to `0word`.
Partially parenthesized `hel(lo)` is always a shortening.

```text
@Options: CA
*CHI:   (ja) .            CAOmission: uncertain "ja"
*CHI:   hel(lo) .         Shortening: "(lo)" is the shortened part
```

Distinguishing these requires file-level context (`@Options` header).
The parser sets `WordCategory::CAOmission` when the word is fully
parenthesized in CA mode. Isolated `parser.parse_word()` fragment calls
cannot determine CA mode -- they need a `FragmentSemanticContext`.

### 4. Colon -- lengthening vs separator

Inside a word (after text): prosodic lengthening. Standalone: separator.

```text
no::              ONE word: Text("no") + Lengthening(2)
hello : world     separator(colon)
```

The DFA always produces `lengthening` for `:` (higher precedence). But
`word_body` rejects `lengthening` as a first element, so standalone `:`
cannot form a valid word and falls through to `separator(colon)`. This is
the "constrain the parser, not the DFA" pattern.

### 5. Plus (+) -- compound vs terminator vs linker

Inside a word: compound marker. At line end: terminator prefix. At line
start: linker prefix.

```text
ice+cream         ONE word with compound marker
and then +...     terminator: trailing_off (prec 10 beats prec 5)
+< but I +/.      linker: lazy_overlap, terminator: interruption
```

Terminator and linker alternatives compete with word structure. An internal
compound `+` is its own child, not part of a longer `word_segment` token.
Do not infer compound validity from grammar recognition alone: marker-position
validation remains a separate obligation.

### 6. Bracket annotations vs plain brackets

Bracket annotations (`[= text]`, `[=! text]`, `[% text]`) use `prec(8)`
prefix tokens to beat generic bracket handling.

## Design: Structured Word Content

`standalone_word` is a structured grammar, not an opaque token. Every
word-internal marker is a separate child of `word_body`. A historical precursor
is kept in `grammar/docs/pre-coarsening-grammar.js.reference`; the following is
that historical vocabulary, not a replacement for the current grammar rules:

```javascript
word_content: $ => choice(
  $.word_segment,
  $.shortening,
  $.stress,
  $.colon,
  $.caret,
  $.tilde,
  $.plus,
  $.overlap_point,
  $.ca_element,
  $.ca_delimiter,
  $.underline_begin,
  $.underline_end,
),
```

The design decisions that follow from this:

1. All marker characters are excluded from `word_segment`, using the symbol
   registry as the single source of truth for the exclusion sets.
2. Each marker type is a separate CST child in `word_body`, so editors get typed
   nodes and validation finds structural markers without re-parsing.
3. The model preserves typed word content, with explicit conversion rules such
   as phonetic folding. `cleaned_text()` uses the lexical-contribution iterator
   instead of scanning raw spelling for markers.
4. The `word_segment` purity invariant is a gate: a structural marker is never
   consumed by `word_segment`.

The result is one parser, one source of truth for exclusions, and typed markers
from grammar through model.

## Testing: The word_segment Purity Gate

The purity invariant, each structural marker produces a separate CST
child rather than being consumed by `word_segment`, is pinned by the
hand-maintained grammar case
`grammar/test/corpus/manual/word_markers/word_purity.txt`. It embeds
structural markers inside words and records the reviewed tree, in which each
marker is its own child:

| Input | Asserts |
|---|---|
| `butt⌈er⌉` | `word_segment`, `overlap_point`, `word_segment`, `overlap_point` |
| `he↑llo` | `word_segment`, `ca_element`, `word_segment` |
| `°↑hi°` | `ca_delimiter`, `ca_element`, `word_segment`, `ca_delimiter` |
| `s:paghetti`, `no::` | `word_segment`, `lengthening` |

What these words mean, each one word and one `%mor` item, is specified by the
notation examples in `spec/notation/word-internal-marks/`,
`ca-word-marks/` and `overlap-points/`. Underline and stress invariants are
covered by other cases in `grammar/test/corpus/manual/` and by the
parser-equivalence tests in `crates/talkbank-parser-tests/`.

### How to add a new purity-style test

If you add a new structural marker to the grammar:

1. Add its characters to the symbol registry
   (`spec/symbols/symbol_registry.json`).
2. Run `just symbols-gen` to regenerate the exclusion sets.
3. Add a valid example that embeds the marker inside a word to a notation
   directory, with a `%mor` tier showing the word is one item, and add the
   marker to the purity case, reviewing that the tree names it as its own
   child.
4. Follow the current [Grammar Workflow](../contributing/grammar-workflow.md)
   and [Spec Workflow](../contributing/spec-workflow.md) for regeneration and
   affected parser, equivalence and roundtrip checks.

## Key Source Files

| File | What it defines |
|---|---|
| `grammar/grammar.js` | search for `standalone_word`, `word_body`, `word_segment`, `_word_marker` |
| `grammar/src/generated_symbol_sets.js` | Character exclusion sets (generated, do not edit) |
| `grammar/test/corpus/manual/word_markers/word_purity.txt` | The purity-invariant grammar case |
| `grammar/docs/tokenization-rules.md` | The 6 tokenization ambiguities with full examples |
| `grammar/docs/precedence-decisions.md` | Precedence proofs (zero, colon, purity invariant) |
| `grammar/docs/pre-coarsening-grammar.js.reference` | The structured word grammar shape in `word_content` form, kept as a reference |
| `crates/talkbank-model/src/model/content/word/word_type.rs` | `Word` struct |
| `crates/talkbank-model/src/model/content/word/content.rs` | `WordContent` enum and typed payloads |
| `crates/talkbank-model/src/model/content/word/lexical.rs` | Contextual lexical contributions, including segment repetition |
| `crates/talkbank-model/src/model/content/word/word_contents.rs` | `WordContents` (SmallVec-backed sequence) |
| `crates/talkbank-model/src/model/content/word/category.rs` | `WordCategory` enum |
| `crates/talkbank-model/src/model/content/word/form.rs` | `FormType` enum |
| `crates/talkbank-model/src/model/content/word/language.rs` | `WordLanguageMarker` enum |
