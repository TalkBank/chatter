# E723: %gra with several ROOTs

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E723/README.md)

Chatter reports E723 when more than one `%gra` relation is labelled `ROOT`.

## The rule

- Exactly one `%gra` item is labelled `ROOT`.

## Why

A dependency tree has one root; two make it two trees. By the maintainer's standing ruling, CLAN CHECK is not the reference for `%mor` and `%gra`, which follow Universal Dependencies. CLAN CHECK accepts it; Chatter is stricter.

CHAT manual:
[Grammatical Relations Tier](https://talkbank.org/0info/manuals/CHAT.html#GrammaticalRelations_Tier).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `two-roots.cha` | Two relations labelled `ROOT` | E723 line 8 |
| `two-head-zero-roots.cha` | Two head-zero relations labelled `ROOT` | E723 line 8 |
| `one-root.cha` | One `ROOT` | nothing |
