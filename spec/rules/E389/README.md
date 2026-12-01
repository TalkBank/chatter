# E389: Replacement on a filler

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E389/README.md)

A replacement `[: text]` gives the standard form of the word it follows. Chatter reports E389 at a replacement on a filler (`&-`), with or without lengthening or a form suffix. Each invalid file differs from its control only by the replacement.

## The rule

- A filler carries no replacement.

## Why

A filler is a hesitation sound with no standard form, and MOR leaves it out. CLAN CHECK rejects the same files (its error 141) and accepts the controls.

CHAT manual:
[Filler](https://talkbank.org/0info/manuals/CHAT.html#Filler_Code), [Replacement](https://talkbank.org/0info/manuals/CHAT.html#Replacement_Scope).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `replacement-on-a-filler.cha` | A replacement on a filler | E389 line 6 |
| `a-filler-on-its-own.cha` | A filler on its own | nothing |
| `replacement-on-a-lengthened-filler.cha` | A replacement on a lengthened filler | E389 line 7 |
| `lengthened-filler.cha` | A lengthened filler | nothing |
| `replacement-on-a-filler-with-interior-lengthening.cha` | A replacement on a filler with interior lengthening | E389 line 7 |
| `filler-with-interior-lengthening.cha` | A filler with interior lengthening | nothing |
| `replacement-on-a-filler-with-a-form-suffix.cha` | A replacement on a filler with a form suffix | E389 line 7 |
| `filler-with-a-form-suffix.cha` | A filler with a form suffix | nothing |
| `a-replacement-on-a-filler-ending-in-a-filler-marker.cha` | `&-erm@b [: pause&-]`: a replacement on a filler, whose replacement ends in `&-` | E342 line 6; E389 line 6 |
