# E603: Invalid %tim tier

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E603/README.md)

`%tim` gives the clock time of an utterance: a time (`7:55`), a range of
times (`00:01:30-00:02:00`), or a time followed by a range. Chatter
reports E603 for anything else, including a range with an end or a start
that is not a time.

## The rule

- `%tim` holds clock times and ranges of clock times only.
- Both ends of a range are times.

## Why

`%tim` places an utterance in time when there is no media to link to, so
it must be read the same way by every tool. CLAN CHECK also rejects
the three malformed examples below (error 35). Chatter currently admits
numeric components without applying clock bounds or requiring matching
field counts in a range. CHECK rejects examples such as `25:00:00` and
`00:10-00:00:20`. It also rejects fractional seconds such as
`12:34.567`, which Chatter currently admits. CHECK treats a two-field
range as hours and minutes. Chatter currently reads those endpoints as
minutes and seconds.

CHAT manual:
[Timing Tier](https://talkbank.org/0info/manuals/CHAT.html#Timing_Tier).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `free-text.cha` | `afternoon session` | E603 line 7 |
| `range-start-not-a-time.cha` | `7:55 afternoon-00:02:00` | E603 line 7 |
| `range-end-not-a-time.cha` | `7:55 00:01:30-afternoon` | E603 line 7 |
| `time-and-range.cha` | `7:55 00:01:30-00:02:00` | nothing |
| `clock-placements.cha` | Time headers and utterance times in one recording, including a short time, bare seconds, and the last second of the day | nothing |
