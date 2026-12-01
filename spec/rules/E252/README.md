# E252: Syllable pause not between spoken material

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E252/README.md)

The syllable-pause marker `^` marks a pause between two syllables of one word, as in the CHAT manual's `rhi^noceros`. Chatter reports E252 at a `^` without spoken material of the same word on both sides: at the start or end of a word, or with only overlap or underline markers between it and the word's edge.

## The rule

- A syllable-pause marker has spoken material of its word before it and after it.

## Why

A pause between syllables needs a syllable on each side; at a word's edge it marks nothing the word contains. Overlap and underline markers are not spoken material, so a caret beside them at the edge is still at the edge. CLAN CHECK rejects a trailing caret (65) and accepts the leading and stacked forms; Chatter is stricter.

The stacked files put many unindexed tops on one speaker, which the overlap relation cannot pair; their W347 warnings leave the controls valid and are not this rule.

CHAT manual:
[Prosody Within Words](https://talkbank.org/0info/manuals/CHAT.html#X67454).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-leading-syllable-pause-marker-is-invalid.cha` | A caret at the start of a word | E252 line 8 |
| `a-trailing-syllable-pause-marker-is-invalid.cha` | A caret at the end of a word | E252 line 6 |
| `a-pause-between-two-syllabic-parts-is-legal.cha` | A caret between two syllables | nothing |
| `admitted-whole-file-control.cha` | Carets between syllables inside stacked overlap markers | W347 line 8 |
| `pause-before-all-leading-markers.cha` | A caret before a word's leading overlap markers | E252 line 8; W347 line 8 |
| `pause-after-the-first-overlap-marker.cha` | A caret after a word's first overlap marker | E252 line 8; W347 line 8 |
| `pause-after-all-spoken-and-overlap-content.cha` | A caret after all of a word's spoken and overlap content | E252 line 8; W347 line 8 |
| `pause-after-a-leading-underline-boundary.cha` | A caret just inside a leading overlap marker | E252 line 8; W347 line 8 |
| `a-nonword-with-an-overlap-marker-and-syllable-pauses.cha` | `&~>ba^ba^ba`: a nonword prefix before an overlap marker, then syllable pauses | E252 line 6; E316 line 6 |
