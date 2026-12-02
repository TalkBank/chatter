# E307: Invalid speaker code

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E307/README.md)

A speaker code is ASCII letters, digits, underscores, apostrophes, plus signs and hyphens (`CHI`, `MOT`, `Mot_2`), the class both parsers read, and the speaker of a main tier is at most eight of them. Chatter reports E307 for a code with any other character, wherever the code appears, and for a main-tier speaker longer than eight characters; the main parser reports a `@Participants` line it cannot read for that reason as unparsable (E320, E316).

## The rule

- A speaker code is one or more ASCII letters, digits, `_`, `'`, `+` or `-`.
- The speaker of a main tier (`*ABCDEFGH:`) is at most eight characters. A code declared in `@Participants` and `@ID` but never used on a main tier has no length limit.

## Why

Speaker codes key every tool that sorts or selects utterances by speaker; outside that alphabet they break them. CLAN CHECK rejects the non-ASCII codes too (its errors 16 and 18). An eight-character code is legal, as CLAN CHECK accepts it: the maintainer ruled on 2026-12-02 that Chatter drops its former seven-character limit. A ninth character on a main tier is not: CLAN's tier reader refuses a main-tier name longer than eight characters after its `*`, and CLAN CHECK stops on the file, so Chatter, which never accepts what CHECK rejects, holds the main-tier speaker to the same eight. CHECK accepts a longer code that is only declared, and so does Chatter.

CHAT manual:
[Participants Header](https://talkbank.org/0info/manuals/CHAT.html#Participants_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-long-code-declared-but-never-on-a-main-tier-is-legal.cha` | `ABCDEFGHI`: a nine-character code declared in `@Participants` and `@ID` but never speaking is legal | nothing |
| `a-ninth-character-on-a-main-tier-is-invalid.cha` | `*ABCDEFGHI:`: a main-tier speaker of nine characters, one past the limit | E307 line 6 |
| `a-speaker-code-longer-than-seven-characters-is-legal.cha` | `CHILDREN`: a speaker code longer than seven characters is legal | nothing |
| `accent-in-the-seventh-character.cha` | An accented character in a seven-character code | E320 line 4; E316 line 4; E316 line 6; E316 line 4; E307 line 5 |
| `accented-speaker-code-is-invalid.cha` | Accented speaker code is invalid | E320 line 4; E316 line 4; E316 line 6; E316 line 4; E307 line 5 |
| `an-eighth-ascii-character-is-legal.cha` | `*ABCDEFGH:`: eight characters, the longest main-tier speaker | nothing |
| `eight-characters-with-an-accent.cha` | An eight-character code with an accent: the accent alone is the fault | E320 line 4; E316 line 4; E316 line 6; E316 line 4; E307 line 5 |
| `invalid-characters-in-a-speaker-code.cha` | Characters outside the speaker-code alphabet | E320 line 4; E316 line 4; E316 line 6; E316 line 4; E307 line 5 |
| `non-ascii-code-in-an-id-header-is-invalid.cha` | Non-ASCII code in an ID header is invalid | E522 line 5; E522 line 4; E523 line 5; E307 line 5 |
| `non-latin-speaker-code-is-invalid.cha` | Non-Latin speaker code is invalid | E316 line 6; E316 line 4; E316 line 4; E307 line 5 |
| `seven-ascii-characters-are-within-the-supported-limit.cha` | Seven ASCII characters | nothing |
| `supported-length-control.cha` | A four-character code with a digit | nothing |
| `supported-lowercase-and-underscore-code-remains-legal.cha` | Supported lowercase and underscore code remains legal | nothing |
