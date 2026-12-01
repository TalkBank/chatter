# E707: %mor terminator does not match the utterance

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E707/README.md)

`%mor` ends with the utterance's terminator. When the two disagree because one of them has no terminator at all, the line without one is reported as missing its terminator (E305), or as unparsable; E707 itself is not reported for these.

## The rule

- An utterance and its `%mor` end with the same terminator.

## Why

The terminator is analysed as the last item of `%mor`; a missing one shifts the alignment. This is Chatter's decision, and CLAN CHECK rejects the same files (its errors 21 and 140).

CHAT manual:
[Morphological Tier](https://talkbank.org/0info/manuals/CHAT.html#Morphological_Tier).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `utterance-terminator-missing.cha` | The utterance has no terminator, its `%mor` has one | E305 line 6 |
| `mor-terminator-missing.cha` | The utterance has a terminator, its `%mor` has none | E305 line 7 |
