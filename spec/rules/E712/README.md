# E712: %gra word index out of range

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E712/README.md)

`%gra` has one item per `%mor` item, and each item's word index is a position on `%mor`. Chatter reports E712 when a word index is past the end of `%mor`.

## The rule

- Every `%gra` word index is a position on `%mor`.

## Why

The word index ties a relation to its word; one past the end ties it to nothing. By the maintainer's standing ruling, CLAN CHECK is not the reference for `%mor` and `%gra`, which follow Universal Dependencies. CLAN CHECK accepts it; Chatter is stricter.

CHAT manual:
[Grammatical Relations Tier](https://talkbank.org/0info/manuals/CHAT.html#GrammaticalRelations_Tier).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `word-index-past-end.cha` | Word index 5 with three `%mor` items | E712 line 8 |
| `word-indices-in-range.cha` | Word indices 1 to 3 | nothing |
