# E705: %mor has fewer items than the utterance has words

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E705/README.md)

`%mor` has one item for each word of its utterance that takes part in alignment, a tag marker (`±`) included. Clitics joined by `~` belong to the item of the word they are part of. Chatter reports E705 on the utterance when `%mor` has fewer items than that.

## The rule

- `%mor` has as many items as the utterance has alignable words.

## Why

Each `%mor` item describes one word; with an item missing, every item after it describes the wrong word. This is Chatter's decision, and CLAN CHECK rejects the same files (its error 140).

CHAT manual:
[Morphological Tier](https://talkbank.org/0info/manuals/CHAT.html#Morphological_Tier).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `one-mor-item-missing.cha` | Three words and two `%mor` items | E705 line 6 |
| `tag-marker-without-a-mor-item.cha` | A tag marker `±` with no `%mor` item | E705 line 6 |
| `repeated-clitics-control.cha` | Four words, one with two clitics, and four items | nothing |
| `item-joined-as-a-post-clitic.cha` | The same, with one item joined to the one before by `~` | E705 line 14 |
