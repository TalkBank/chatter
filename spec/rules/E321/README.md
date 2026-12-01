# E321: Unparsable utterance

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E321/README.md)

E321 is decided from one observed fact, the same on both parsers: the input's last line, with no `@End` observed before it. The last line is a CHAT line, so a main tier continued over several physical lines (each continuation opening with a tab) is one line. Such a line that the grammar cannot wholly read (Tree-sitter's tree holds an ERROR node in it; re2c's grammar refuses it or keeps an unreadable stretch of it) is taken as cut off and refused whole as E321; the input also lacks its `@End` (E502). A MISSING node is not an unreadable stretch: it is a missing element, named by its own code (E342, E375, E376) on the last line too. A main tier the grammar cannot read anywhere else, including after an `@End`, keeps its utterance: the stretch that cannot be read is unparsable content (E316), or the line is named by the structure it lacks (E375, E342).

## The rule

- Every main tier is readable by the grammar.

## Why

An unreadable utterance gives analyses nothing to read. This is Chatter's decision, and CLAN CHECK rejects the same files.

CHAT manual:
[The Main Line](https://talkbank.org/0info/manuals/CHAT.html#The_Main_Line).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `unclosed-bracket-in-an-utterance.cha` | An unclosed `[` in an utterance | E375 line 6; E342 line 6 |
| `unparsable-last-line.cha` | An unreadable last turn, with no `@End` after it | E321 line 8; E502 end of file |
| `last-line-with-an-unreadable-item.cha` | A last turn whose `*CHI:` head reads but one item does not, with no `@End` after it: still refused whole | E321 line 8; E502 end of file |
| `continued-last-tier.cha` | The same cut-off last turn wrapped onto a continuation line: one CHAT line, so still the last line | E321 line 8; E502 end of file |
| `unreadable-line-after-end.cha` | The same unreadable turn after an earlier `@End`: an `@End` was observed, so not E321 | E316 line 9 |
| `a-file-ending-in-an-empty-main-tier.cha` | The file ends right after `*CHI:` and its tab | E321 line 8; E502 end of file |
| `a-speaker-code-with-no-colon-ending-the-file.cha` | `*CHI` with no colon or tab, the last line of a file with no `@End` | E321 line 6; E502 end of file |
| `a-lone-asterisk-ending-the-file.cha` | A line holding only `*`, the last line of a file with no `@End` | E321 line 6; E502 end of file |
| `an-empty-utterance-after-one-with-no-terminator.cha` | `*CHI:` with nothing after it, after an utterance with no terminator, and no `@End` | E305 line 7; E321 line 8; E502 end of file |
| `unclosed-quotation-group-and-sign-group-ending-the-file.cha` | `“<〔‹hello there›` with nothing closed and no terminator, the last line of a file with no `@End` | E321 line 6; E502 end of file |
