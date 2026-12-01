# E538: Unsupported @Recording Quality value

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E538/README.md)

`@Recording Quality` rates the recording from `1` (worst) to `5` (best).
Chatter reports E538 for any other value, including a number outside the
range or a decimal.

## The rule

- `@Recording Quality` is one of `1`, `2`, `3`, `4` or `5`.

## Why

The rating lets users choose recordings fit for an analysis, which works
only on one scale. This is Chatter's decision, and CLAN CHECK rejects the
same values (its error 11).

CHAT manual:
[Recording Quality Header](https://talkbank.org/0info/manuals/CHAT.html#Recording_Quality_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `unknown-word.cha` | `badquality` | E538 line 6 |
| `zero.cha` | `0` | E538 line 6 |
| `six.cha` | `6` | E538 line 6 |
| `decimal-one.cha` | `1.0` | E538 line 6 |
| `value-1.cha` | `1` | nothing |
| `value-2.cha` | `2` | nothing |
| `value-3.cha` | `3` | nothing |
| `value-4.cha` | `4` | nothing |
| `value-5.cha` | `5` | nothing |
