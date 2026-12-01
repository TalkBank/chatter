# E741: %phoaln actual side does not spell %pho

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E741/README.md)

The right side of each `%phoaln` pair is a `%pho` phone. Chatter reports E741 on `%phoaln` when the right sides of a word, `∅` aside, spell something other than the `%pho` word in its slot. Marks are left out of the comparison as on the model side (E740).

## The rule

- The right sides of each `%phoaln` word spell the `%pho` word of its slot, without its marks.

When the %pho list ends first, the remaining slot requires `∅` on the actual side.

## Why

The alignment is of the `%pho` phones; a actual side that spells other phones aligns a different word. This is the Phon tiers specification, which Chatter follows for these tiers (its rule 2.4). CLAN CHECK accepts these files; Chatter is stricter. CHECK rejects the pause files (its error 57, its main-tier rule against a pause glued to a word), reading `↔(` as a glued pause; the specification pairs a pause with itself this way, and the legal ones are recorded divergences.

Specification:
[Phon CHAT tiers 1.0 (draft) at commit `c9fc8966`](https://github.com/speechmetrics/phon-chat-tiers/blob/c9fc896612fe251e4b147e32e1a8c97904335f83/spec/phon-chat-tiers.md), section 2, rule 2.4.

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `actual-phones-differ-from-pho.cha` | Right sides `kæ` where `%pho` has `kæt` | E741 line 9 |
| `linking-tie-control.cha` | `%pho` with a linking tie `‿`, aligned without it | nothing |
| `pause-on-both-tiers-control.cha` | `(..)↔(..)` for a pause on both tiers | nothing |
| `wrong-actual-phone-after-a-pause.cha` | `b` on the right after the pause, where `%pho` has `d` | E741 line 9 |
| `large-minutes-and-seconds-pause-control.cha` | A minutes-and-seconds pause too long for a machine-sized number | nothing |
| `syllable-breaks-control.cha` | `%pho` with a syllable break, aligned without it | nothing |
| `diacritic-moved-to-the-next-phone.cha` | `b↔ʰb`: the diacritic moved off its base | E741 line 9 |
| `phone-boundaries-control.cha` | `aʰ↔aʰ`: the diacritic with its base | nothing |
| `actual-phone-without-an-actual-word.cha` | The actual list ends first in both utterances. The first tail uses `∅`; the second claims a phone. | E714 line 6; E714 line 10; E741 line 13 |
