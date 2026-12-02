# E720: %gra relation count differs from %mor

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E720/README.md)

`%gra` has one relation for each `%mor` word: each item, each clitic joined by `~`, and the terminator. Chatter reports E720 on `%mor` when `%gra` has more relations or fewer.

## The rule

- `%gra` has as many relations as `%mor` has words, counting clitics and the terminator.

## Why

Each relation attaches one word of `%mor` to its head; with a count that differs, relations attach to the wrong words. By the maintainer's standing ruling, CLAN CHECK is not the reference for `%mor` and `%gra`, which follow Universal Dependencies. CLAN CHECK accepts these files; Chatter is stricter.

CHAT manual:
[Grammatical Relations Tier](https://talkbank.org/0info/manuals/CHAT.html#GrammaticalRelations_Tier).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `one-relation-extra.cha` | Three items and a terminator, five relations | E720 line 7 |
| `clitic-control.cha` | `it's a cookie .`: five words in `%mor`, five relations | nothing |
| `clitic-terminator-relation-missing.cha` | The terminator's relation missing | E720 line 8 |
| `clitic-terminator-relation-doubled.cha` | One relation too many for the terminator | E720 line 8 |
| `clitic-two-relations-missing.cha` | A word's and the terminator's relations missing | E720 line 8 |
| `clitic-relation-extra.cha` | `she'll sing .` with five relations for four words | E720 line 7 |
| `short-tier-with-bad-heads.cha` | Three relations for four words, one of them headed by itself | E720 line 7; E724 line 8 |
| `repeated-clitics-control.cha` | Seven words, counting two clitics and the terminator, seven relations | nothing |
| `post-clitic-removed-relation-kept.cha` | A clitic removed from `%mor` and its relation kept | E720 line 15 |
| `post-clitic-relation-removed.cha` | A clitic's relation removed | E720 line 15 |
| `relation-after-the-terminator.cha` | An extra relation after the terminator's | E720 line 15 |
