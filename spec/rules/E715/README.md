# E715: %pho has more items than the utterance

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E715/README.md)

Chatter reports E715 at the utterance when `%pho` has more items than it has words.

## The rule

- The tier has one item per word of the utterance; a pause counts as an item, and a group (`‹il y a›`) as one item.

## Why

An extra `%pho` item has no word to align with, and shifts the alignment of the words before it. By the maintainer's standing ruling, Chatter validates the Phon tiers natively by the Phon specification. CLAN CHECK accepts it; Chatter is stricter.

CHAT manual:
[Phonology Tier](https://talkbank.org/0info/manuals/CHAT.html#Phonology_Tier).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `pho-with-an-extra-word.cha` | Two words, three `%pho` items | E715 line 6 |
| `one-token-per-word.cha` | One `%pho` item per word | nothing |
| `pause-inside-a-group.cha` | A pause inside a group, one item as outside a group | nothing |
