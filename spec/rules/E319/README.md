# E319: Unparsable line

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E319/README.md)

A line that is no header, main tier, dependent tier or continuation is reported as unparsable: the main parser as E316, the second parser by this code, E319, with E309.

## The rule

- Every line is a header, a main tier, a dependent tier or a continuation.

## Why

A line of no kind gives tools nothing to read. This is Chatter's decision, and CLAN CHECK rejects the same file (its error 2).

CHAT manual:
[Headers](https://talkbank.org/0info/manuals/CHAT.html#Headers).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `unparsable-line.cha` | `%%%broken line content here` | E316 line 7 |
