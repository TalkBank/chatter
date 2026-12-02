# E604: %gra without %mor

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E604/README.md)

`%gra` gives the grammatical relations between the words that `%mor`
analyses, by their positions on the `%mor` tier. Chatter reports E604 at
the utterance when it has a `%gra` tier and no `%mor` tier. Two `%gra`
tiers are also a duplicate tier (E401).

## The rule

- An utterance with `%gra` has `%mor`.

## Why

`%gra` indexes `%mor`: without it, its numbers point at nothing. By the maintainer's standing ruling, CLAN CHECK is not the reference for `%mor` and `%gra`, which follow Universal Dependencies. CLAN CHECK rejects the duplicated tier (its error 40)
and accepts the other two violations; Chatter is stricter there.

CHAT manual:
[Grammatical Relations Tier](https://talkbank.org/0info/manuals/CHAT.html#GrammaticalRelations_Tier).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `gra-without-mor.cha` | `%gra` and no `%mor` | E604 line 6 |
| `gra-continued-without-mor.cha` | A `%gra` continued onto a second line, and no `%mor` | E604 line 6 |
| `two-gra-without-mor.cha` | Two `%gra` tiers and no `%mor` | E604 line 6; E401 line 8 |
| `no-gra.cha` | No `%gra` and no `%mor` | nothing |
