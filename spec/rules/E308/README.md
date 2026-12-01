# E308: Speaker not in @Participants

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E308/README.md)

Every main-tier speaker code is declared in `@Participants`. Chatter reports an utterance whose speaker is not declared as E308, with E522 for the same fact.

## The rule

- A main-tier speaker is declared in `@Participants`.

## Why

An undeclared speaker is no participant of the file. This is Chatter's decision, and CLAN CHECK rejects the same files (its error 18).

CHAT manual:
[Participants Header](https://talkbank.org/0info/manuals/CHAT.html#Participants_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `declared-speaker-control.cha` | A main-tier speaker declared in Participants is legal | nothing |
| `lowercase-speaker-not-declared.cha` | `*ch` where `CHI` is declared | E522 line 6; E308 line 6 |
| `speaker-not-in-participants.cha` | A speaker missing from `@Participants` | E522 line 6; E308 line 6 |
