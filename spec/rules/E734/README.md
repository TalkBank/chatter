# E734: %mod has more items than the utterance

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E734/README.md)

Chatter reports E734 at the utterance when `%mod` has more items than it has words.

## The rule

- `%mod` has one item per word of the utterance; a pause counts as an item, and a group (`‹il y a›`) as one item.

## Why

An extra `%mod` item has no word to align with. By the maintainer's standing ruling, Chatter validates the Phon tiers natively by the Phon specification. CLAN CHECK accepts it; Chatter is stricter.

CHAT manual:
[Model Phonology](https://talkbank.org/0info/manuals/CHAT.html#Model_Phonology).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `mod-with-an-extra-word.cha` | Two words, three `%mod` items | E734 line 6 |
| `one-token-per-word.cha` | One `%mod` item per word | nothing |
| `pause-inside-a-group.cha` | A pause inside a group, one item as outside a group | nothing |
