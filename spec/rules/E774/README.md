# E774: Pause on one Phon source tier only

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E774/README.md)

`%phoaln` pairs the words of `%mod` and `%pho` by position, and each slot holds a pause on both tiers or on neither. Chatter reports E774 on the source tier holding a pause the other lacks at that position, and checks nothing else on `%phoaln`. A pause on one tier only is also a count mismatch with the main line (E715 or E734), or a pause away from the main tier's (E775).

## The rule

- `%mod` and `%pho` hold their pauses at the same positions.

## Why

A pause aligned with a word aligns nothing. This is the Phon tiers specification, which Chatter follows for these tiers (its rule 2.8). CLAN CHECK accepts the files with the pause on `%mod` and rejects those with it on `%pho` (its error 57, reading the `%phoaln` pause pair as a glued pause); the legal control is a recorded divergence.

Specification:
[Phon CHAT tiers 1.0 (draft) at commit `c9fc8966`](https://github.com/speechmetrics/phon-chat-tiers/blob/c9fc896612fe251e4b147e32e1a8c97904335f83/spec/phon-chat-tiers.md), rule 2.8.

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-large-minutes-and-seconds-pause-on-mod-alone.cha` | A large minutes-and-seconds pause on %mod alone | E774 line 7; E734 line 6 |
| `a-large-timed-pause-on-pho-alone.cha` | A large timed pause on %pho alone | E774 line 8; E715 line 6 |
| `a-minutes-and-seconds-pause-on-mod-alone.cha` | A minutes-and-seconds pause on %mod alone | E774 line 7; E734 line 6 |
| `a-missing-word-is-not-a-pause.cha` | A missing word is not a pause | E774 line 7; E734 line 6 |
| `a-one-sided-pause-precedes-a-wrong-actual-segment.cha` | A one-sided pause precedes a wrong actual segment | E774 line 7; E734 line 6 |
| `a-one-sided-pause-precedes-a-wrong-model-segment.cha` | A one-sided pause precedes a wrong model segment | E774 line 8; E715 line 6 |
| `a-one-sided-pause-precedes-an-empty-pair-side.cha` | A one-sided pause precedes an empty pair side | E774 line 8; E715 line 6 |
| `a-one-sided-pause-precedes-the-slot-count-on-mod.cha` | A one-sided pause precedes the slot count on %mod | E774 line 7; E734 line 6 |
| `a-one-sided-pause-precedes-the-slot-count.cha` | A one-sided pause precedes the slot count | E774 line 8; E715 line 6 |
| `a-pause-on-mod-alone-before-the-first-word.cha` | A pause on %mod alone, before the first word | E774 line 7; E734 line 6 |
| `a-pause-on-pho-alone-before-the-first-word.cha` | A pause on %pho alone, before the first word | E774 line 8; E715 line 6 |
| `a-pause-on-the-main-line-mod-and-pho-is-one-slot.cha` | A pause on the main line, %mod and %pho is one slot | nothing |
| `a-pause-opposite-a-phonetic-group.cha` | A pause opposite a phonetic group | E774 line 7; E775 line 6 |
| `a-timed-pause-on-pho-alone.cha` | A timed pause on %pho alone | E774 line 8; E715 line 6 |
| `pauses-at-different-positions-on-the-two-tiers.cha` | Pauses at different positions on the two tiers | E774 line 7; E775 line 6 |
| `a-brace-inside-a-phoaln-pause.cha` | A `{` inside a timed pause on `%phoaln` | E774 line 7; E734 line 6 |
| `a-later-one-sided-pause-after-a-matching-pause.cha` | The second model pause faces a spoken word after a shared first pause | E774 line 7; E714 line 6 |
| `the-actual-pause-is-first-after-a-matching-pause.cha` | After a shared first pause, the next actual pause precedes the next model pause | E774 line 8; E775 line 6 |
