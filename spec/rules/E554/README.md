# E554: Participant entry with extra words

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E554/README.md)

An `@Participants` entry is a speaker code, an optional name and a role, in that order: `CHI Target_Child` or `CHI Kid Target_Child`. Chatter reports E554 at an entry with more words than that: a name written as two words, or a word after the role. A name with several parts joins them with underscores (`Kid_Smith`).

## The rule

- After its speaker code, an entry has one or two words: a role, or a name and then a role.

## Why

The entry is read by position: the last word is the role and the word before it the name. With a third word no position says which is which, so no reader can tell the participant's role. CLAN CHECK rejects these entries too (its errors 12, 15 and 142).

CHAT manual:
[Participants Header](https://talkbank.org/0info/manuals/CHAT.html#Participants_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-name-and-role-control.cha` | A name and a role | nothing |
| `a-role-only-control.cha` | Roles without names | nothing |
| `a-name-of-two-words.cha` | A name written as two words | E554 line 4 |
| `a-word-after-the-role.cha` | A word after the role | E554 line 4 |
| `a-role-repeated-around-an-extra-word.cha` | A role, an extra word and the role again | E554 line 4 |
| `a-unicode-name-of-two-words.cha` | `MOT Éva Marie Mother`: a name in two words, not joined as `Éva_Marie` | E554 line 4 |
