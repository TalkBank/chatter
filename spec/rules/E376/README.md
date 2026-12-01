# E376: Empty replacement

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E376/README.md)

A replacement `[: text]` gives the standard form of the word it follows. Chatter reports E376 for a replacement with no corrected word, `[:]`, wherever in the utterance body it stands. The missing word is also reported as a missing element (E342).

## The rule

- A replacement holds at least one corrected word.

## Why

An empty replacement gives no standard form, and filling one in would invent corrected speech. CLAN CHECK rejects the same files (its error 11) and accepts the control.

CHAT manual:
[Replacement](https://talkbank.org/0info/manuals/CHAT.html#Replacement_Scope).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `an-empty-replacement.cha` | An empty replacement | E376 line 6; E342 line 6 |
| `admitted-body-and-ending-control.cha` | An admitted body and ending | nothing |
| `alder-empty-replacement.cha` | An empty replacement at one body position | E376 line 10; E342 line 10 |
| `maple-empty-replacement.cha` | An empty replacement at a second position | E376 line 12; E342 line 12 |
| `pine-empty-replacement.cha` | An empty replacement at a third position | E376 line 14; E342 line 14 |
| `larch-empty-replacement.cha` | An empty replacement inside a nested group | E376 line 16; E342 line 16 |
| `an-empty-replacement-with-a-space.cha` | `[: ]`: a replacement with only a space | E376 line 6; E342 line 6 |
