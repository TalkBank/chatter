# E212: Invalid word format

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E212/README.md)

Chatter reports E212 for a word whose parts do not make a word. From CHAT text it is reached in CA mode, where a category prefix stops a standalone shortening from becoming a CA omission: `0(the)` keeps the omission prefix and a shortening with no spoken material, so it also reports E209.

## The rule

- A category-prefixed word in CA mode is spelled with its spoken text (`0the`), or the shortening stands alone (`(the)`).

## Why

`0(the)` asks for two readings at once, an omitted word and a CA omission, and neither gives the word any spoken text. CLAN CHECK accepts the file; Chatter is stricter.

CHAT manual:
[CA Mode](https://talkbank.org/0info/manuals/CHAT.html#CA_Mode), [Omitted Words](https://talkbank.org/0info/manuals/CHAT.html#Omitted_Words).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `ordinary-words-are-not-e212.cha` | Ordinary words | nothing |
| `category-prefixed-standalone-shortening-in-ca-mode.cha` | A category-prefixed standalone shortening in CA mode | E209 line 7; E212 line 7 |
| `ca-omission-normalizes-while-a-prefixed-word-retains-spoken.cha` | A CA omission normalizes while a prefixed word retains spoken text | nothing |
