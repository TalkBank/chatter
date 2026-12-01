# E101: Invalid line format

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E101/README.md)

E101 named a line of no known kind. Such a line is reported as an unprefixed line (E326), and a file that also lacks headers reports those too.

## The rule

- A line that is not a header, a main tier or a dependent tier is reported by E326.

## Why

A line with no prefix cannot be read as part of any tier. CLAN CHECK rejects the same file (its errors 8, 60, 61 and 69).

CHAT manual:
[File Format](https://talkbank.org/0info/manuals/CHAT.html#File_Format).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-line-with-no-prefix.cha` | A line with no `@`, `*` or `%` prefix, in a file missing `@UTF8` and `@Participants` | E326 line 3; E504 end of file; E503 end of file |
