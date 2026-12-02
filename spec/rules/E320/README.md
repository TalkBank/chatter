# E320: Unparsable header

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E320/README.md)

A header holding text that fits none of its parts is reported as unparsable: the main parser as E320 with E316 on that line, the second parser as E316. A known header whose value is only unsupported is not unparsable; it is reported by that header's own code (E539 for `@Transcription`).

## The rule

- Every header's value has the form its header requires.

## Why

An unreadable header gives tools nothing to read. The maintainer ruled it illegal on 2026-12-02, and the CHAT manual is to be corrected to match, and CLAN CHECK rejects the same file.

CHAT manual:
[Headers](https://talkbank.org/0info/manuals/CHAT.html#Headers).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `bar-in-a-language-list.cha` | `@Languages:` with a vertical bar between two codes | E320 line 3; E316 line 3; E507 line 3 |
| `a-participants-header-indented-by-a-tab.cha` | An `@Participants` header indented by a tab | E507 line 3; E316 line 4; E320 line 4; E342 line 4; E307 line 5 |
