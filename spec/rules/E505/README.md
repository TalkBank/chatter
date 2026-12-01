# E505: Invalid @ID format

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E505/README.md)

An `@ID` line has ten fields separated by `|`: language, corpus, speaker
code, age, sex, group, socioeconomic status, role, education and custom.
Any field may be empty, but all ten must be there. A line with fewer
fields cannot be read as an `@ID` at all, so Chatter reports it as an
unparsable line (E316) on the `@ID`, rather than as E505. The participant
it was meant to describe is then left without an `@ID`, reported as E522 on
the `@Participants` line.

## The rule

- `@ID` has exactly ten `|`-separated fields; empty fields are allowed.
- A shorter `@ID` is reported as E316 on its own line, and E522 for the
  participant it fails to describe.
- An `@ID` with all ten fields parses whatever they hold; its fields are
  then judged one by one (E510, E511, E515, E532, E546).

## Why

Every program that reads `@ID` finds a field by its position. A line with
missing fields shifts every field after the gap, so the age could be read
as a sex and the role as an education level. Refusing the line is the only
way not to misread it. This is Chatter's decision, and CLAN CHECK rejects
the same lines (its error 143).

CHAT manual:
[ID Header](https://talkbank.org/0info/manuals/CHAT.html#ID_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `id-with-two-fields.cha` | `@ID` with only the language and corpus | E316 line 5; E522 line 4 |
| `id-with-trailing-separators.cha` | `@ID` with three fields and trailing separators | E316 line 5; E522 line 4 |
| `id-with-four-fields.cha` | `@ID` with four fields, the language empty | E316 line 5; E522 line 4 |
| `id-with-nine-fields.cha` | `@ID` with nine fields: one separator missing, the role among the empty fields | E316 line 5; E522 line 4 |
| `id-with-ten-fields.cha` | All ten fields, most of them empty | nothing |
