# E710: Unexpected %gra content

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E710/README.md)

Chatter reports E710 for a `%gra` head that is all digits but too large to be a word position, and reports an item written with the wrong separator as unparsable (E316).

## The rule

- `%gra` fields are separated by bars.
- A head is a word position or 0.

## Why

A head index points at a word; one beyond any possible word cannot be resolved. By the maintainer's standing ruling, CLAN CHECK is not the reference for `%mor` and `%gra`, which follow Universal Dependencies. CLAN CHECK accepts both files; Chatter is stricter.

CHAT manual:
[Grammatical Relations Tier](https://talkbank.org/0info/manuals/CHAT.html#GrammaticalRelations_Tier).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `hyphens-instead-of-bars.cha` | `1-2-SUBJ`: hyphens instead of bars | E316 line 8 |
| `head-too-large.cha` | A head of 20 digits | E710 line 8 |
