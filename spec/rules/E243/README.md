# E243: Illegal character in a word

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E243/README.md)

Chatter reports E243 at a character that cannot be lexical text in a main-tier word: the ellipsis character `…` (punctuation, not part of a word), a bare pipe `|` (the `%mor` part-of-speech delimiter), a Unicode private-use scalar or noncharacter, and a non-printing control. It also reports a slash or a hyphen standing where no word can hold one: a slash ending a word or doubled, a hyphen opening a word or a part of one. Ordinary assigned characters are lexical text wherever they fall in Unicode, high in the BMP or in a supplementary plane. Nothing is silently removed or normalized.

## The rule

- A main-tier word holds no ellipsis character, pipe, standalone slash, private-use scalar, noncharacter or non-printing control.
- Trailing off is written with the `+...` terminator, not `…`.
- A slash stands inside a word between written characters (`and/or`, `BALB/c`), or opens a word (`/f`). It never ends a word's written text (`/f/`, `dog/`), though a suffix may follow it (`/f/@q`); it never stands beside another slash; and it never opens a part after a join (`ice+/cream`) or a phonological fragment (`&+/f`).
- A hyphen stands after written material in its part (`re-do`, `recog-`). It never opens a word of any category, a part after a join or a shortening (`-nition`, `&--uh`, `0-ing`, `ice+-cream`, `(-n)ition`); it never follows another hyphen; it is never followed by a join, a shortening's closing parenthesis or an apostrophe; and it ends a word only when no suffix follows (`recog-@q` is refused). Markers that divide nothing (stress, lengthening, CA marks such as blocking `≠`) are passed over, so `ˈ-ab` and `≠-um` open with a hyphen and `a:-b` does not. A segment-repetition mark (`↫`) is not passed over: it brackets repeated material that is not lexical, so a hyphen right after it (`↫-g-g↫go`, `↫uh-uh↫-um`) opens nothing; CHECK accepts these and refuses `≠-um` (its error 11).

## Why

These characters either belong to other notation (`|` to `%mor`, `…` to punctuation) or carry no text at all, so a word holding one is not the word it appears to be.

