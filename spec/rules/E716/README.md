# E716: %mor terminator differs from the utterance's

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E716/README.md)

`%mor` ends with the utterance's own terminator: `?` for a question, `!` for an exclamation, `+...` for trailing off. Chatter reports E716 on `%mor` when its terminator is a different one. A missing or extra `%mor` item is also a count mismatch (E705, E706) on the utterance.

## The rule

- `%mor` ends with the same terminator as its utterance.

## Why

The terminator carries the utterance's type into the morphology; a different one changes it. This is Chatter's decision, and CLAN CHECK rejects the same files (its error 94, with 140 for the count mismatches).

CHAT manual:
[Morphological Tier](https://talkbank.org/0info/manuals/CHAT.html#Morphological_Tier).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `question-mark-and-period.cha` | `huh ?` with `%mor` ending in `.` | E716 line 7 |
| `exclamation-and-period.cha` | `wow !` with `%mor` ending in `.` | E716 line 7 |
| `trailing-off-and-period.cha` | `+...` with `%mor` ending in `.` | E716 line 7 |
| `question-mark-and-extra-mor-item.cha` | A question, `%mor` with an extra item and a period | E716 line 7; E706 line 6 |
| `question-mark-and-mor-item-missing.cha` | A question, `%mor` with an item missing and a period | E716 line 7; E705 line 6 |
| `conversation-analysis-question-mark-and-period.cha` | A CA question, `%mor` and `%gra` ending in a period | E716 line 8 |
