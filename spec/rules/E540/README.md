# E540: Invalid @Time Duration

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E540/README.md)

`@Time Duration` gives the stretch of the recording the transcript
covers: one time, `HH:MM:SS`, or a range of two times of the same shape,
`HH:MM:SS-HH:MM:SS` or `HH:MM-HH:MM`. Each field has one or two
digits. Hours run to 23 and minutes and seconds to 59, except that a
range may end at `24:00` (or `24:00:00`), the end of the day. Chatter
reports E540 for any other form. An empty `@Time Duration` is empty
header content (E553).

## The rule

- One time `HH:MM:SS`, or a range of two times of the same shape.
- Hours to 23, minutes and seconds to 59; a range's end may also be
  exactly `24:00` or `24:00:00`.
- No lists (comma or semicolon), signs, fractions of a second, extra
  fields or trailing text.

## Why

Tools read this to place the transcript in its recording, so a value
must be one unambiguous time or range. A number too large for any field
is refused, never wrapped round to a small one. A range ending at
`24:00` covers a whole day, as ISO 8601 writes the end of a day, and
CLAN CHECK accepts it; the maintainer ruled on 2026-12-02 that Chatter
accepts it too, while a range starting at 24:00 stays illegal. CLAN
CHECK rejects most of the other values (its error 35) and accepts the
comma and semicolon lists, the trailing comma, a range starting at hour
24, and the empty header; Chatter is stricter there, by the
maintainer's ruling of 2026-12-02 (a form CHECK or common sense calls
illegal is illegal in Chatter) and, for the empty header, the E553
ruling.

CHAT manual:
[Time Duration Header](https://talkbank.org/0info/manuals/CHAT.html#Time_Duration_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `every-field-out-of-range.cha` | `99:99:99` | E540 line 6 |
| `huge-hour.cha` | An hour past every integer limit | E540 line 6 |
| `huge-second.cha` | A second past every integer limit | E540 line 6 |
| `huge-fraction-of-second.cha` | A fraction of a second, oversized | E540 line 6 |
| `minutes-and-seconds.cha` | `30:45`: only two fields outside a range | E540 line 6 |
| `four-fields.cha` | `23:59:59:00` | E540 line 6 |
| `plus-sign.cha` | `+0:00:00` | E540 line 6 |
| `letter-after-time.cha` | `23:59:59x` | E540 line 6 |
| `free-text.cha` | `not-a-time` | E540 line 6 |
| `two-times-with-comma.cha` | `00:01:00, 00:02:00` | E540 line 6 |
| `trailing-comma.cha` | `00:00:00,` | E540 line 6 |
| `two-times-with-semicolon.cha` | `00:00:00;01:30:00` | E540 line 6 |
| `semicolon-huge-first-hour.cha` | Two times joined by a semicolon, the first hour oversized | E540 line 6 |
| `semicolon-huge-last-second.cha` | Two times joined by a semicolon, the last second oversized | E540 line 6 |
| `range-start-hour-24.cha` | `24:00:00-23:59:59` | E540 line 6 |
| `range-end-minute-60.cha` | `00:00:00-23:60:00` | E540 line 6 |
| `range-mixing-shapes.cha` | `17:30-18:00:00`: two fields, then three | E540 line 6 |
| `range-huge-start-hour.cha` | A short range whose start hour is oversized | E540 line 6 |
| `range-huge-end-minute.cha` | A short range whose end minute is oversized | E540 line 6 |
| `short-range-start-hour-24.cha` | `24:00-23:59` | E540 line 6 |
| `short-range-ending-at-24.cha` | `00:00-24:00`: a short range ending at the end of the day | nothing |
| `range-ending-at-24.cha` | `00:00:00-24:00:00`: a range ending at the end of the day | nothing |
| `short-range-start-minute-60.cha` | `00:60-23:59` | E540 line 6 |
| `short-range-end-minute-60.cha` | `00:00-23:60` | E540 line 6 |
| `empty.cha` | Nothing after the tab: empty header content | E553 line 6 |
| `last-second-of-day.cha` | `23:59:59` | nothing |
| `last-second-of-day-target-child.cha` | `23:59:59`, with a target child declared | nothing |
| `range-of-whole-day.cha` | `00:00:00-23:59:59` | nothing |
| `short-range-single-digits.cha` | `0:0-23:59`: single digits in a short range | nothing |
| `three-digit-start-hours-in-a-range.cha` | `000:00-00:01`: a part of three digits | E540 line 6 |
