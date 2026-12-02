# E724: %gra has a cycle

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E724/README.md)

Each `%gra` relation names a word and its head; following heads from any word reaches the root (head `0`). Chatter reports E724 on `%gra` when the heads form a cycle. A relation headed by itself is a cycle unless it is the `ROOT`. Every relation counts, including both relations of a repeated index (E721).

## The rule

- Following heads from every word reaches the root without returning to a word already passed.

## Why

A dependency structure is a tree; with a cycle, some words have no path to the root and the analysis is not a structure at all. By the maintainer's standing ruling, CLAN CHECK is not the reference for `%mor` and `%gra`, which follow Universal Dependencies. CLAN CHECK accepts these files; Chatter is stricter.

CHAT manual:
[Grammatical Relations Tier](https://talkbank.org/0info/manuals/CHAT.html#GrammaticalRelations_Tier).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `two-word-cycle.cha` | Word 1 headed by 2 and 2 by 1 | E724 line 8 |
| `cycle-through-a-comma.cha` | Word 1 headed by 3 and 3 by 1 | E724 line 8 |
| `root-headed-by-a-word.cha` | The `ROOT` headed by a word that is headed by it | E724 line 8 |
| `chain-to-the-root-control.cha` | Every word reaches head `0` | nothing |
| `self-headed-root-control.cha` | A `ROOT` headed by itself | nothing |
| `self-headed-non-root.cha` | A `DEP` headed by itself | E724 line 8 |
| `repeated-index-root-first.cha` | A word given a `ROOT` relation and then a cyclic one | E724 line 8; E721 line 8 |
| `repeated-index-cycle-first.cha` | The same, cyclic relation first | E724 line 8; E721 line 8 |
| `repeated-acyclic-edges.cha` | A word given the same relation twice, with no cycle | E721 line 8 |
| `cycle-beside-a-root.cha` | A root, and two other words heading each other | E724 line 8 |
