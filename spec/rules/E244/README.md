# E244: Consecutive stress marks

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E244/README.md)

A stress mark stands immediately before the syllable it marks. Chatter reports E244 once for each word in which two or more stress marks are adjacent, primary or secondary, so that they mark the same syllable. Stress marks separated by syllabic material are not consecutive, though two primary marks in one word are still more than one primary stress (E247). Recovery elsewhere in the utterance does not make separated marks consecutive or hide a real run.

## The rule

- Stress marks in a word are separated by syllabic material.

## Why

Two marks before the same syllable give it two stress levels at once. CLAN CHECK accepts these files except where a shortening or bracket is also broken; Chatter is stricter.

CHAT manual:
[Primary Stress](https://talkbank.org/0info/manuals/CHAT.html#PrimaryStress_Element), [Secondary Stress](https://talkbank.org/0info/manuals/CHAT.html#SecondaryStress_Element).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-separated-earlier-stress-does-not-hide-a-later-duplicate-r.cha` | A separated earlier stress does not hide a later duplicate run | E247 line 6; E244 line 6 |
| `adjacent-mixed-stress-requires-author-judgment.cha` | Adjacent mixed stress requires author judgment | E244 line 6 |
| `an-earlier-secondary-marker-does-not-hide-a-primary-duplicat.cha` | An earlier secondary marker does not hide a primary duplicate | E247 line 6; E244 line 6 |
| `duplicate-primary-stress-in-a-clean-word-retains-its-local-p.cha` | Duplicate primary stress in a clean word retains its local proposal | E316 line 6; E247 line 6; E244 line 6 |
| `duplicate-primary-stress-in-a-complete-shortened-word.cha` | Duplicate primary stress in a complete shortened word | E247 line 6; E244 line 6 |
| `duplicate-primary-stress-with-a-missing-shortening-close.cha` | Duplicate primary stress with a missing shortening close | E316 line 6; E247 line 6; E244 line 6 |
| `duplicate-primary-stress-with-an-interior-shortening-fault.cha` | Duplicate primary stress with an interior shortening fault | E316 line 6; E247 line 6; E244 line 6 |
| `duplicate-run-ends-before-a-separated-later-primary-marker.cha` | Duplicate run ends before a separated later primary marker | E247 line 6; E244 line 6 |
| `secondary-marker-precedes-a-separated-primary-marker.cha` | Secondary marker precedes a separated primary marker | nothing |
| `secondary-only-duplicates-are-not-primary-stress-repairs.cha` | Secondary-only duplicates are not primary-stress repairs | E250 line 6; E244 line 6 |
| `separated-primary-and-secondary-stress.cha` | Stress marks separated by syllabic material | nothing |
| `separated-stress-in-a-complete-shortened-word.cha` | Separated stress in a complete shortened word | nothing |
| `separated-stress-remains-nonconsecutive-with-a-later-stray-b.cha` | Separated stress remains nonconsecutive with a later stray bracket | E316 line 6 |
| `separated-stress-with-a-missing-shortening-close.cha` | Separated stress with a missing shortening close | E316 line 6 |
| `separated-stress-with-an-interior-shortening-fault.cha` | Separated stress with an interior shortening fault | E316 line 6 |
| `three-primary-markers-before-a-later-secondary-marker.cha` | Three primary markers before a later secondary marker | E247 line 6; E244 line 6 |
| `two-primary-stress-marks-in-a-row.cha` | Two primary stress marks in a row | E247 line 6; E244 line 6 |
| `two-separated-duplicate-runs-belong-to-one-word-level-findin.cha` | Two separated duplicate runs belong to one word-level finding | E247 line 6; E244 line 6 |
| `two-separated-primary-positions-remain-a-separate-policy-que.cha` | Two separated primary stresses: not consecutive, but two primaries | E247 line 6 |
