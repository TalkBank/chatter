# E541: Invalid @Time Start

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E541/README.md)

`@Time Start` gives where the transcript starts in its recording, as
`HH:MM:SS` (hours 0 to 23) or `MM:SS`, each part one or two digits and the
minutes and seconds 0 to 59. Chatter reports E541 for any other form:
a value out of range, a single number, fractions of a second, or
anything after a complete time. An empty `@Time Start` is empty header
content (E553).

## The rule

- `@Time Start` is `HH:MM:SS` or `MM:SS`, with hours to 23 and minutes
  and seconds to 59. Each field has one or two digits.
- No fractions of a second and nothing after the time.

## Why

Tools align the transcript with its recording from this offset, so it
must be one unambiguous time. These are the current implementation's
limits. CLAN CHECK rejects malformed shapes and out-of-range minutes
and seconds (its error 35), but accepts hour 24, which Chatter currently
refuses. CHECK also accepts the empty header, which Chatter refuses as
E553.

CHAT manual:
[Time Start Header](https://talkbank.org/0info/manuals/CHAT.html#Time_Start_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `out-of-range-25-00-00.cha` | `25:00:00`: hour past 23 | E541 line 6 |
| `out-of-range-00-60-00.cha` | `00:60:00`: minute past 59 | E541 line 6 |
| `out-of-range-00-00-60.cha` | `00:00:60`: second past 59 | E541 line 6 |
| `out-of-range-60-00.cha` | `60:00`: minute past 59 | E541 line 6 |
| `out-of-range-00-60.cha` | `00:60`: second past 59 | E541 line 6 |
| `one-number.cha` | `45` | E541 line 6 |
| `three-digit-seconds.cha` | `00:000`: a part of three digits | E541 line 6 |
| `hours-with-milliseconds.cha` | `01:23:45.678` | E541 line 6 |
| `minutes-with-milliseconds.cha` | `23:45.678` | E541 line 6 |
| `letter-after-time.cha` | `23:59:59x` | E541 line 6 |
| `free-text.cha` | `not-a-time` | E541 line 6 |
| `empty.cha` | Nothing after the tab: empty header content | E553 line 6 |
| `valid-00-00.cha` | `00:00` | nothing |
| `valid-59-59.cha` | `59:59` | nothing |
| `valid-23-59-59.cha` | `23:59:59` | nothing |
