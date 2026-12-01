# E777: Participant code glued to its header label

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E777/README.md)

`@Birth of`, `@Birthplace of` and `@L1 of` name a participant after the label, with a space between: `@Birth of CHI:`. Chatter reports E777 at the participant code for one written straight after the label.

## The rule

- The participant code is separated from the header label.

## Why

`@Birth ofCHI` names no header and no participant. This is Chatter's decision, and CLAN CHECK rejects the same files (its error 17).

CHAT manual:
[Birth Header](https://talkbank.org/0info/manuals/CHAT.html#Birth_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `birth-of-without-a-space.cha` | `@Birth ofCHI:` | E777 line 6 |
| `birthplace-of-without-a-space.cha` | `@Birthplace ofCHI:` | E777 line 6 |
| `l1-of-without-a-space.cha` | `@L1 ofCHI:` | E777 line 6 |
| `one-space-control.cha` | One space before the participant | nothing |
