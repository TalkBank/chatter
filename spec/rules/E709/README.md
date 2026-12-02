# E709: Invalid %gra index

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E709/README.md)

`%gra` word indices count from 1. Chatter reports E709 for a word index of 0, which names no word.

## The rule

- A `%gra` word index is 1 or more.

## Why

Index 0 is reserved for the head of the root relation; as a word index it names nothing. By the maintainer's standing ruling, CLAN CHECK is not the reference for `%mor` and `%gra`, which follow Universal Dependencies. CLAN CHECK accepts it; Chatter is stricter.

CHAT manual:
[Grammatical Relations Tier](https://talkbank.org/0info/manuals/CHAT.html#GrammaticalRelations_Tier).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `index-zero.cha` | `0\|0\|ROOT`: a word index of 0 | E709 line 8 |
