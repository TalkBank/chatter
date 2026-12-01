# Whitespace

**Status:** Current
**Last modified:** {{git-dates:page}}

CHAT separates its tokens with whitespace: a space between words, a tab
after each line's label, a space after a list comma. Two kinds of mistake
are possible, and Chatter treats them in opposite ways (ruled
2026-11-18):

- **Extra whitespace is never an error.** It is trimmed in the model, and
  the canonical writer (`chatter format`) prints the clean form.
- **Missing whitespace where CHAT separates tokens is always an error.**

The reason is what the person reading a diagnostic can do with it.
Whitespace is invisible: a report about a space nobody can see on screen
gives no help, and the space changes nothing about what was transcribed. A
missing separator is visible, and it makes the token boundary ambiguous:
`tower+/.` can be read as a compound word part, `@Birth ofCHI` as an
unknown header.

## Extra whitespace: trimmed

| Where | Example | Model and writer |
| --- | --- | --- |
| After a line's separator tab, on any line | `*CHI:<tab> hi .`, `@Location:<tab> Pittsburgh`, `%com:<tab> note` | Content starts at the first non-space byte; written with one tab. |
| A second tab after the separator | `*CHI:<tab><tab>hi .` | Same as one tab. |
| CA column alignment after the separator | `*CHI:<tab>   hi` with `@Options: CA` | Same as one tab. CLAN's INDENT regenerates alignment. |
| At the end of a line | `@Location:<tab>Pittsburgh `, `%mor:<tab>co\|hi . `, `%pho:<tab>haɪ `, `%mod`, `%sin` | Dropped. |
| Around an `@ID` field | `eng\|corpus\|CHI \|...\| Target_Child \|` | Every field trimmed, the required speaker and role included. |
| Inside a replacement's brackets | `horsie [: horse ]`, `[:  horse]` | Written `[: horse]`. |
| Inside an explanation, alternative, comment or error code | `[= x ]`, `[=? x ]`, `[% x ]`, `[* m ]` | Trimmed. |
| Just inside an angle group | `< dog> [/]`, `<dog > [/]`, `<  big  dog  > [!]` | Written `<dog>`, `<big dog>`. |
| Just inside a `%pho` or `%sin` group | `‹ ðə dɔɡ ›`, `〔 a b 〕` | Written `‹ðə dɔɡ›`, `〔a b〕`. |
| Before a `@Media` comma | `name , audio , unlinked` | Written `name, audio, unlinked`; the filename is `name`. |

The separator between a label and its content is a colon and one tab.
Everything after that tab up to the content, spaces or more tabs, is
extra whitespace that the separator owns. This retires error E758, which
reported spaces after the tab in files without `@Options: CA` (CLAN CHECK
error 123). CA files had always been exempt, and the writer already
printed a single tab for both, so the error only ever reported a space
that no output kept.

The same ruling retired two more codes that reported extra whitespace:
E750, a space just inside an angle group (CLAN CHECK error 160), and E767,
whitespace before the `@Media` comma (CLAN CHECK error 148). Both
parsers already built the same model with or without the space, so each
reported a space that changed nothing. The re2c parser had likewise
refused padding inside a `%pho` or `%sin` group, as the grammar then did;
both now trim it.

## Missing whitespace: an error

| Where | Wrong | Right | Code |
| --- | --- | --- | --- |
| A linker and the word after it | `+<yes` | `+< yes` | E766 (Tree-sitter), E316 (re2c) |
| A `+` terminator and the word before it | `tower+/.`, `tower+...`, `&-um+/.`, `0dog+/.` | `tower +/.` | E776 |
| A participant-qualified header label and its participant | `@Birth ofCHI:` | `@Birth of CHI:` | E777 |
| A comma in `@Participants` and the next entry | `CHI Target_Child,MOT Mother` | `CHI Target_Child, MOT Mother` | E316 |
| The comma between `@Media` fields | `@Media:<tab>name,audio` | `@Media:<tab>name, audio` | E316 |
| A `%wor` word and its timing bullet | `hello` glued to its bullet | a space between them | E316 |

### The plain terminators may touch the word

`.`, `?` and `!` may be written directly after the last word: `hi.` is a
long-standing convention (1,013 corpus files use it) and stays legal. Only
the terminators spelled with a leading `+` (`+...`, `+/.`, `+//.`, `+/?`,
`+!?`, `+"/.`, `+".`, `+//?`, `+..?`, `+.`) need the space.

CHAT uses `+` inside compound words such as `ice+cream`, so
a `+` terminator glued to a word, `tower+/.`, can also be read as a
compound `tower+` followed by `/.`. The plain terminators never occur
inside a word, so `hi.` is unambiguous. The rule holds after every kind of
word: a filler (`&-um+/.`), a fragment (`&+fr+...`), a nonword
(`&~gaga+//?`), an omitted word (`0dog+/.`) and untranscribed material
(`xxx+/.`) all need the space too.

The model owns this decision once: `Terminator::spacing` classifies every
terminator as `MayTouchWord` or `NeedsSpaceBeforeIt`, and shared
validation reports E776 when a terminator of the second kind starts where
the last word ends. Both parsers read `tower+/.` as the word `tower` and
the terminator `+/.`, so they report it identically.

A compound part is never made only of `/`, the character that follows the
`+` of `+/.`, `+//.`, `+/?` and `+//?` (the symbol registry's
`compound_part_forbidden_alone_symbols`). Both grammars build the text
after a compound `+` from that class: Tree-sitter's `compound_part_text`
and re2c's `w_plus_text`. So `a+/b` is the compound `a` + `/b`, while in
`a+/ b .` the `+` joins nothing: the word is `a+`, a trailing marker that
validation reports as E233, and the `/` after it is reported as a
standalone slash (E243). A word takes a word-final `+` exactly when the
longest token at that `+` is the `+` alone: Tree-sitter by its lexer, and
re2c by asking its own lexer at that position, so neither restates the
`+` terminators and linkers.

### A participant-qualified label needs its gap

`@Birth of`, `@Birthplace of` and `@L1 of` name a participant after the
label. Both parsers read the glued form `@Birth ofCHI:` as the header, so
nothing else about the line is lost. Each hands the model's
`QualifiedKind::header` or `QualifiedKind::empty` what it read between the
label and the participant (`ParticipantGap`, a required argument), and the
model reports E777 at the participant and keeps the header in its glued
state (`ParticipantSpacing::Glued`). Error-free admission refuses a
document holding that state, and the writer writes the header glued, as it
was, never as a repaired header.

## An empty list item is not whitespace

An `@ID` language field lists codes separated by commas. An empty item
(`eng,, zho`, `eng, , zho`, `eng,`, `,eng`) is a value nobody wrote, not
extra whitespace, so it is an error (E510), the code that already named an
empty language field. Whitespace around a code is still extra whitespace.

Both parsers read the field into the same comma-delimited items
(`IdLanguageItems`: a first item, then one item after each comma, each a
code or empty), so two codes with no comma between them cannot be written,
and hand them to the model's `IdLanguageItems::admit`, the one owner of the
rule. It reports one E510 per empty item, at the comma that begins it (the
first item at the comma that ends it), in one walk. The list keeps its
empty items as a recovery state (`IdLanguages::WithEmptyItems`): its codes
read as the participant's languages, error-free admission refuses it, and
the writer writes the empty items back. A blank field is the empty-field
case that validation reports once.
