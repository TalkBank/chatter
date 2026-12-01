# E524: A participant header for an undeclared speaker

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E524/README.md)

`@Birth of`, `@Birthplace of` and `@L1 of` each name a participant.
Chatter reports E524 at such a header when the participant it names is not
declared in `@Participants`.

## The rule

- A participant-qualified header names a participant declared in
  `@Participants`.

## Why

These headers record facts about one participant. Naming a speaker the
transcript does not declare attaches the fact to nobody, and usually means
the code is mistyped. This is Chatter's decision, and CLAN CHECK rejects
the same files (its error 18).

CHAT manual:
[Birth Header](https://talkbank.org/0info/manuals/CHAT.html#Birth_Header),
[Participants Header](https://talkbank.org/0info/manuals/CHAT.html#Participants_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `birth-unknown-participant.cha` | `@Birth of MOT` when only `CHI` is declared | E524 line 6 |
| `three-headers-for-an-undeclared-speaker.cha` | `@Birth of`, `@Birthplace of` and `@L1 of` for an undeclared `MOT` | E524 line 6; E524 line 7; E524 line 8 |
| `birth-unknown-participant-timed.cha` | The same mistake in a transcript linked to its media | E524 line 6 |
| `birth-for-a-declared-participant.cha` | `@Birth of CHI` for the declared `CHI` | nothing |
| `birth-for-a-declared-participant-timed.cha` | The same, linked to its media | nothing |
| `three-headers-for-a-declared-speaker.cha` | All three headers for a declared speaker | nothing |
