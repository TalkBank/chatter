# E748: Leading zero in a bullet time

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E748/README.md)

A bullet's start and end are written as plain numbers of milliseconds: `0`, or a number with no leading zero. Chatter reports E748 on the utterance for each time with a leading zero. A time too large to read is E360, and no leading-zero finding is made for it.

## The rule

- A bullet time is `0` or has no leading zero.

## Why

One number, one spelling: tools that compare or sort bullets as text otherwise disagree with those that read them as numbers. By an existing maintainer ruling (2026-11-25), a bullet in a user-defined tier's text is a media bullet, checked as in `%com`, and CLAN CHECK rejects the same files (its error 90), except a bullet in a user-defined tier such as `%xnote`, whose text CHECK does not read for bullets.

CHAT manual:
[Media Linking](https://talkbank.org/0info/manuals/CHAT.html#Media_Linking).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `start-with-a-leading-zero.cha` | `012_200` | E748 line 7 |
| `end-with-a-leading-zero.cha` | `100_0120` | E748 line 7 |
| `bare-zero-control.cha` | `0_200` | nothing |
| `both-with-leading-zeros.cha` | `012_0200` | E748 line 7; E748 line 7 |
| `end-too-large.cha` | An end too large to read, after a start with a leading zero | E360 line 7; E360 line 7 |
| `a-leading-zero-in-a-user-defined-tier-bullet.cha` | `1000_02000` in `%xnote` text: a bullet in a user-defined tier is a media bullet, as in `%com` (CHECK reads the tier as text and accepts it; Chatter is stricter) | E748 line 7 |
| `a-user-defined-tier-bullet-without-a-leading-zero.cha` | `1000_2000` in `%xnote` text | nothing |
