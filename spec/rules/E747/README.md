# E747: Blank line

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E747/README.md)

CHAT has no blank lines: every line is a header, an utterance, a dependent tier or the continuation of one. Chatter reports E747 on a blank line, whatever the line endings, and whether or not a tab-led continuation line follows it: a continuation is exactly one line ending and a tab, so blank lines before a continuation line are not part of it.

## The rule

- No line of a CHAT file is empty.
- A continuation is one line ending (LF, CRLF or CR) followed by a tab; it never spans a blank line.

## Why

A blank line ends nothing and begins nothing, and tools that read a file line by line take it differently. This is Chatter's decision, and CLAN CHECK rejects the same files (its error 91), except a blank line before a continued `@ID` value, which CHECK passes because it reads `@ID` on its own terms; Chatter is stricter there.

CHAT manual:
[File Format](https://talkbank.org/0info/manuals/CHAT.html#File_Format).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `blank-line-between-utterances.cha` | An empty line between two utterances | E747 line 7 |
| `blank-line-with-crlf-endings.cha` | The same, with CRLF line endings | E747 line 7 |
| `blank-line-with-lone-cr-endings.cha` | The same, with lone CR line endings | E747 line 7 |
| `blank-line-before-a-continued-header-value.cha` | `@Date` whose value begins on a continuation line after a blank line | E747 line 7; E316 line 8; E553 line 6 |
| `blank-line-before-a-continued-id.cha` | `@ID` whose fields begin on a continuation line after a blank line, so the `@ID` line itself is empty, which Tree-sitter refuses first (CLAN CHECK accepts the file; Chatter is stricter) | E316 line 5 |
| `blank-line-inside-a-free-text-header.cha` | `@Location` carried on after a blank line | E747 line 7; E316 line 8 |
| `blank-line-inside-a-main-tier.cha` | A main tier carried on after a blank line | E747 line 7; E316 line 8; E305 line 6 |
| `blank-line-inside-a-dependent-tier.cha` | `%com` carried on after a blank line | E747 line 8; E316 line 9 |
| `adjacent-utterances-without-a-blank-line.cha` | The two utterances on consecutive lines | nothing |
