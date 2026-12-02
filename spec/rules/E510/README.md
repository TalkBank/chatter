# E510: Empty language in @ID

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E510/README.md)

The first field of `@ID` gives the participant's language, or several
separated by commas (`eng, zho` or `eng,zho`). Chatter reports E510 when
the field is empty or any item in it is: a leading, trailing or doubled
comma, or a blank between commas. Each empty item is reported.

## The rule

- The language field of `@ID` names at least one language.
- Every comma separates two language codes.

## Why

Language analyses select participants by this field. An empty item is
either a missing language or a stray comma, and neither can be read as a
language. The maintainer ruled it illegal on 2026-12-02 (a form CLAN CHECK or common sense calls illegal is illegal in Chatter). CLAN CHECK rejects the empty field
and the commas alone (its error 62) and accepts the stray commas beside a
language; Chatter is stricter there.

CHAT manual:
[ID Header](https://talkbank.org/0info/manuals/CHAT.html#ID_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `empty-language.cha` | The language field empty | E510 line 5 |
| `commas-only.cha` | `,,`: three empty items | E510 line 5 |
| `leading-comma.cha` | `,eng` | E510 line 5 |
| `trailing-comma.cha` | `eng,` | E510 line 5 |
| `doubled-comma.cha` | `eng,, zho` | E510 line 5 |
| `blank-item-between-languages.cha` | `eng, , zho` | E510 line 5 |
| `one-language.cha` | `eng` | nothing |
| `two-languages.cha` | `eng, zho` | nothing |
| `two-languages-no-space.cha` | `eng,zho` | nothing |
| `an-id-language-split-across-a-continuation.cha` | `@ID:` whose language is split across a continuation line (`en`, then `glish,spa`) | E316 line 5; E510 line 5 |
