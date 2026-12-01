# E511: Empty speaker field in @ID

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E511/README.md)

The third field of `@ID` is the speaker code that links the line to a
participant declared in `@Participants`. Chatter reports E511 when that
field is empty. An `@ID` that names no speaker describes nobody, so the
declared participant is left without an `@ID` (E522 on the
`@Participants` line), and the `@ID` names a participant nobody declared
(E523 on its own line).

## The rule

- The speaker field of `@ID` (its third field) is not empty.

## Why

Every reader joins an `@ID` to its participant by this field. Without it
the line's age, sex, role and other facts belong to no one. This is
Chatter's decision, and CLAN CHECK rejects the same lines (its errors 12
and 142).

CHAT manual:
[ID Header](https://talkbank.org/0info/manuals/CHAT.html#ID_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `empty-speaker.cha` | An `@ID` whose speaker field is empty | E511 line 5; E522 line 4 |
| `empty-speaker-in-full-id.cha` | Every other field filled in, the speaker empty | E511 line 5; E522 line 4 |
| `speaker-filled-in.cha` | The speaker field names the declared participant | nothing |
