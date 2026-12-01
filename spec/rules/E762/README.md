# E762: Prefix marker alone or opening a word

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E762/README.md)

The prefix marker `#` ends a bound prefix written as its own word, as in Hebrew `ha# kelev`. Chatter reports E762 on the utterance for a `#` that is a word by itself or that opens a word, in any language. Whether a language uses the marker is E763.

## The rule

- `#` ends a word that has material before it.

## Why

A marker with nothing before it marks no prefix. This is Chatter's decision, and CLAN CHECK rejects the same files (its error 11).

CHAT manual:
[Separated Prefix](https://talkbank.org/0info/manuals/CHAT.html#Separated_Prefix).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `marker-alone.cha` | `the # dog` | E762 line 6 |
| `marker-opening-a-word.cha` | `#dog` | E762 line 6 |
| `marker-alone-in-hebrew.cha` | `ha# # kelev`: a lone `#` in Hebrew too | E762 line 6 |
