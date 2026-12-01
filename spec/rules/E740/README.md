# E740: %phoaln model side does not spell %mod

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E740/README.md)

The left side of each `%phoaln` pair is a `%mod` phone. Chatter reports E740 on `%phoaln` when the left sides of a word, `∅` aside, spell something other than the `%mod` word in its slot. The marks of `%mod` (stress, syllable breaks, the intra-word pause `^`, compound and linking marks, tone numbers) are left out of the comparison, and a diacritic belongs to the phone before it.

## The rule

- The left sides of each `%phoaln` word spell the `%mod` word of its slot, without its marks.

When the %mod list ends first, the remaining slot requires `∅` on the model side.

## Why

The alignment is of the `%mod` phones; a model side that spells other phones aligns a different word. This is the Phon tiers specification, which Chatter follows for these tiers (its rule 2.3). CLAN CHECK accepts these files; Chatter is stricter. CHECK rejects the pause files (its error 57, its main-tier rule against a pause glued to a word), reading `↔(` as a glued pause; the specification pairs a pause with itself this way, and the legal ones are recorded divergences.

Specification:
[Phon CHAT tiers 1.0 (draft) at commit `c9fc8966`](https://github.com/speechmetrics/phon-chat-tiers/blob/c9fc896612fe251e4b147e32e1a8c97904335f83/spec/phon-chat-tiers.md), section 2, rule 2.3.

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `model-phones-differ-from-mod.cha` | Left sides `kæ` where `%mod` has `kæt` | E740 line 9 |
| `pause-on-both-tiers-control.cha` | `(.)↔(.)` for a pause on both tiers | nothing |
| `wrong-model-phone-after-a-pause.cha` | `b` on the left after the pause, where `%mod` has `d` | E740 line 9 |
| `large-timed-pause-control.cha` | A pause too long for a machine-sized number, on both tiers | nothing |
| `intra-word-pause-control.cha` | `%mod` with stress and `^`, aligned without them | nothing |
| `source-marks-control.cha` | `%mod` with every kind of mark, aligned without them | nothing |
| `diacritic-moved-to-the-next-phone.cha` | `ʰb↔ʰb`: the diacritic moved off its base on both sides | E740 line 9; E741 line 9 |
| `diacritic-on-its-base-control.cha` | `aʰ↔aʰ`: the diacritic with its base | nothing |
| `model-phone-without-a-model-word.cha` | The model list ends first in both utterances. The first tail uses `∅`; the second claims a phone. | E733 line 6; E733 line 10; E740 line 13 |
