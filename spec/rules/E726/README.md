# E726: %phosyl count differs from %pho

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E726/README.md)

`%phosyl` syllabifies each word of `%pho`. Chatter reports E726 on `%phosyl` when its count differs from `%pho`'s.

## The rule

- `%phosyl` has one item per `%pho` word.

## Why

Syllabification is aligned with the actual pronunciation word by word. By the maintainer's standing ruling, Chatter validates the Phon tiers natively by the Phon specification. CLAN CHECK accepts it; Chatter is stricter.

CHAT manual:
[Phonology Tier](https://talkbank.org/0info/manuals/CHAT.html#Phonology_Tier).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `phosyl-missing-a-word.cha` | Two `%pho` words, one `%phosyl` item | E726 line 9 |
