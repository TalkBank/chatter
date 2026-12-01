# E243: Illegal character in a word

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E243/README.md)

Chatter reports E243 at a character that cannot be lexical text in a main-tier word: the ellipsis character `…` (punctuation, not part of a word), a bare pipe `|` (the `%mor` part-of-speech delimiter), a standalone slash, a Unicode private-use scalar or noncharacter, and a non-printing control. Ordinary assigned characters are lexical text wherever they fall in Unicode, high in the BMP or in a supplementary plane. Nothing is silently removed or normalized.

## The rule

- A main-tier word holds no ellipsis character, pipe, standalone slash, private-use scalar, noncharacter or non-printing control.
- Trailing off is written with the `+...` terminator, not `…`.

## Why

These characters either belong to other notation (`|` to `%mor`, `/` to retrace markers, `…` to punctuation) or carry no text at all, so a word holding one is not the word it appears to be. CLAN CHECK rejects the invalid files (its errors 11, 48 and 86) and accepts the controls, except that it also rejects some ordinary assigned characters (86): U+10000, assigned high-BMP letters and symbols, and the neighbors of the forbidden ranges. Those are recorded divergences, as the CHECK parity manifest entry for CHECK 86 decides.

CHAT manual:
[Trailing Off](https://talkbank.org/0info/manuals/CHAT.html#TrailingOff_Terminator).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-bare-pipe-as-a-word.cha` | A bare pipe as a word | E243 line 6 |
| `a-group-and-replacement-without-a-slash.cha` | A group and a replacement without a slash | nothing |
| `a-group-and-replacement-without-an-ellipsis-character.cha` | A group and a replacement without an ellipsis character | nothing |
| `a-retrace-marker-is-not-a-standalone-slash.cha` | A retrace marker is not a standalone slash | nothing |
| `a-standalone-slash-as-a-word.cha` | A standalone slash as a word (also E245: no letter, number or mark) | E243 line 6; E245 line 6 |
| `all-private-use-endpoints-and-former-clan-exemption-endpoint.cha` | All private-use endpoints and former CLAN exemption endpoints | E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6 |
| `an-ellipsis-character-in-a-word.cha` | An ellipsis character after a word | E243 line 6 |
| `assigned-high-bmp-letters-and-symbols-are-not-a-forbidden-bl.cha` | Assigned high-BMP letters and symbols are not a forbidden block | nothing |
| `bell-inserted-within-lexical-text.cha` | Bell inserted within lexical text | E315 line 6; E316 line 6 |
| `delete-control-inserted-within-lexical-text.cha` | Delete control inserted within lexical text | E315 line 6; E243 line 6 |
| `ellipsis-characters-in-a-group-and-a-replacement.cha` | Ellipsis characters in a group and a replacement | E243 line 6; E243 line 6 |
| `every-unicode-noncharacter.cha` | Every Unicode noncharacter | E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6; E243 line 6 |
| `neighbors-outside-private-use-and-noncharacter-ranges.cha` | Neighbors outside private-use and noncharacter ranges | nothing |
| `next-line-control-inserted-within-lexical-text.cha` | Next-line control inserted within lexical text | E315 line 6; E243 line 6; E243 line 6 |
| `ordinary-and-below-surrogate-lexical-controls.cha` | Ordinary and below-surrogate lexical controls | nothing |
| `printable-word-control.cha` | Printable word control | nothing |
| `standalone-slashes-in-a-group-and-a-replacement.cha` | Standalone slashes in a group and a replacement (also E245: no letter, number or mark) | E243 line 6; E243 line 6; E245 line 6; E245 line 6 |
| `standard-supplementary-plane-scalar.cha` | Standard supplementary-plane scalar | nothing |
| `trailing-off-without-an-ellipsis-character.cha` | Trailing off without an ellipsis character | nothing |
