# E751: Pause glued to the word before

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E751/README.md)

A pause (`(.)`, `(..)`, `(...)` or a timed pause such as `(1:02.5)`) stands apart, with a space before it. Chatter reports E751 on the utterance for a pause written straight after a word. A pause with the next word written straight after it is E765.

## The rule

- A pause has a space between it and the word before.

## Why

Glued to a word, the pause reads as part of it. This is Chatter's decision, and CLAN CHECK rejects the same files (its error 57).

CHAT manual:
[Pauses](https://talkbank.org/0info/manuals/CHAT.html#Pause_Marker).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `pause-glued-to-the-word-before.cha` | `hello(.)` | E751 line 6 |
| `every-pause-form-glued.cha` | Each pause form glued to the word before and, on the next lines, to the word after, in and out of a group | E751 line 6; E765 line 7; E765 line 8; E751 line 9; E765 line 10; E765 line 11; E751 line 12; E765 line 13; E765 line 14; E751 line 15; E765 line 16; E765 line 17 |