A slash and a hyphen are word characters, but each has a place. A slash at a word's end, or doubled, is a retrace marker (`[/]`, `[//]`) glued to the word; a slash opening a fragment or a part after a join reads as the terminator notation `+/`. A hyphen marks a boundary after written material: opening a word (`recog -nition`) it is a word cut in two, and doubled or before a join it marks nothing. CLAN CHECK rejects each of these shapes (its errors 11, 19, 48, 65, 66 and 67) and accepts the controls. Chatter is stricter than CHECK in four places, each by the maintainer's ruling (2026-12-02, recorded under `[[stricter]]` in `spec/check-divergences.toml`): a hyphen opening a filler, a nonword or an omitted word (`&--uh`, `&~-gaga`, `&~≠-um`, `0-ing`); two hyphens in a row in a filler or nonword, or two slashes in a row between letters (`&-u--h`, `&~ga--ga`, `and//or`, `BALB//c`); a slash ending a filler, nonword or fragment (`&-uh/`, `&~gaga/`, `&+fr/`); and a slash before a word-final lengthening (`f/:`). The reason is the same for all four: a hyphen or slash that marks no boundary in a filler, nonword, fragment or omitted word is a typing slip, exactly as CHECK already rules it on ordinary words (its errors 11, 48 and 67). CHECK also rejects a slash in a word with no ASCII letter or digit (`/é`), an ASCII-only test that Chatter does not copy: the slash there opens a word of letters, which is legal (recorded in `spec/check-divergences.toml`). A word of slashes or hyphens alone has no letter either, which is E245. CLAN CHECK rejects the invalid files (its errors 11, 48 and 86) and accepts the controls, except that it also rejects some ordinary assigned characters (86): U+10000, assigned high-BMP letters and symbols, and the neighbors of the forbidden ranges. Those are recorded divergences, as the CHECK parity manifest entry for CHECK 86 decides.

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
| `a-slash-ending-a-word.cha` | A slash ending a word: a cited sound, a glued retrace, a compound, after lengthening, an omitted word, two replacement words | E243 line 6; E243 line 7; E243 line 8; E243 line 9; E243 line 10; E243 line 11; E243 line 12 |
| `fixed/a-slash-ending-a-word.cha` | The sound as `f@q`, the retrace as `[//]`, the slash removed | nothing |
| `a-slash-ending-a-filler-nonword-or-fragment.cha` | A slash ending a filler, a nonword and a fragment (stricter than CHECK, by ruling) | E243 line 6; E243 line 7; E243 line 8 |
| `fixed/a-slash-ending-a-filler-nonword-or-fragment.cha` | The slashes removed | nothing |
| `a-slash-before-lengthening-at-a-word-end.cha` | `f/:`: a slash ends the written text, lengthening after it (stricter than CHECK, by ruling) | E243 line 6 |
| `fixed/a-slash-before-lengthening-at-a-word-end.cha` | The sound as `f@q` | nothing |
| `two-slashes-in-a-row.cha` | Four slashes between letters, and two in a filler | E243 line 6; E243 line 7 |
| `fixed/two-slashes-in-a-row.cha` | One slash, or none | nothing |
| `two-slashes-between-letters.cha` | Two slashes between letters, `and//or` and `BALB//c` (stricter than CHECK, by ruling) | E243 line 6; E243 line 7 |
| `fixed/two-slashes-between-letters.cha` | One slash | nothing |
| `a-slash-opening-a-part-after-a-join.cha` | `ice+/cream`: a slash opening a compound part | E243 line 6 |
| `fixed/a-slash-opening-a-part-after-a-join.cha` | The slash removed | nothing |
| `a-slash-opening-a-fragment.cha` | `&+/f`: a slash opening a fragment, which reads as `+/` | E243 line 6 |
| `fixed/a-slash-opening-a-fragment.cha` | The slash removed | nothing |
| `slashes-between-written-characters.cha` | A slash between written characters, in every word category, in a replacement, before a join and before a suffix | nothing |
| `a-slash-opening-a-word.cha` | A slash opening a word, an omitted word, a filler, a nonword and a shortening | nothing |
| `a-slash-before-a-suffix-or-inside-a-shortening.cha` | A final slash before `@q` and `@s:fra`, and a slash at a shortening's edge | nothing |
| `a-slash-opening-a-word-of-non-ascii-letters.cha` | `/é`: a slash opening a word of letters outside ASCII (CHECK 48, a recorded divergence) | nothing |
| `a-hyphen-opening-a-word.cha` | A hyphen opening a word, before an apostrophe, a suffix, lengthening, after stress, before a non-ASCII letter, in a replacement and in a fragment | E243 line 6; E243 line 7; E243 line 8; E243 line 9; E243 line 10; E243 line 11; E243 line 12; E243 line 13; E243 line 14; E243 line 15 |
| `fixed/a-hyphen-opening-a-word.cha` | The cut-off word written whole or as `recog-`, the hyphen removed | nothing |
| `a-hyphen-after-a-blocking-mark.cha` | A hyphen after a blocking mark, which divides nothing (`≠-um`) | E243 line 6 |
| `fixed/a-hyphen-after-a-blocking-mark.cha` | The hyphen removed | nothing |
| `hyphens-opening-a-filler-nonword-or-omission.cha` | A hyphen opening a filler, a nonword, an omitted word and a nonword after a blocking mark (stricter than CHECK, by ruling) | E243 line 6; E243 line 7; E243 line 8; E243 line 9 |
| `fixed/hyphens-opening-a-filler-nonword-or-omission.cha` | The hyphen removed | nothing |
| `a-hyphen-opening-a-part-or-shortening.cha` | A hyphen opening a compound part, a clitic part and a shortening (twice) | E243 line 6; E243 line 7; E243 line 8; E243 line 9 |
| `fixed/a-hyphen-opening-a-part-or-shortening.cha` | The hyphen removed | nothing |
| `two-hyphens-in-a-row.cha` | Two hyphens in a word, an omitted word and a replacement | E243 line 6; E243 line 7; E243 line 8 |
| `fixed/two-hyphens-in-a-row.cha` | One hyphen | nothing |
| `two-hyphens-in-a-filler-or-nonword.cha` | Two hyphens in a filler and a nonword (stricter than CHECK, by ruling) | E243 line 6; E243 line 7 |
| `fixed/two-hyphens-in-a-filler-or-nonword.cha` | One hyphen | nothing |
| `a-hyphen-before-a-join-parenthesis-apostrophe-or-suffix.cha` | A hyphen before `+`, `~`, a shortening's `)`, an apostrophe and `@q` | E243 line 6; E243 line 7; E243 line 8; E243 line 9; E243 line 10 |
| `fixed/a-hyphen-before-a-join-parenthesis-apostrophe-or-suffix.cha` | The hyphen removed | nothing |
| `hyphens-after-written-material.cha` | A hyphen inside or ending a word, a replacement, a filler, a fragment and an omitted word, and beside lengthening | nothing |
| `hyphens-after-a-segment-repetition.cha` | A hyphen right after a segment-repetition mark, opening or closing (`↫-g-g↫go`, `↫uh-uh↫-um`) | nothing |
