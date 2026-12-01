# E388: Replacement on a nonword

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E388/README.md)

A replacement `[: text]` gives the standard form of the word it follows. Chatter reports E388 at a replacement on a nonword (`&~`), whatever features the nonword carries: a form suffix, lengthening, syllable pauses or paired prosodic markers. Each invalid file differs from its control only by the replacement.

## The rule

- A nonword carries no replacement.

## Why

A nonword is marked as not a word of the language, so it has no standard form; its features do not make it one. CLAN CHECK rejects the same files (its error 141) and accepts the controls.

CHAT manual:
[Replacement](https://talkbank.org/0info/manuals/CHAT.html#Replacement_Scope).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `replacement-on-a-nonword.cha` | A replacement on a nonword | E388 line 6 |
| `a-nonword-on-its-own.cha` | A nonword on its own | nothing |
| `replacement-on-a-nonword-with-a-form-suffix.cha` | A replacement on a nonword with a form suffix | E388 line 7 |
| `nonword-with-a-form-suffix.cha` | A nonword with a form suffix | nothing |
| `replacement-on-a-lengthened-nonword.cha` | A replacement on a lengthened nonword | E388 line 7 |
| `lengthened-nonword.cha` | A lengthened nonword | nothing |
| `replacement-on-a-nonword-with-repeated-lengthening.cha` | A replacement on a nonword with repeated lengthening | E388 line 7 |
| `nonword-with-repeated-lengthening.cha` | A nonword with repeated lengthening | nothing |
| `replacement-on-a-nonword-with-a-syllable-pause.cha` | A replacement on a nonword with a syllable pause | E388 line 7 |
| `nonword-with-a-syllable-pause.cha` | A nonword with a syllable pause | nothing |
| `replacement-on-a-nonword-with-two-syllable-pauses.cha` | A replacement on a nonword with two syllable pauses | E388 line 7 |
| `nonword-with-two-syllable-pauses.cha` | A nonword with two syllable pauses | nothing |
| `replacement-on-a-nonword-with-four-syllable-pauses.cha` | A replacement on a nonword with four syllable pauses | E388 line 7 |
| `nonword-with-four-syllable-pauses.cha` | A nonword with four syllable pauses | nothing |
| `replacement-on-a-nonword-with-paired-prosodic-markers.cha` | A replacement on a nonword with paired prosodic markers | E388 line 7 |
| `nonword-with-paired-prosodic-markers.cha` | A nonword with paired prosodic markers | nothing |
