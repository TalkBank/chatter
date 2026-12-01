# E325: Unexpected line

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E325/README.md)

A line that starts like no kind of line (`@@@unexpected content`) is reported as unparsable: the main parser as E316 on that line and the dependent tier after it, the second parser as an unknown header (E525) and E319. E325 names the fault; no parser reports it by that code.

## The rule

- Every line is a header, a main tier, a dependent tier or a continuation.

## Why

A line of no kind gives tools nothing to read. This is Chatter's decision, and CLAN CHECK rejects the same file (its error 17).

CHAT manual:
[Headers](https://talkbank.org/0info/manuals/CHAT.html#Headers).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `unexpected-line.cha` | `@@@unexpected content` before a `%mor` tier | E316 line 7; E316 line 8 |
