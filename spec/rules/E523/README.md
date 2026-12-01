# E523: @ID for an undeclared participant

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E523/README.md)

Chatter reports E523 at an `@ID` whose speaker code is not declared in
`@Participants`. Every `@ID` describes one declared participant, and
there is one for each.

## The rule

- Every `@ID` names a participant declared in `@Participants`.

## Why

An `@ID` for someone the transcript never declares describes nobody who
is in it, and usually means a participant was dropped from the list. This
is Chatter's decision, and CLAN CHECK rejects the same files (its errors
18 and 142).

CHAT manual:
[ID Header](https://talkbank.org/0info/manuals/CHAT.html#ID_Header),
[Participants Header](https://talkbank.org/0info/manuals/CHAT.html#Participants_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `id-for-undeclared-participant.cha` | An `@ID` for `MOT`, whom `@Participants` does not declare | E523 line 6 |
| `every-id-names-a-declared-participant.cha` | One `@ID` for each declared participant | nothing |
