# E390: Replacement holding an omitted word

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E390/README.md)

A replacement `[: text]` gives the standard form of what was said. Chatter reports E390 when the replacing text holds an omitted word (`0word`). A bare omission prefix with no word after it is also missing its word (E342).

## The rule

- The replacing text holds no omitted word.

## Why

An omission marks what was not said, so it cannot be the standard form of something that was. CLAN CHECK rejects the same files (its error 158) and accepts the controls.

CHAT manual:
[Omitted Word](https://talkbank.org/0info/manuals/CHAT.html#OmittedWord_Code), [Replacement](https://talkbank.org/0info/manuals/CHAT.html#Replacement_Scope).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-replacement-holding-an-omitted-word.cha` | A replacement holding an omitted word | E390 line 6 |
| `an-omitted-word-on-its-own.cha` | An omitted word on its own | nothing |
| `a-replacement-supplies-a-complete-non-omitted-word.cha` | A replacement supplies a complete non-omitted word | nothing |
| `a-bare-omission-prefix-has-no-replacement-word-body.cha` | A bare omission prefix has no replacement word body | E342 line 6; E390 line 6 |
