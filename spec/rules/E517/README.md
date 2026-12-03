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
- Months are 0 to 11 and days 0 to 30 (maintainer ruling, 2026-12-03:
  "Months 0-11, days 0-30").

## Why

Ages are compared and computed across corpora, which works only with one
spelling for each age. This is Chatter's decision, and CLAN CHECK rejects
the same spellings (its errors 34 and 153). An age's months are the whole
months past its years and its days the days past its months, so a month
of 12 or a day of 31 is a year or a month not carried over. CHECK accepts
months up to 12 and days up to 39; Chatter is stricter there, by the
ruling above (recorded in `spec/check-divergences.toml`).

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
| `month-twelve.cha` | `2;12.`: a month past 11 | E517 line 5 |
| `month-forty-five.cha` | `2;45.` | E517 line 5 |
| `day-thirty-one.cha` | `2;06.31`: a day past 30 | E517 line 5 |
| `day-forty-five.cha` | `2;06.45` | E517 line 5 |
| `month-eleven.cha` | `2;11.`: the largest month | nothing |
| `day-thirty.cha` | `2;06.30`: the largest day | nothing |
| `zero-years-zero-months.cha` | `0;00.` | nothing |
| `zero-months-and-days.cha` | `2;00.00` | nothing |
| `years-months-and-days.cha` | `2;06.05` | nothing |
| `years-and-months.cha` | `2;06.`: days omitted | nothing |
| `years-only.cha` | `2;`: months and days omitted | nothing |
