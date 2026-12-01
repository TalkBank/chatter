# E545: Invalid @Birth of date

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E545/README.md)

`@Birth of` gives a date as `DD-MMM-YYYY`: two digits, the month's
three-letter English abbreviation in capitals, and four digits
(`01-JAN-2024`). Chatter reports E545 for any other form.

## The rule

- The date is `DD-MMM-YYYY`, the month in capitals (`JAN` to `DEC`).
- No signs, no numeric months, no two-digit years, no free text.

## Why

Ages are computed from this date, so it must be read the same way by
every tool. This is Chatter's decision, and CLAN CHECK rejects the same
dates (its error 34).

CHAT manual:
[Birth Header](https://talkbank.org/0info/manuals/CHAT.html#Birth_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `lowercase-month.cha` | `15-jan-2024` | E545 line 6 |
| `numeric-month.cha` | `15-01-2024` | E545 line 6 |
| `two-digit-year.cha` | `15-JAN-24` | E545 line 6 |
| `free-text.cha` | `last Tuesday` | E545 line 6 |
| `plus-sign-on-day.cha` | `+1-JAN-2024` | E545 line 6 |
| `plus-sign-on-year.cha` | `01-JAN-+024` | E545 line 6 |
| `day-month-year.cha` | `01-JAN-2024` | nothing |
