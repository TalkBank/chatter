# E330: Tree traversal error (unreachable)

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E330/README.md)

E330 is reserved for a failure while walking the parse tree, and no CHAT input reaches it. Its examples are the malformed tiers that might be expected to: each is reported by the rule that owns it (an unparsable line, E316; a malformed `%mor` item, E702; a bad `%gra` index, E708 or E709; an empty tier, E756), while the healthy tiers beside it are kept.

## The rule

- Each malformed tier is reported by its own rule, and its neighbours are kept.

## Why

One rule per fault keeps the report actionable. This is Chatter's decision. CLAN CHECK rejects most of these files and accepts the `%gra` index ones; Chatter is stricter there.

CHAT manual:
[Dependent Tiers](https://talkbank.org/0info/manuals/CHAT.html#DependentTiers).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-closed-retrace-group.cha` | A closed retrace group | nothing |
| `a-comment-body-beginning-with-a-bare-bullet-opener.cha` | A comment body beginning with a bare bullet opener | E316 line 17 |
| `a-missing-gra-index-beside-healthy-mor.cha` | A missing GRA index beside healthy MOR | E316 line 16; E316 line 16 |
| `a-mor-item-without-its-pos-separator-between-healthy-tiers.cha` | A MOR item without its POS separator between healthy tiers | E702 line 15; E316 line 15 |
| `a-mor-item-without-its-stem-between-healthy-tiers.cha` | A MOR item without its stem between healthy tiers | E702 line 15; E316 line 15 |
| `a-nonnumeric-gra-index-creates-native-error-recovery.cha` | A nonnumeric GRA index creates native ERROR recovery | E316 line 16; E316 line 16 |
| `a-tier-body-that-opens-with-a-bare-bullet-delimiter.cha` | A tier body that opens with a bare bullet delimiter | E316 line 7 |
| `a-translation-body-beginning-with-a-bare-bullet-opener.cha` | A translation body beginning with a bare bullet opener | E316 line 18 |
| `a-user-defined-body-beginning-with-a-bare-bullet-opener.cha` | A user-defined body beginning with a bare bullet opener | E316 line 19 |
| `a-zero-gra-index-followed-by-an-intact-relation.cha` | A zero GRA index followed by an intact relation | E709 line 16; E316 line 16 |
| `an-empty-comment-keeps-parsed-provenance-until-validation.cha` | An empty comment keeps parsed provenance until validation | E756 line 17 |
| `an-empty-user-defined-tier-keeps-its-label-until-validation.cha` | An empty user-defined tier keeps its label until validation | E756 line 19 |
| `an-overflowing-gra-index-followed-by-an-intact-relation.cha` | An overflowing GRA index followed by an intact relation | E708 line 16; E316 line 16 |
| `complete-dependent-tier-composition-control.cha` | Complete dependent-tier composition control | nothing |
| `insert-a-bare-bullet-opener-only-in-the-comment-body.cha` | Insert a bare bullet opener only in the comment body | E316 line 8 |
| `insert-a-bare-bullet-opener-only-in-the-user-defined-body.cha` | Insert a bare bullet opener only in the user-defined body | E316 line 9 |
| `unclosed-group-delimiter.cha` | `<hello [/] .`: an unclosed group | E316 line 6 |
| `valid-text-in-all-three-free-text-body-dispatch-families.cha` | Valid text in all three free-text body dispatch families | nothing |
| `a-user-defined-label-with-a-colon-and-a-bare-bullet-opener.cha` | `%xnot:e:` followed by a bare bullet opener | E316 line 8; E316 line 8 |
