# E361: Invalid timestamp

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E361/README.md)

E361 named a bullet whose times are not numbers. The bullet grammar takes only digits around its underscore, so such a bullet never reads as a bullet: it is unparsable content (E316), and the `@Media` then has no timing to link (E544).

## The rule

- A bullet's start and end are decimal milliseconds; anything else is unparsable (E316).

## Why

A bullet that is not two numbers times nothing. CLAN CHECK accepts the non-numeric bullet; Chatter is stricter.

CHAT manual:
[Audio and Video Time Marks](https://talkbank.org/0info/manuals/CHAT.html#Audio_and_Video_Time_Marks).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-bullet-whose-times-are-not-numbers.cha` | A bullet of letters, not numbers | E316 line 7; E544 line 6 |
| `a-numeric-bullet.cha` | A bullet of two numbers | nothing |
