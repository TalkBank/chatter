# E713: %gra head index out of range

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E713/README.md)

Each `%gra` head index is the position of the item's head on `%mor`, or 0 for the root. Chatter reports E713 when a head is past the end of `%mor`.

## The rule

- Every `%gra` head index is 0 or a position on `%mor`.

## Why

A head past the end of `%mor` leaves the relation's head undefined. By the maintainer's standing ruling, CLAN CHECK is not the reference for `%mor` and `%gra`, which follow Universal Dependencies. CLAN CHECK accepts it; Chatter is stricter.

CHAT manual:
[Grammatical Relations Tier](https://talkbank.org/0info/manuals/CHAT.html#GrammaticalRelations_Tier).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `head-index-past-end.cha` | Head 9 with three `%mor` items | E713 line 8 |
