# E773: Source word Phon cannot read

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E773/README.md)

The words of `%mod` and `%pho` are built from phones: a base glyph with its diacritics, length and tone marks, joined by ties, with stress, syllable, compound and intonation marks between them, from the specification's character inventory. Chatter reports E773 on the source tier for each word it cannot build that way, when the tier has a Phon companion and also when it has none.

## The rule

- Every `%mod` and `%pho` word is built from phones as the specification defines.

## Why

The Phon tiers align and time phones; a word with no readable phones gives them nothing. This is the Phon tiers specification, which Chatter follows for these tiers (its definition D8 and rule 4.1). CLAN CHECK accepts most of these files and rejects some (its errors 11 and 57); Chatter is stricter.

Specification:
[Phon CHAT tiers 1.0 (draft) at commit `c9fc8966`](https://github.com/speechmetrics/phon-chat-tiers/blob/c9fc896612fe251e4b147e32e1a8c97904335f83/spec/phon-chat-tiers.md), definition D8 and rule 4.1.

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-character-outside-the-phon-inventory.cha` | A character outside the Phon inventory | E773 line 8 |
| `a-compound-marker-at-the-end-of-a-word.cha` | A compound marker at the end of a word | E773 line 8 |
| `a-doubled-compound-marker.cha` | A doubled compound marker | E773 line 8 |
| `a-joining-mark-at-the-end-of-a-word-has-no-phone-after-it.cha` | A joining mark at the end of a word has no phone after it | E773 line 7 |
| `a-length-mark-cannot-follow-a-compound-marker.cha` | `a+ːa` puts a length mark after the compound marker, before the next phone | E773 line 7 |
| `a-phonetic-group-made-only-of-marks-has-no-base-glyph.cha` | A phonetic group made only of marks has no base glyph | E773 line 7 |
| `a-reversal-stroke-cannot-follow-a-length-mark.cha` | `aː̵` puts the reversal stroke after a length mark | E773 line 7 |
| `a-reversal-stroke-needs-an-open-phone.cha` | `̵a` begins with a reversal stroke before any phone | E773 line 7 |
| `a-stress-mark-may-stand-beside-a-joining-mark.cha` | A stress mark may stand beside a joining mark | nothing |
| `a-stress-marker-alone-has-no-base-glyph.cha` | A stress marker alone has no base glyph | E773 line 7 |
| `a-timed-pause-without-its-dot.cha` | A timed pause without its dot | E773 line 7; E773 line 8 |
| `a-tone-number-cannot-interrupt-a-phonetic-prefix.cha` | `ⁿ²a` puts a tone number between a prefix diacritic and its base | E773 line 7 |
| `a-tone-number-cannot-stand-beside-a-joining-mark.cha` | A tone number cannot stand beside a joining mark | E773 line 7 |
| `adjacent-syllable-boundaries-are-not-a-source-word.cha` | Adjacent syllable boundaries are not a source word | E773 line 7 |
| `an-intonation-marker-alone-has-no-base-glyph.cha` | An intonation marker alone has no base glyph | E773 line 7 |
| `an-intraword-pause-cannot-interrupt-a-phonetic-prefix.cha` | `ⁿ^a` puts an intraword pause between a prefix diacritic and its base | E773 line 7 |
| `combining-diacritic-cannot-attach-across-a-tone-number.cha` | Combining diacritic cannot attach across a tone number | E773 line 7 |
| `each-refused-word-is-reported.cha` | Each refused word is reported | E773 line 7; E773 line 7 |
| `every-part-of-a-phonetic-group-needs-its-own-base-glyph.cha` | Every part of a phonetic group needs its own base glyph | E773 line 8 |
| `final-prefix-diacritic-belongs-to-the-preceding-phone.cha` | Final prefix diacritic belongs to the preceding phone | nothing |
| `initial-suffix-diacritic-prefixes-the-following-base.cha` | Initial suffix diacritic prefixes the following base | nothing |
| `joining-mark-at-the-start-of-a-word.cha` | A joining mark at the start of a word has no phone before it | E773 line 8 |
| `marks-bind-before-a-tone-number-control.cha` | Prefix suffix combining and length marks bind before tone numbers | nothing |
| `medial-prefix-diacritic-belongs-to-the-next-base.cha` | Medial prefix diacritic belongs to the next base | nothing |
| `prefix-diacritic-cannot-separate-a-ligature-from-its-base.cha` | Prefix diacritic cannot separate a ligature from its base | E773 line 7 |
| `role-reversal-mark-moves-the-suffix-to-the-following-phone.cha` | Role-reversal mark moves the suffix to the following phone | nothing |
| `stroke-after-a-base-stays-on-that-phone.cha` | The combining stroke in `k̵a` follows the base `k`, so the alignment has the phones `k̵` and `a` | nothing |
| `two-leading-diacritics-belong-to-the-same-phone.cha` | Both leading diacritics in `ⁿʰta` belong to `t`, so the alignment has the phones `ⁿʰt` and `a` | nothing |
| `without-a-companion-a-bad-word-inside-a-phonetic-group.cha` | Without a companion: a bad word inside a phonetic group | E773 line 7 |
| `without-a-companion-a-colon-as-length-on-mod.cha` | Without a companion: a colon is not an IPA length marker on mod | E773 line 7 |
| `without-a-companion-a-colon-as-length-on-pho.cha` | Without a companion: a colon is not an IPA length marker on pho | E773 line 7 |
| `without-a-companion-a-compound-marker-at-the-end-of-a-word.cha` | Without a companion: a compound marker at the end of a word | E773 line 7 |
| `without-a-companion-a-compound-word-and-a-timed-pause.cha` | Without a companion: a compound word and a timed pause | nothing |
| `without-a-companion-a-doubled-compound-marker.cha` | Without a companion: a doubled compound marker | E773 line 7 |
| `without-a-companion-a-lone-compound-marker.cha` | Without a companion: a lone compound marker | E773 line 7 |
| `without-a-companion-a-timed-pause-without-its-dot.cha` | Without a companion: a timed pause without its dot | E773 line 7 |
| `without-a-companion-compound-marker-at-word-start.cha` | Without a companion: a compound marker at the start of a word | E773 line 7 |
| `without-a-companion-each-bad-word-reported.cha` | Without a companion: each bad word is reported, and the others are still checked | E773 line 7; E773 line 7 |
| `invalid-word-after-a-source-group-pause.cha` | A later malformed model word takes precedence over the earlier pause inside a group | E773 line 7 |
