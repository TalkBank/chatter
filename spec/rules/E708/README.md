# E708: Malformed %gra relation

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E708/README.md)

Each `%gra` item is three fields separated by bars: a word index, a head index and a relation (`1|2|SUBJ`). Chatter reports E708 for an index too large to be a word position, and reports an item with a field missing as unparsable (E316).

## The rule

- A `%gra` item is `index|head|relation`, with both indices present.
- An index is a word position, not an arbitrarily large number.

## Why

`%gra` is read item by item against `%mor`; an item that cannot be read breaks the relations around it. By the maintainer's standing ruling, CLAN CHECK is not the reference for `%mor` and `%gra`, which follow Universal Dependencies. CLAN CHECK rejects the missing index (its error 11) and accepts the oversized one; Chatter is stricter there.

CHAT manual:
[Grammatical Relations Tier](https://talkbank.org/0info/manuals/CHAT.html#GrammaticalRelations_Tier).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `gra-item-without-index.cha` | `\|2\|SUBJ`: the word index missing | E316 line 8 |
| `index-too-large.cha` | A word index of 23 digits | E708 line 8 |
