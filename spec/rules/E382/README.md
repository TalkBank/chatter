# E382: `%mor` parse error

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E382/README.md)

E382 named a `%mor` tier that does not parse. A malformed `%mor` item is reported by the rules that own it: the `%mor` recovery verdict (E702) and the unparsable content (E316).

## The rule

- No transcript reports E382; a malformed `%mor` item reports E702 and E316.

## Why

A named rule tells the transcriber what to fix. CLAN CHECK rejects the same files (its errors 11, 65 and 80).

CHAT manual:
[Morphological Tier](https://talkbank.org/0info/manuals/CHAT.html#Morphological_Tier).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `an-item-with-no-part-of-speech.cha` | `\|hello`: an item with no part of speech | E702 line 7; E316 line 7 |
| `an-item-with-no-separator.cha` | An item with no `\|` separator | E702 line 7; E316 line 7 |
| `an-item-with-an-empty-stem.cha` | An item with an empty stem | E702 line 7; E316 line 7 |
| `a-well-formed-mor.cha` | A well-formed `%mor` tier | nothing |
