# E231: Unbalanced shortening

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E231/README.md)

E231 named a shortening opened with `(` and never closed. The parser reaches such a word first: before a space it is unparsable content (E316), and before a terminator glued to it a required element is missing (E342).

## The rule

- No transcript reports E231; an unclosed shortening is E316 or E342.

## Why

A shortening marks the sounds left out of a word; without its close the reader cannot tell which. CLAN CHECK rejects the same files (its error 55).

CHAT manual:
[Shortenings](https://talkbank.org/0info/manuals/CHAT.html#Shortenings).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `an-unclosed-shortening.cha` | `hel(o`: an unclosed shortening before a space | E316 line 6 |
| `unclosed-shortening-before-a-glued-terminator-missing-token.cha` | An unclosed shortening before a glued terminator | E342 line 6 |
