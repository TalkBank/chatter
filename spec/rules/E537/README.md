# E537: Unsupported @Number value

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E537/README.md)

`@Number` says how many people take part: `1` to `5`, `more`, or
`audience`. Chatter reports E537 for any other value, including a number
outside that range or a capitalised `More`.

## The rule

- `@Number` is `1`, `2`, `3`, `4`, `5`, `more` or `audience`, spelled
  exactly.

## Why

The value sorts transcripts by the size of the interaction, which works
only with one spelling for each size. This is Chatter's decision, and CLAN
CHECK rejects the same values (its error 11).

CHAT manual:
[Number Header](https://talkbank.org/0info/manuals/CHAT.html#Number_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `unknown-word.cha` | `badnumber` | E537 line 6 |
| `zero.cha` | `0` | E537 line 6 |
| `six.cha` | `6` | E537 line 6 |
| `capitalised-more.cha` | `More` | E537 line 6 |
| `value-1.cha` | `1` | nothing |
| `value-2.cha` | `2` | nothing |
| `value-3.cha` | `3` | nothing |
| `value-4.cha` | `4` | nothing |
| `value-5.cha` | `5` | nothing |
| `value-more.cha` | `more` | nothing |
| `value-audience.cha` | `audience` | nothing |
