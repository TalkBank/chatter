# E721: %gra indices out of order

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E721/README.md)

`%gra` lists one item per `%mor` item, in order: the word indices run 1, 2, 3 and on. Chatter reports E721 when they do not.

## The rule

- `%gra` word indices are 1, 2, 3 and on, in order.

## Why

Readers match `%gra` items to `%mor` by position; an out-of-order index makes that match ambiguous. By the maintainer's standing ruling, CLAN CHECK is not the reference for `%mor` and `%gra`, which follow Universal Dependencies. CLAN CHECK accepts it; Chatter is stricter.

CHAT manual:
[Grammatical Relations Tier](https://talkbank.org/0info/manuals/CHAT.html#GrammaticalRelations_Tier).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `indices-out-of-order.cha` | Word indices 1, 3, 2, 4 | E721 line 8 |
| `indices-in-order.cha` | Word indices 1 to 4 | nothing |
