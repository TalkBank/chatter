# E706: %mor has more items than the utterance has words

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E706/README.md)

`%mor` has one item for each word of its utterance that takes part in alignment. Pauses, events and retraced words do not take part, and clitics joined by `~` belong to the item of their word. Chatter reports E706 on the utterance when `%mor` has more items than that.

## The rule

- `%mor` has as many items as the utterance has alignable words.

## Why

Each `%mor` item describes one word; with an extra item, every item after it describes the wrong word. This is Chatter's decision, and CLAN CHECK rejects the same files (its error 140).

CHAT manual:
[Morphological Tier](https://talkbank.org/0info/manuals/CHAT.html#Morphological_Tier).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `one-mor-item-extra.cha` | Two words and three `%mor` items | E706 line 6 |
| `retraced-word-given-a-mor-item.cha` | A `%mor` item for a word retraced with `[/]` | E706 line 6 |
| `event-given-a-mor-item.cha` | A `%mor` item for the event `&=laugh` | E706 line 6 |
| `pause-given-a-mor-item.cha` | A `%mor` item for the pause `(.)` | E706 line 6 |
| `repeated-clitics-control.cha` | Four words, one with two clitics, and four items | nothing |
| `post-clitic-split-off.cha` | The same, with the first clitic written as its own item | E706 line 14 |
