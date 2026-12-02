# E775: Pause away from the main tier's

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E775/README.md)

The main tier, `%mod` and `%pho` pair their items by position, and an inter-word pause is one of them. Chatter reports E775 on the utterance when `%mod` or `%pho` has as many items as the main tier but its pauses stand elsewhere: a pause meets a word on the other tier. A count that differs is that tier's own count error (E714, E734).

## The rule

- A pause stands at the same position on the main tier, `%mod` and `%pho`; its spelling may differ.

## Why

A pause aligned with a word aligns nothing. By the maintainer's standing ruling, Chatter validates the Phon tiers natively by the Phon specification, here by its pause rules. CLAN CHECK accepts these files; Chatter is stricter.

Specification:
[Phon CHAT tiers 1.0 (draft) at commit `c9fc8966`](https://github.com/speechmetrics/phon-chat-tiers/blob/c9fc896612fe251e4b147e32e1a8c97904335f83/spec/phon-chat-tiers.md), section 1, Pauses.

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-count-mismatch-is-reported-by-the-count-alone.cha` | A count mismatch is reported by the count alone | E734 line 6 |
| `a-count-mismatch-on-pho-is-reported-by-the-count-alone.cha` | A count mismatch on %pho is reported by the count alone | E714 line 6 |
| `a-main-tier-pause-meets-a-word-on-pho.cha` | A main tier pause meets a word on %pho | E775 line 6 |
| `a-misplaced-pause-on-both-tiers-after-an-overlap-group.cha` | A misplaced pause on both tiers, after an overlap group | E775 line 6; E775 line 6 |
| `a-pause-inside-a-group-stands-at-its-own-position.cha` | A pause inside a group stands at its own position | E775 line 6 |
| `a-pause-token-on-mod-meets-a-main-tier-word.cha` | A pause token on %mod meets a main tier word | E775 line 6 |
| `a-timed-pause-at-the-same-position-spelled-alike.cha` | A timed pause at the same position, spelled alike | nothing |
| `each-pause-at-the-same-position-on-all-three-tiers.cha` | Each pause at the same position on all three tiers | nothing |
| `the-main-tier-pause-comes-first-the-mod-pause-second.cha` | The main tier pause comes first, the %mod pause second | E775 line 6 |
| `the-main-tier-pause-comes-first-the-pho-pause-second.cha` | The main tier pause comes first, the %pho pause second | E775 line 6 |
| `the-pauses-at-one-position-need-not-be-spelled-alike.cha` | The pauses at one position need not be spelled alike | nothing |
| `several-pause-types-at-matching-positions.cha` | Short, medium and timed pauses in matching slots across the main, model and actual tiers | nothing |
