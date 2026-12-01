# E331: Unexpected node

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E331/README.md)

E331 named a grammar node met where it was not expected. The cases it was written for are reported by the rules that own them: a curly apostrophe (E256) and a `%mor` item with no stem (E702). Tree-sitter still reports E331 beside other errors where its recovery meets a last line cut off in a file with no `@End`; those examples are on the E502 page.

## The rule

- Each fault is reported by the rule that owns it.

## Why

A named rule tells the transcriber what to fix. This is Chatter's decision, and CLAN CHECK rejects the same files (its errors 65 and 138).

CHAT manual:
[Morphological Tier](https://talkbank.org/0info/manuals/CHAT.html#Morphological_Tier).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-curly-apostrophe-inside-a-curly-quoted-span.cha` | A curly apostrophe inside a curly-quoted span | E256 line 6 |
| `missing-stem-in-mor-word.cha` | `noun\|-Acc`: a `%mor` item with no stem | E702 line 7; E316 line 7 |
