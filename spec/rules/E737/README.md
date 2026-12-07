# E737: %modsyl does not spell %mod

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E737/README.md)

Each `%modsyl` word gives the phones of the `%mod` word in the same position, each with its constituent code, and a pause is written as on `%mod`. Chatter reports E737 on `%modsyl` when its units, read without their codes, spell something other than the `%mod` word, or its pause differs. A malformed `%mod` is that tier's own error, and E737 is not reported from it.

## The rule

- Each `%modsyl` word, without its codes, is the `%mod` word in the same position.
- A pause on `%modsyl` is the pause on `%mod`, written the same way.

## Why

The syllabification describes the phones of `%mod`; units that spell other phones describe a different word. This is the Phon tiers specification, which Chatter follows for these tiers (its rule 1.3). CLAN CHECK accepts these files; Chatter is stricter. CHECK rejects the unclosed group (its error 128), as Chatter does.

Specification:
[Phon CHAT tiers 1.0 (draft) at commit `c9fc8966`](https://github.com/speechmetrics/phon-chat-tiers/blob/c9fc896612fe251e4b147e32e1a8c97904335f83/spec/phon-chat-tiers.md), section 1, rule 1.3.

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `modsyl-phones-differ-from-mod.cha` | `k:Oæ:N` where `%mod` has `kæt` | E737 line 8 |
| `pause-before-the-word-control.cha` | `(.)` on both `%mod` and `%modsyl` | nothing |
| `pause-length-differs.cha` | `(.)` on `%modsyl` where `%mod` has `(..)` | E737 line 8 |
| `pause-in-place-of-a-word.cha` | `(.)` on `%modsyl` where `%mod` has the word `a` | E737 line 8 |
| `every-pause-form-control.cha` | `(..)`, `(...)`, `(1.5)` and `(1:02.5)` on both tiers | nothing |
| `timed-pause-duration-differs.cha` | One timed pause with another duration on `%modsyl` | E737 line 8 |
| `grouped-source-phones-control.cha` | `%mod` phones in a group `‹k æ t›`, syllabified as one word | nothing |
| `a-one-part-source-group-reconstructs-as-one-word.cha` | The single part of `‹kæt›` supplies the complete word for `%modsyl` reconstruction | nothing |
| `unclosed-source-group.cha` | An unclosed group on `%mod`: that error, and no E737 | E342 line 7 |
| `pause-in-place-of-a-closed-group.cha` | `(.)` where `%mod` has a closed group | E737 line 8 |
| `large-pause-spelled-differently.cha` | A pause too long for a machine-sized number, spelled differently on the two tiers | E737 line 8 |
