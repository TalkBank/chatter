# E314: Incomplete annotation

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E314/README.md)

An annotation is written whole, brackets closed. Chatter reports an annotation with no closing bracket as an unparsable line (E316, E321).

## The rule

- Every annotation is closed.

## Why

An unclosed annotation leaves its scope undefined. This is Chatter's decision, and CLAN CHECK rejects the same file.

CHAT manual:
[Group Scopes](https://talkbank.org/0info/manuals/CHAT.html#Group_Scopes).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `complete-annotation-control.cha` | A complete scoped annotation | nothing |
| `incomplete-annotation.cha` | An annotation with no closing bracket | E316 line 6 |
