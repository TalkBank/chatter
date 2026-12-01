# E515: Empty role field in @ID

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E515/README.md)

The eighth field of `@ID` repeats the participant's role from
`@Participants`. Chatter reports E515 when that field is empty in an
`@ID` that has all ten fields. (An `@ID` with fewer fields is not an
`@ID` line at all; see E505.)

## The rule

- The role field of `@ID` (its eighth field) is not empty.

## Why

The role is how analyses select speakers (the target child, the mother,
the investigator). An `@ID` without one cannot be selected by role. This
is Chatter's decision, and CLAN CHECK rejects the same lines (its errors
12 and 142).

CHAT manual:
[ID Header](https://talkbank.org/0info/manuals/CHAT.html#ID_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `empty-role.cha` | All ten fields, the role empty | E515 line 5 |
| `empty-role-in-full-id.cha` | Every other field filled in, the role empty | E515 line 5 |
| `role-filled-in.cha` | The role field filled in | nothing |
