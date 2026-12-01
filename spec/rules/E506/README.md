# E506: Empty @Participants header

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E506/README.md)

`@Participants` lists every speaker, each as a code, an optional name and a
role, separated by commas. Chatter reports E506 when the list is empty or
holds an empty entry, such as the gap left by a doubled comma.

## The rule

- `@Participants` names at least one participant.
- Each comma separates two complete entries; `,,` leaves an empty entry.
- A space before a comma is extra whitespace and is not an error.

## Why

A transcript with no declared speakers, or with a hole in its speaker
list, cannot say who is talking. This is Chatter's decision, and CLAN CHECK
rejects the same headers (its errors 60 and 92).

CHAT manual:
[Participants Header](https://talkbank.org/0info/manuals/CHAT.html#Participants_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `empty-participants-header.cha` | `@Participants` followed by a tab and nothing | E506 line 4 |
| `doubled-comma-in-participants.cha` | Two participants separated by `,,` | E506 line 4 |
| `one-participant.cha` | One participant declared | nothing |
| `space-before-participant-comma.cha` | A space before the comma between two participants | nothing |
