# E550: Trailing comma in @Participants

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E550/README.md)

The entries of `@Participants` are separated by commas. Chatter reports
E550 when the list ends with a comma, a separator with nothing after it.

## The rule

- `@Participants` does not end with a comma.

## Why

A dangling comma promises another participant who is not there. This is
Chatter's decision, and CLAN CHECK rejects the same header (its error
100, "Commas at the end of PARTICIPANTS tier are not allowed").

CHAT manual:
[Participants Header](https://talkbank.org/0info/manuals/CHAT.html#Participants_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `trailing-comma.cha` | Two participants and a final comma | E550 line 4 |
| `no-trailing-comma.cha` | The same list without it | nothing |
