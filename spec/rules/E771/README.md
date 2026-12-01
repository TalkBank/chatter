# E771: Phon tier without its source tier

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E771/README.md)

`%modsyl` needs `%mod`, `%phosyl` and `%phoint` need `%pho`, and `%phoaln` needs both. Chatter reports E771 on the Phon tier when its source tier is missing, before checking the tier itself. The same names with an `x` (`%xmodsyl`) are user-defined tiers, not Phon tiers, and are flagged only as looking like commented-out standard tiers (W111).

## The rule

- A Phon tier's source tiers are present.

## Why

A Phon tier describes its source; without the source it describes nothing. This is the Phon tiers specification, which Chatter follows for these tiers (its rules 1.5, 2.6 and 3.7). CLAN CHECK accepts these files; Chatter is stricter.

Specification:
[Phon CHAT tiers 1.0 (draft) at commit `c9fc8966`](https://github.com/speechmetrics/phon-chat-tiers/blob/c9fc896612fe251e4b147e32e1a8c97904335f83/spec/phon-chat-tiers.md), rules 1.5, 2.6 and 3.7.

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `canonical-actual-syllables-require-their-source.cha` | Canonical actual syllables require their source | E771 line 7 |
| `canonical-alignment-requires-its-sources.cha` | Canonical alignment requires its sources | E771 line 7 |
| `canonical-intervals-require-their-source.cha` | Canonical intervals require their source | E771 line 8 |
| `canonical-model-syllables-require-their-source.cha` | Canonical model syllables require their source | E771 line 7 |
| `former-x-prefixed-forms-remain-uninterpreted-custom-tiers.cha` | Former x-prefixed forms remain uninterpreted custom tiers | W111 line 7; W111 line 8; W111 line 9; W111 line 10 |
| `missing-alignment-sources-precede-an-empty-pair-side.cha` | Missing alignment sources precede an empty pair side | E771 line 7 |
| `missing-interval-source-precedes-a-missing-bullet.cha` | Missing interval source precedes a missing bullet | E771 line 7 |
| `missing-syllabification-source-precedes-malformed-units.cha` | Missing syllabification source precedes malformed units | E771 line 7 |
