# E522: Speaker not defined in @Participants

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E522/README.md)

`@Participants` lists every speaker, and each one has an `@ID`. Chatter
reports E522 when the two disagree from the participant's side: an
utterance's speaker is not declared, or a declared participant has no
`@ID`. (An `@ID` for someone not declared is E523.)

## The rule

- Every utterance's speaker is declared in `@Participants`.
- Every declared participant has an `@ID`.

## Why

The participant list is what tools read to know who speaks, and `@ID` is
where each speaker's facts live. A speaker missing from either makes the
transcript's speakers unknowable from its headers. This is Chatter's
decision, and CLAN CHECK rejects the same files (its error 18, and an
unnumbered "Missing @ID header for speaker" report).

CHAT manual:
[Participants Header](https://talkbank.org/0info/manuals/CHAT.html#Participants_Header),
[ID Header](https://talkbank.org/0info/manuals/CHAT.html#ID_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `participant-without-id.cha` | `CHI` declared, but only `MOT` has an `@ID` | E522 line 4 |
| `birth-for-declared-speaker-without-id.cha` | A birth date refers to a declared speaker whose ID is missing | E522 line 4 |
| `undeclared-speaker.cha` | `MOT` speaks without being declared | E522 line 6 |
