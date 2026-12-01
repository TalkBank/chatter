# E003: Empty string

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E003/README.md)

E003 names empty text where text was required. No CHAT input reaches it: an empty file, the case it once showed, is reported as a file missing its required headers (E503, E504 and E502).

## The rule

- No transcript reports E003; an empty file reports each header it lacks.

## Why

An empty file lacks every header a transcript must have, and naming each one tells the transcriber what to write. CLAN CHECK rejects the same file (its errors 6, 7, 60 and 69).

CHAT manual:
[Headers](https://talkbank.org/0info/manuals/CHAT.html#Headers).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `an-empty-file.cha` | An empty file | E504 end of file; E504 end of file; E504 end of file; E503 end of file; E502 end of file |
