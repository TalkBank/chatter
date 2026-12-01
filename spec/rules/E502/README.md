# E502: Missing @End

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E502/README.md)

Every CHAT file ends with an `@End` line. It is how a reader, or a program,
knows the transcript was not cut off: a file without it may be truncated.
Chatter reports E502, once, at the end of the file, when no `@End` is found.

## The rule

- The last line of a CHAT file is `@End`.
- E502 is the only error a missing `@End` causes: Chatter still reads the
  turns before it, including a final turn with a language precode, a
  postcode and media timing, and with or without a final newline.

## Why

`@End` is the file's own statement that it is complete. Without it, a
truncated copy (an interrupted download, a cut-off export) looks like a
whole transcript. This is Chatter's decision, and CLAN CHECK reports the
same mistake as its error 7.

CHAT manual:
[End Header](https://talkbank.org/0info/manuals/CHAT.html#End_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `no-end-header.cha` | A transcript that stops after its last turn, with no `@End` | E502 end of file |
| `fixed/no-end-header.cha` | The same transcript with `@End` | nothing |
| `authored-terminal-tail.cha` | No `@End` and no final newline, after a turn with a precode, a postcode and a media bullet | E502 end of file |
| `a-media-header-holding-only-a-quotation-mark.cha` | `@Media:` holding only `"`, the last line of a file with no `@End` | E331 line 7; E502 end of file |
| `a-cut-off-dependent-tier-ending-the-file.cha` | `%fac:` cut off after `rais`, with no utterance above it and no `@End` | E331 line 7; E502 end of file |
| `a-file-holding-only-a-header-prefix.cha` | A file holding only `@U` | E316 line 1; E331 line 1; E502 end of file; E503 end of file; E504 end of file |
