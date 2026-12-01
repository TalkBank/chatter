# E549: A participant declared twice

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E549/README.md)

Each speaker code appears once in `@Participants` and has one `@ID`.
Chatter reports E549 for a code listed twice in `@Participants` or given
two `@ID` headers.

## The rule

- A speaker code appears once in `@Participants`.
- A speaker has exactly one `@ID`.

## Why

Two declarations of one speaker can disagree, and nothing says which one
holds. This is Chatter's decision, and CLAN CHECK rejects the same files
(its error 13).

CHAT manual:
[Participants Header](https://talkbank.org/0info/manuals/CHAT.html#Participants_Header), [ID Header](https://talkbank.org/0info/manuals/CHAT.html#ID_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `participant-listed-twice.cha` | `CHI Target_Child` twice in `@Participants` | E549 line 4 |
| `two-ids-for-one-speaker.cha` | Two `@ID` headers for `CHI` | E549 line 6 |
| `one-id-per-speaker.cha` | One `@ID` for `CHI` | nothing |
| `two-speakers-two-ids.cha` | One `@ID` each for `CHI` and `MOT` | nothing |
