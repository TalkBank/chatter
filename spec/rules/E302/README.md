# E302: Speaker missing from the file's declarations

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E302/README.md)

E302 named a missing grammar node. The case it was written for, a main tier whose speaker code is not declared (`*ch` in a file declaring `CHI`), is reported as an undeclared speaker (E522 and E308).

## The rule

- Every speaker code is declared in `@Participants`.

## Why

An undeclared speaker is no participant of the file. This is Chatter's decision, and CLAN CHECK rejects the same file.

CHAT manual:
[Participants Header](https://talkbank.org/0info/manuals/CHAT.html#Participants_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `undeclared-lowercase-speaker.cha` | `*ch`, not a declared speaker | E522 line 6; E308 line 6 |
