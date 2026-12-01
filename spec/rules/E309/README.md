# E309: Unexpected syntax

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E309/README.md)

E309 named syntax the grammar did not expect. The case it was written for, a prefix marker standing alone, is the prefix-marker position rule (E762).

## The rule

- The prefix marker ends a word with material before it (E762).

## Why

A lone marker marks nothing. This is Chatter's decision, and CLAN CHECK rejects the same file.

CHAT manual:
[Separated Prefix](https://talkbank.org/0info/manuals/CHAT.html#Separated_Prefix).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `marker-alone.cha` | `the # dog`: a lone prefix marker | E762 line 6 |
