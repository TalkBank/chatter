# E769: Semicolon on a main tier

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E769/README.md)

Chatter reports E769 on the utterance for a semicolon among its items, inside a group or retraced material too. Header age values and the text of dependent tiers are not main-tier content.

## The rule

- A main tier has no semicolon.

## Why

The CHAT manual disallows semicolons on main tiers: utterances chained this way are analysed wrongly; they are split instead. This is the manual's rule, and CLAN CHECK rejects the same files (its error 48).

CHAT manual:
[Semicolon](https://talkbank.org/0info/manuals/CHAT.html#Semicolon).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `comma-control.cha` | `one , two` | nothing |
| `replace-the-comma-with-a-semicolon.cha` | `one ; two` | E769 line 6 |
| `a-nested-group-does-not-license-a-semicolon.cha` | A semicolon inside a group | E769 line 6 |
| `retraced-material-still-reports-a-semicolon.cha` | A semicolon in retraced material | E769 line 6 |
