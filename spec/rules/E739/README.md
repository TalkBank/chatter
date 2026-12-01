# E739: Malformed %phoaln pair

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E739/README.md)

Each `%phoaln` pair aligns one phone of `%mod` with one phone of `%pho`: `k↔k`, or `∅` on one side for a phone with no counterpart. Chatter reports E739 on `%phoaln` for a pair with `∅` on both sides, or with more than one phone on a side. A mark that is not a phone (a compound `+`, an intonation `|` or `‖`, a linking tie `⁀`, a tone number) takes no pair at all, and writing one is malformed `%phoaln` (E601).

## The rule

- A pair is one phone, or `∅`, on each side.
- At most one side of a pair is `∅`.

## Why

A pair with nothing on either side aligns nothing, and a side with two phones hides which of them aligns. This is the Phon tiers specification, which Chatter follows for these tiers (its rules 2.1 and 2.2). CLAN CHECK accepts most of these files and rejects two of the mark columns (its error 11); Chatter is stricter.

Specification:
[Phon CHAT tiers 1.0 (draft) at commit `c9fc8966`](https://github.com/speechmetrics/phon-chat-tiers/blob/c9fc896612fe251e4b147e32e1a8c97904335f83/spec/phon-chat-tiers.md), section 2, rules 2.1 and 2.2.

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `malformed-pair.cha` | `∅↔∅` before the word's pairs | E739 line 9 |
| `single-substitution-control.cha` | `a↔b`, one substitution | nothing |
| `a-bracketed-code-before-the-first-pair.cha` | `[/]a↔b`: a retracing code is no part of a `%phoaln` pair | E739 line 9 |
| `null-on-both-sides.cha` | `∅↔∅` as the word's only pair, so neither side spells its word | E739 line 9; E740 line 9; E741 line 9 |
| `compound-marker-as-a-column.cha` | `+↔+` for a compound marker | E601 line 9 |
| `minor-intonation-marker-as-a-column.cha` | `\|↔\|` for a minor intonation marker | E601 line 9 |
| `major-intonation-marker-as-a-column.cha` | `‖↔‖` for a major intonation marker | E601 line 9 |
| `tone-number-on-a-phone.cha` | `a⁶↔a⁶`, a tone number in a pair | E601 line 9 |
| `linking-tie-as-a-column.cha` | `⁀↔⁀` for a linking tie | E601 line 9 |
| `two-phones-on-one-side.cha` | `ka↔ka`, two phones on each side | E739 line 9 |
| `ligature-with-diacritic-control.cha` | `t͡sʰ↔t͡sʰ`, one phone with its tie and diacritic | nothing |
| `malformed-side-after-a-null-pair.cha` | The later side fails rule 2.1, so the earlier two-null pair does not produce a separate rule 2.2 finding | E739 line 9 |
