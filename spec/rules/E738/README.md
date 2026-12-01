# E738: %phosyl does not spell %pho

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E738/README.md)

Each `%phosyl` word gives the phones of the `%pho` word in the same position, each with its constituent code, and a pause is written as on `%pho`. Chatter reports E738 on `%phosyl` when its units, read without their codes, spell something other than the `%pho` word, or its pause differs. A malformed `%pho` is that tier's own error, and E738 is not reported from it.

## The rule

- Each `%phosyl` word, without its codes, is the `%pho` word in the same position.
- A pause on `%phosyl` is the pause on `%pho`, written the same way.

## Why

The syllabification describes the phones of `%pho`; units that spell other phones describe a different word. This is the Phon tiers specification, which Chatter follows for these tiers (its rule 1.3). CLAN CHECK accepts these files; Chatter is stricter. CHECK rejects the unclosed group (its error 128), as Chatter does.

Specification:
[Phon CHAT tiers 1.0 (draft) at commit `c9fc8966`](https://github.com/speechmetrics/phon-chat-tiers/blob/c9fc896612fe251e4b147e32e1a8c97904335f83/spec/phon-chat-tiers.md), section 1, rule 1.3.

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `phosyl-phones-differ-from-pho.cha` | Units that leave out a phone of `kæt` | E738 line 8 |
| `pause-before-the-word-control.cha` | `(.)` on both `%pho` and `%phosyl` | nothing |
| `pause-length-differs.cha` | A pause of another length on `%phosyl` | E738 line 8 |
| `pause-in-place-of-a-word.cha` | `(.)` on `%phosyl` where `%pho` has the word `a` | E738 line 8 |
| `every-pause-form-control.cha` | `(..)`, `(...)`, `(1.5)` and `(1:02.5)` on both tiers | nothing |
| `timed-pause-duration-differs.cha` | One timed pause with another duration on `%phosyl` | E738 line 8 |
| `grouped-source-phones-control.cha` | `%pho` phones in a group `‹k æ t›`, syllabified as one word | nothing |
| `unclosed-source-group.cha` | An unclosed group on `%pho`: that error, and no E738 | E342 line 7 |
| `large-pause-spelled-differently.cha` | A pause too long for a machine-sized number, spelled differently on the two tiers | E738 line 8 |
