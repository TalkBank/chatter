# Spaces inside annotation brackets

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/notation/annotation-spacing/README.md)

An annotation in square brackets, such as `[=! laughs]` (a
paralinguistic note), `[=? cat]` (an alternative transcription),
`[% points at the book]` (a comment) or `[= the dog]` (an explanation),
is written with one space after its opening mark and none before the
closing bracket.

Extra spaces inside the brackets are not an error: Chatter reads them as
the same annotation and writes the canonical spacing back (maintainer
ruling of 2026-11-18, that extra whitespace is never an error).

CHAT manual:
[Explanations and Alternatives](https://talkbank.org/0info/manuals/CHAT.html#Explanation_Scope).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `space-before-closing-bracket.cha` | A space before `]` in each of the four annotations | nothing |
| `extra-space-after-opening.cha` | Two spaces after `[=!` and after `[%` | nothing |
