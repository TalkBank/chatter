# E517: Invalid @ID age

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E517/README.md)

The fourth field of `@ID` gives the participant's age as years, a
semicolon, two-digit months and a period, then two-digit days:
`2;06.05`. Days may be omitted (`2;06.`), or months and days together
(`2;`). Chatter reports E517 for any other form.

## The rule

- `Y;MM.DD`, `Y;MM.` or `Y;`, digits only.
- Months and days have two digits (`06`, not `6`), and a month is
  followed by its period.

## Why

Ages are compared and computed across corpora, which works only with one
spelling for each age. This is Chatter's decision, and CLAN CHECK rejects
the same values (its errors 34 and 153).

CHAT manual:
[ID Header](https://talkbank.org/0info/manuals/CHAT.html#ID_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `one-digit-month-no-period.cha` | `3;0` | E517 line 5 |
| `two-digit-month-no-period.cha` | `2;06`: a month without its period | E517 line 5 |
| `one-digit-month.cha` | `3;0.15` | E517 line 5 |
| `one-digit-day.cha` | `3;06.5` | E517 line 5 |
| `period-instead-of-semicolon.cha` | `2.6` | E517 line 5 |
| `no-years.cha` | `;06.05` | E517 line 5 |
| `no-month-before-period.cha` | `2;.05` | E517 line 5 |
| `letter-years.cha` | `x;06.05` | E517 line 5 |
| `letter-month.cha` | `2;x.05` | E517 line 5 |
| `letter-day.cha` | `2;06.x` | E517 line 5 |
| `letter-month-no-period.cha` | `2;x` | E517 line 5 |
| `years-months-and-days.cha` | `2;06.05` | nothing |
| `years-and-months.cha` | `2;06.`: days omitted | nothing |
| `years-only.cha` | `2;`: months and days omitted | nothing |
