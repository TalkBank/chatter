# E232: Compound marker with no first part

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E232/README.md)

A compound marker `+` joins two parts that each hold spoken material. Chatter reports E232 when the first part holds only a stress mark. A word that begins with `+` is not read as a compound at all and is unparsable content (E316).

## The rule

- The first part of a compound holds spoken material; a stress mark alone does not count.

## Why

A compound joins words, and a stress mark is not a word. CLAN CHECK rejects the same files (its error 11) and accepts the control.

CHAT manual:
[Compounds and Linkages](https://talkbank.org/0info/manuals/CHAT.html#Compounds_and_Linkages).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-compound-marker-at-word-start.cha` | A compound marker at word start | E316 line 6; E342 line 6 |
| `stress-before-a-nonempty-first-compound-part.cha` | Stress before a nonempty first compound part | nothing |
| `deleting-the-first-lexical-part-leaves-only-stress-before-th.cha` | Deleting the first lexical part leaves only stress before the join | E232 line 6 |
