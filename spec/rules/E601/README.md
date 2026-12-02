# E601: Invalid dependent tier content

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E601/README.md)

Chatter reports E601 when a dependent tier's content does not have the
form its tier requires: a Phon tier (`%modsyl`, `%phosyl`, `%phoaln`,
`%phoint`) with malformed items, a doubled space between items, a tab
where a space belongs, or a sign in a timing value. A `%mor` tier that
cannot be read at all is an unparsable line (E316).

## The rule

- Each dependent tier's content has its tier's form.
- Items are separated by exactly one space: padding is an error, as for
  every structured line.
- Phon timing values have no sign.

## Why

Analyses read these tiers item by item and align them with the words of
the utterance; an item that cannot be read breaks the alignment for the
whole utterance. The maintainer ruled it illegal on 2026-12-02 (a form CLAN CHECK or common sense calls illegal is illegal in Chatter), and Chatter validates the Phon
tiers itself. CLAN CHECK rejects the unreadable `%mor` tiers (its errors
11, 21, 65, 79 and 140) and the tab before a `%phoint` bullet (132), and
accepts the other Phon cases; Chatter is stricter there.

CHAT manual:
[Dependent Tiers](https://talkbank.org/0info/manuals/CHAT.html#DependentTiers).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `malformed-mor.cha` | A `%mor` tier of three bars and nothing else | E316 line 7 |
| `malformed-mor-after-wor.cha` | The same `%mor`, after a `%wor` tier | E316 line 8 |
| `malformed-phoaln.cha` | `%phoaln: k,k` | E601 line 9 |
| `malformed-phoint.cha` | `%phoint: k`, with no interval | E601 line 9 |
| `plus-sign-in-phoint.cha` | A `%phoint` interval with a plus sign | E601 line 9 |
| `tab-before-phoint-bullet.cha` | A tab before a `%phoint` interval | E601 line 9 |
| `doubled-space-in-modsyl.cha` | Two spaces between `%modsyl` items | E601 line 8 |
| `doubled-space-in-phosyl.cha` | Two spaces between `%phosyl` items | E601 line 8 |
| `doubled-space-in-phoaln.cha` | Two spaces between `%phoaln` items | E601 line 9 |
| `well-formed-mor.cha` | A well-formed `%mor` tier for one word | nothing |
| `a-phoaln-pair-missing-its-comma.cha` | Two `%phoaln` pairs written without the comma between them | E601 line 9 |
