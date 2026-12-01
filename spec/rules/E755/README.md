# E755: Utterance language not in @Languages

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E755/README.md)

A `[- CODE]` precode puts a whole utterance in another language, and `@Languages` lists the languages of the transcript. Chatter reports E755 on the utterance when its precode names a language `@Languages` does not list. A word-level `@s:CODE` needs no declaration.

## The rule

- A `[- CODE]` precode names a language in `@Languages`.

## Why

A whole utterance in a language is substantial presence of it, and `@Languages` would otherwise misdescribe the transcript. This is Chatter's decision, and CLAN CHECK rejects the same files (its error 152).

CHAT manual:
[Languages Header](https://talkbank.org/0info/manuals/CHAT.html#Languages_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `undeclared-precode.cha` | `[- fra]` with only `eng` declared | E755 line 6 |
| `undeclared-precode-after-main-timing.cha` | Linked media is already established when a later turn uses an undeclared precode | E755 line 8 |
| `declared-precode-after-main-timing.cha` | The same sequence with a precode from the five-language declaration | nothing |
| `declared-precodes-control.cha` | Precodes in combined preludes, all declared | nothing |
| `undeclared-before-bamboo.cha` | `[- fra]` in the prelude before `bamboo` | E755 line 10 |
| `declared-change-before-bamboo-control.cha` | A declared language there instead | nothing |
| `undeclared-before-birch.cha` | `[- fra]` in the prelude before `birch` | E755 line 12 |
| `declared-change-before-birch-control.cha` | A declared language there instead | nothing |
| `undeclared-before-cedar.cha` | `[- fra]` in the prelude before `cedar` | E755 line 14 |
| `declared-change-before-cedar-control.cha` | A declared language there instead | nothing |
| `ca-declared-precodes-control.cha` | The same in a CA transcript | nothing |
| `ca-undeclared-before-bamboo.cha` | The same in a CA transcript, before `bamboo` | E755 line 11 |
| `ca-declared-change-before-bamboo-control.cha` | A declared language there instead | nothing |
| `ca-undeclared-before-birch.cha` | The same in a CA transcript, before `birch` | E755 line 13 |
| `ca-declared-change-before-birch-control.cha` | A declared language there instead | nothing |
| `ca-undeclared-before-cedar.cha` | The same in a CA transcript, before `cedar` | E755 line 15 |
| `ca-declared-change-before-cedar-control.cha` | A declared language there instead | nothing |
