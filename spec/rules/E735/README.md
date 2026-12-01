# E735: Malformed syllabification unit

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E735/README.md)

`%modsyl` and `%phosyl` write each phone followed by a colon and its constituent code (`k:O` for an onset), so `kæt` is `k:Oæ:Nt:C`. A pause stands alone (`(1.5)`). Chatter reports E735 on the tier when a unit is not of that form: a phone with no code, a code with no phone, or a colon with no code after it. An unknown code is E736.

## The rule

- Every unit of `%modsyl` and `%phosyl` is a phone, a colon and a code.

## Why

Syllable analyses read the code of every phone; a unit without one cannot be read. This is the Phon tiers specification, which Chatter follows for these tiers. CLAN CHECK rejects the file whose first unit has no phone (its error 11) and accepts the other malformed units; Chatter is stricter. CHECK rejects the control with pauses on every tier (its error 57) only for its `%phoaln` pause pair, which the specification writes this way; that is a recorded divergence.

Specification:
[Phon CHAT tiers 1.0 (draft) at commit `c9fc8966`](https://github.com/speechmetrics/phon-chat-tiers/blob/c9fc896612fe251e4b147e32e1a8c97904335f83/spec/phon-chat-tiers.md), section 1.

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `unit-with-no-phone.cha` | `:O`, a code with no phone | E735 line 8 |
| `complete-units-control.cha` | Three complete words and a timed pause | nothing |
| `separators-and-code-missing.cha` | Units with their colons or last code removed | E735 line 8 |
| `large-pauses-control.cha` | Pauses too long for a machine-sized number | nothing |
| `pauses-on-every-tier-control.cha` | A pause on every Phon tier, paired on `%phoaln` | nothing |
| `a-glued-pause-pair-on-phosyl.cha` | Two pauses written without a space between them on `%phosyl` | E735 line 8 |
