# E784: Terminator or postcode inside a group

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E784/README.md)

The terminator and postcodes are the utterance's ending and stand outside every enclosed scope. Chatter reports E784 at a terminator or postcode written inside a group, quotation, phonological group or sign group (`<hello .> [/]`, `<hello [+ bch]> [/]`).

## The rule

- A terminator or postcode is never inside a group, quotation, phonological group or sign group.

## Why

A group scopes over words of one utterance; an utterance's end cannot fall inside it. This is Chatter's decision, and CLAN CHECK rejects the same files (its errors 72 and 75, among others).

CHAT manual:
[Group Scopes](https://talkbank.org/0info/manuals/CHAT.html#Group_Scopes), [Terminators](https://talkbank.org/0info/manuals/CHAT.html#Terminators).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-postcode-cannot-stand-inside-a-group.cha` | A postcode cannot stand inside a group | E784 line 6 |
| `a-terminator-cannot-stand-inside-a-group.cha` | A terminator cannot stand inside a group | E784 line 6 |
| `the-ending-stands-after-the-group.cha` | `<hello> [/] there .`: the terminator after the group, not inside it | nothing |
| `a-postcode-after-the-terminator-not-the-group.cha` | `<hello> [/] there . [+ bch]`: the postcode after the terminator | nothing |
