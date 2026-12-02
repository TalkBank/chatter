# E753: Word made only of repetition segments

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E753/README.md)

`↫...↫` marks a repeated segment of a word, as in `↫p↫parents`: the segment repeats part of a word that is there. Chatter reports E753 on the utterance for a word whose whole spoken material is inside the marks.

## The rule

- A word with repetition segments has material outside them.

## Why

A repetition of part of a word that is not there repeats nothing. The maintainer ruled it illegal on 2026-12-02 (a form CLAN CHECK or common sense calls illegal is illegal in Chatter); CLAN CHECK reports it (its error 151) only in the CLAN application, and accepts the first file here; Chatter is stricter.

CHAT manual:
[Repeated Segment](https://talkbank.org/0info/manuals/CHAT.html#RepeatedSegment_Delimiter).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `whole-word-in-repetition-marks.cha` | `↫hi↫` | E753 line 6 |
| `repetition-among-other-markup-faults.cha` | `↫ba↫` among unbalanced markup, each reported in source order | E357 line 7; E356 line 7; E230 line 7; E230 line 7; E753 line 7 |
| `repetition-in-a-replacement-control.cha` | `bay [: ↫ba↫]`: the replacement's word is checked as its own | nothing |
