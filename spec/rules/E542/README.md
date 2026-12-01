# E542: Unsupported sex in @ID

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E542/README.md)

The fifth field of `@ID` gives the participant's sex as `male` or
`female`, or is empty. Chatter reports E542 for any other value.

## The rule

- The sex field of `@ID` is `male`, `female` or empty.

## Why

Analyses group speakers by this field across corpora, which works only if
every corpus uses the same two words. This is Chatter's decision, and CLAN
CHECK rejects the same line (its error 64).

CHAT manual:
[ID Header](https://talkbank.org/0info/manuals/CHAT.html#ID_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `unsupported-sex.cha` | The sex field `badsex` | E542 line 5 |
| `female.cha` | The sex field `female` | nothing |
