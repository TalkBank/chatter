# E518: Invalid @Date

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E518/README.md)

`@Date` gives the day of the recording as `DD-MMM-YYYY`: a two-digit day
from 01 to 31, the month's three-letter English abbreviation in capitals
(`JAN` to `DEC`), and a four-digit year (`01-JAN-2024`). Chatter reports
E518 for any other form.

## The rule

- `DD-MMM-YYYY`, separated by hyphens.
- The day is two digits, 01 to 31; the month is `JAN`, `FEB`, `MAR`,
  `APR`, `MAY`, `JUN`, `JUL`, `AUG`, `SEP`, `OCT`, `NOV` or `DEC`; the
  year is four digits.
- No signs, no spelled-out or lower-case months, nothing after the year.

## Why

Recording dates are compared and used to compute ages, so every
transcript must write them the same way. The maintainer ruled it illegal on 2026-12-02 (a form CLAN CHECK or common sense calls illegal is illegal in Chatter), and
CLAN CHECK rejects the same dates (its error 34), except that it accepts
day 32 and whitespace after the year; Chatter is stricter there.

CHAT manual:
[Date Header](https://talkbank.org/0info/manuals/CHAT.html#Date_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `one-digit-day.cha` | `1-JAN-2024` | E518 line 6 |
| `letters-for-day.cha` | `XX-JAN-2024` | E518 line 6 |
| `day-32.cha` | `32-JAN-2024` | E518 line 6 |
| `plus-sign-on-day.cha` | `+1-JAN-2024` | E518 line 6 |
| `lowercase-month.cha` | `01-jan-2024` | E518 line 6 |
| `spelled-out-month.cha` | `01-January-2025` | E518 line 6 |
| `unknown-month.cha` | `01-ABC-2024` | E518 line 6 |
| `letter-in-year.cha` | `01-JAN-20x4` | E518 line 6 |
| `plus-sign-on-year.cha` | `01-JAN-+024` | E518 line 6 |
| `letter-after-date.cha` | `01-JAN-2024x` | E518 line 6 |
| `trailing-space-after-year.cha` | `04-JAN-2020 `, a space after the year (CHECK accepts it; Chatter is stricter) | E518 line 6 |
| `slashes.cha` | `01/01/2024` | E518 line 6 |
| `january.cha` | `01-JAN-2024` | nothing |
| `february.cha` | `01-FEB-2024` | nothing |
| `april.cha` | `01-APR-2024` | nothing |
| `may.cha` | `01-MAY-2024` | nothing |
| `august.cha` | `01-AUG-2024` | nothing |
| `september.cha` | `01-SEP-2024` | nothing |
| `october.cha` | `01-OCT-2024` | nothing |
| `november.cha` | `01-NOV-2024` | nothing |
| `december.cha` | `01-DEC-2024` | nothing |
