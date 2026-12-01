# E307: Invalid speaker code

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E307/README.md)

A speaker code is at most seven ASCII letters, digits and underscores (`CHI`, `MOT`, `Mot_2`). Chatter reports E307 for a code longer than that or with any other character, wherever the code appears; the main parser reports a `@Participants` line it cannot read for that reason as unparsable (E320, E316).

## The rule

- A speaker code is at most seven ASCII letters, digits or underscores.

## Why

Speaker codes key every tool that sorts or selects utterances by speaker; outside that alphabet they break them. This is Chatter's decision. CLAN CHECK rejects the non-ASCII codes (its errors 16 and 18) and accepts the long ASCII ones; Chatter is stricter there.

CHAT manual:
[Participants Header](https://talkbank.org/0info/manuals/CHAT.html#Participants_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-speaker-code-longer-than-seven-characters-is-invalid.cha` | A speaker code longer than seven characters is invalid | E307 line 4; E307 line 5; E307 line 6 |
| `accent-in-the-seventh-character.cha` | Replacing the seventh character with an accent violates ASCII only | E320 line 4; E316 line 4; E316 line 6; E316 line 4; E307 line 5 |
| `accented-speaker-code-is-invalid.cha` | Accented speaker code is invalid | E320 line 4; E316 line 4; E316 line 6; E316 line 4; E307 line 5 |
| `appending-one-ascii-character-exceeds-the-limit.cha` | Appending one ASCII character exceeds the limit | E307 line 4; E307 line 5; E307 line 6 |
| `eight-characters-with-an-accent.cha` | An eighth character and an accent violate both independent rules | E320 line 4; E316 line 4; E316 line 6; E316 line 4; E307 line 5; E307 line 5 |
| `invalid-characters-in-a-speaker-code.cha` | Characters outside the speaker-code alphabet | E320 line 4; E316 line 4; E316 line 6; E316 line 4; E307 line 5 |
| `non-ascii-code-in-an-id-header-is-invalid.cha` | Non-ASCII code in an ID header is invalid | E522 line 5; E522 line 4; E523 line 5; E307 line 5 |
| `non-latin-speaker-code-is-invalid.cha` | Non-Latin speaker code is invalid | E316 line 6; E316 line 4; E316 line 4; E307 line 5 |
| `seven-ascii-characters-are-within-the-supported-limit.cha` | Seven ASCII characters are within the supported limit | nothing |
| `supported-length-control.cha` | A participant code within the supported length is legal | nothing |
| `supported-lowercase-and-underscore-code-remains-legal.cha` | Supported lowercase and underscore code remains legal | nothing |
