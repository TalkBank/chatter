# E727: %phoaln word count differs from its source slots

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E727/README.md)

`%phoaln` aligns `%mod` with `%pho` word by word. The two tiers define its slots: their words pair up in order, and when one tier runs out, each remaining word of the other has a slot of its own. A pause is a word and pairs with itself (`(.)↔(.)`). Chatter reports E727 on `%phoaln` when its number of words differs from the number of slots. An insertion or deletion pair (`∅↔a`, `a↔∅`) belongs inside a slot and cannot make a new one.

## The rule

- `%phoaln` has one word for each slot of `%mod` and `%pho`.

## Why

Each `%phoaln` word aligns the phones of one slot; with a word missing or extra, the alignment describes the wrong words. This is the Phon tiers specification, which Chatter follows for these tiers (its definition D5 and rule 2.5). CLAN CHECK accepts the files with a count error; Chatter is stricter. CHECK rejects the pause controls (its error 57, the main-tier rule against a pause glued to a word), reading `↔(.)` as a glued pause; the specification's own example pairs a pause exactly this way, and these are recorded divergences.

Specification:
[Phon CHAT tiers 1.0 (draft) at commit `c9fc8966`](https://github.com/speechmetrics/phon-chat-tiers/blob/c9fc896612fe251e4b147e32e1a8c97904335f83/spec/phon-chat-tiers.md), section 2.

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `two-slots-one-alignment-word.cha` | Two words on `%mod` and `%pho`, one on `%phoaln` | E727 line 10 |
| `insertion-pair-as-an-extra-word.cha` | An insertion pair written as a word of its own | E727 line 9; E740 line 9; E740 line 9; E741 line 9; E741 line 9 |
| `deletion-pair-as-an-extra-word.cha` | A deletion pair written as a word of its own | E727 line 9; E740 line 9; E740 line 9; E741 line 9; E741 line 9 |
| `pause-on-both-tiers-control.cha` | `(.)` on both tiers, aligned as `(.)↔(.)` | nothing |
| `alignment-word-missing-after-a-pause.cha` | The same, with the last word's alignment missing | E727 line 9 |
| `timed-pause-control.cha` | A timed pause `(1.5)` on both tiers | nothing |
| `minutes-and-seconds-pause-control.cha` | A pause `(1:02.5)` on both tiers | nothing |
