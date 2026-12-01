# E326: Line not starting in column one

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E326/README.md)

Every line starts in column one with `@`, `*` or `%`, or with a tab when it continues the line before. Chatter reports E326 on a line that starts otherwise: plain text, or a space before a header, main tier or dependent tier.

## The rule

- Every line starts with `@`, `*`, `%` or a continuation tab.

## Why

A line out of place belongs to nothing. This is Chatter's decision, and CLAN CHECK rejects the same files (its errors 4, 8 and 14).

CHAT manual:
[File Format](https://talkbank.org/0info/manuals/CHAT.html#File_Format).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `unsupported-line.cha` | `this is just a bare line of text` | E326 line 7 |
| `two-unsupported-lines.cha` | Two such lines, and the utterance after them kept | E326 line 7; E326 line 8 |
| `a-tab-indented-continuation-belongs-to-its-main-tier.cha` | A continuation line starting with a tab | nothing |
| `a-space-pushes-a-main-tier-off-column-one.cha` | A space before `*CHI:` | E326 line 7 |
| `a-main-tier-at-column-one-is-legal.cha` | `*CHI:` in column one | nothing |
| `a-space-pushes-a-header-off-column-one.cha` | A space before a header | E326 line 7 |
| `a-header-at-column-one-is-legal.cha` | The header in column one | nothing |
| `a-space-pushes-a-dependent-tier-off-column-one.cha` | A space before a dependent tier | E326 line 7 |
| `a-dependent-tier-at-column-one-is-legal.cha` | The dependent tier in column one | nothing |
| `a-comment-line-without-its-continuation-tab.cha` | A `@Comment` continued onto a line that does not begin with a tab | E326 line 8 |
