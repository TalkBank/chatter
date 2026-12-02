# E733: %mod has fewer items than the utterance

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E733/README.md)

`%mod` gives each word's model (target) pronunciation, one item per word. Chatter reports E733 at the utterance when `%mod` has fewer items than it has words.

## The rule

- `%mod` has one item per word of the utterance; a pause counts as an item, and a group (`‹il y a›`) as one item.

## Why

Each `%mod` item is aligned with its word; a missing one misaligns the rest. By the maintainer's standing ruling, Chatter validates the Phon tiers natively by the Phon specification. CLAN CHECK accepts it; Chatter is stricter.

CHAT manual:
[Model Phonology](https://talkbank.org/0info/manuals/CHAT.html#Model_Phonology).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `mod-missing-a-word.cha` | Three words, two `%mod` items | E733 line 6 |
| `one-token-per-word.cha` | One `%mod` item per word | nothing |
