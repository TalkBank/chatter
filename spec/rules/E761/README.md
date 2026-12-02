# E761: %gra relation not in Universal Dependencies

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E761/README.md)

A `%gra` relation label is a head, optionally followed by language-specific subtypes after `-` (`NSUBJ`, `NSUBJ-PASS`). The head is one of the 37 Universal Dependencies relations; the subtypes are open. Chatter reports E761 on `%gra` for a label whose head is not one of them.

## The rule

- A `%gra` relation's head is a Universal Dependencies relation.

## Why

Analyses of the dependency structure read the relation names; a misspelled one (`PUNCTT`) reaches every one of them unnoticed. By the maintainer's standing ruling, CLAN CHECK is not the reference for `%mor` and `%gra`, which follow Universal Dependencies. CLAN CHECK accepts these files; Chatter is stricter.

CHAT manual:
[Grammatical Relations Tier](https://talkbank.org/0info/manuals/CHAT.html#GrammaticalRelations_Tier).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `punctt.cha` | `PUNCTT` for `PUNCT` | E761 line 8 |
| `iob.cha` | `IOB` for `IOBJ` | E761 line 8 |
| `subj.cha` | `SUBJ`, not a Universal Dependencies relation | E761 line 8 |
| `universal-head-with-subtypes-control.cha` | `NSUBJ-CUSTOM-PART` | nothing |
| `misspelled-head-with-subtypes.cha` | `NSUBJJ-CUSTOM-PART` | E761 line 8 |
