# E722: %gra without a ROOT

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E722/README.md)

Every `%gra` has exactly one relation labelled `ROOT`, the one whose head is 0. Chatter reports E722 when there is none, including when an item has head 0 but another label.

## The rule

- One `%gra` item is labelled `ROOT`.

## Why

The root anchors the dependency tree; without one the tree has no top. By the maintainer's standing ruling, CLAN CHECK is not the reference for `%mor` and `%gra`, which follow Universal Dependencies. CLAN CHECK accepts both violations; Chatter is stricter.

CHAT manual:
[Grammatical Relations Tier](https://talkbank.org/0info/manuals/CHAT.html#GrammaticalRelations_Tier).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `no-root.cha` | No `ROOT` relation | E722 line 8 |
| `head-zero-without-root-label.cha` | Head 0 on a relation labelled `NSUBJ` | E722 line 8 |
| `nonsequential-rootless.cha` | Acyclic heads with no `ROOT` and out-of-order dependent indices | E722 line 8; E721 line 8 |
| `one-root.cha` | One `ROOT` | nothing |
