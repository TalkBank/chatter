# E323: Missing colon after the speaker

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E323/README.md)

A main tier's speaker code is followed by a colon. A line `*CHI hello .` is reported as unparsable: the main parser as E316, the second parser as E321. E323 names the fault; no parser reports it by that code.

## The rule

- A speaker code is followed by a colon.

## Why

Without the colon the line is no main tier. This is Chatter's decision, and CLAN CHECK rejects the same file (its error 2).

CHAT manual:
[The Main Line](https://talkbank.org/0info/manuals/CHAT.html#The_Main_Line).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `speaker-without-a-colon.cha` | `*CHI hello .` | E316 line 6 |
