# E714: %pho has fewer items than the utterance

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E714/README.md)

`%pho` transcribes each word of the utterance as it was pronounced, one item per word. Chatter reports E714 at the utterance when `%pho` has fewer items than it has words.

## The rule

- The tier has one item per word of the utterance; a pause counts as an item, and a group (`‹il y a›`) as one item.

## Why

Each `%pho` item is aligned with its word; a missing one shifts every alignment after it. By the maintainer's standing ruling, Chatter validates the Phon tiers natively by the Phon specification. CLAN CHECK accepts these files; Chatter is stricter.

CHAT manual:
[Phonology Tier](https://talkbank.org/0info/manuals/CHAT.html#Phonology_Tier).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `pho-missing-a-word.cha` | Three words, two `%pho` items | E714 line 6 |
| `group-with-a-word-missing.cha` | A group and a pause, the last word's item missing | E714 line 6 |
| `one-token-per-word.cha` | One `%pho` item per word | nothing |
| `group-and-pause-one-position-each.cha` | A group and a pause, each one `%pho` item | nothing |
