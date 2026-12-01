# E719: %sin has more items than the utterance

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E719/README.md)

Chatter reports E719 at the utterance when `%sin` has more items than it has words.

## The rule

- `%sin` has one item per word.

## Why

An extra gesture has no word to align with. This is Chatter's decision. CLAN CHECK accepts it; Chatter is stricter.

CHAT manual:
[Sign Tier](https://talkbank.org/0info/manuals/CHAT.html#Sign_Tier).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `sin-with-an-extra-word.cha` | Two words, three `%sin` items | E719 line 6 |
| `one-token-per-word.cha` | One `%sin` item per word | nothing |
