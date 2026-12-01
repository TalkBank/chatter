# E301: Main tier with no speaker code

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E301/README.md)

A main tier starts with `*`, a speaker code and a colon. A line `*:` with no code is reported as unparsable: the main parser as E316, the second parser as E321. E301 names the fault; no parser reports it by that code.

## The rule

- A main tier names its speaker.

## Why

An utterance with no speaker belongs to no participant. This is Chatter's decision, and CLAN CHECK rejects the same file (its error 18).

CHAT manual:
[The Main Line](https://talkbank.org/0info/manuals/CHAT.html#The_Main_Line).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `declared-speaker-control.cha` | A declared speaker code is legal | nothing |
| `no-speaker-code.cha` | `*:` with no speaker code | E316 line 6 |
