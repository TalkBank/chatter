# E749: Comma glued to the next word

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E749/README.md)

A comma on the main tier follows its word and is followed by a space. Chatter reports E749 on the utterance for a comma with the next word, or a pause, written straight after it.

## The rule

- A comma is followed by a space.

## Why

Glued to the next word, the comma reads as part of it. This is Chatter's decision, and CLAN CHECK rejects the same file (its error 92).

CHAT manual:
[Separators](https://talkbank.org/0info/manuals/CHAT.html#Separators).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `comma-glued-to-the-next-word.cha` | `hey ,you` | E749 line 6 |
| `a-comma-glued-to-a-following-pause.cha` | `hello ,(.) world` (CHECK error 92) | E749 line 6 |
| `a-comma-then-a-space-then-a-pause.cha` | `hello , (.) world` | nothing |
