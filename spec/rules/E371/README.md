# E371: Pause inside a phonological group

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E371/README.md)

A phonological group `‹...›` marks words pronounced as one unit. Chatter reports E371 once for each such group that holds a pause (`(.)`, `(..)`, `(...)` or a timed pause), however deeply the group or the pause is enclosed in other content.

## The rule

- A phonological group holds no pause.
- A pause outside the group, or a group with no pause, is legal.

## Why

A pause between words says they were not pronounced as one unit, which is what the group asserts, so the two contradict each other. The manual defines the group and the pause separately and does not state the exclusion; Chatter enforces it. CLAN CHECK accepts most of these files; Chatter is stricter.

CHAT manual:
[Phonological Group](https://talkbank.org/0info/manuals/CHAT.html#Phonological_Group), [Pause](https://talkbank.org/0info/manuals/CHAT.html#Pause_Marker).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-group-without-a-pause.cha` | A group without a pause | nothing |
| `pause-in-pho-group.cha` | A pause inside a phonological group | E371 line 6 |
| `phonological-group-inside-an-angle-group.cha` | Phonological group inside an angle group | E371 line 6 |
| `phonological-group-inside-a-quotation.cha` | Phonological group inside a quotation | E371 line 6 |
| `phonological-group-inside-a-sign-group.cha` | Phonological group inside a sign group | E371 line 6 |
| `pause-inside-an-enclosed-angle-group.cha` | Pause inside an enclosed angle group | E371 line 6 |
| `pause-inside-an-enclosed-retrace.cha` | Pause inside an enclosed retrace | E371 line 6 |
| `pause-inside-an-enclosed-quotation.cha` | Pause inside an enclosed quotation | E371 line 6 |
| `multiple-pauses-in-one-group.cha` | Multiple pauses in one group, reported once | E371 line 6 |
| `two-offending-groups.cha` | Two offending groups | E371 line 6; E371 line 6 |
| `pause-outside-a-phonological-group.cha` | Pause outside a phonological group | nothing |
| `nested-groups-without-a-pause.cha` | A quotation around an angle, a sign and a phonological group, with no pause | nothing |
