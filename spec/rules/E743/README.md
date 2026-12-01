# E743: %phoint interval starts before the previous one ends

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E743/README.md)

Each `%phoint` interval after the first starts no earlier than 1 ms before the end of the interval before it, across the ` / ` between words too. Chatter reports E743 on `%phoint` for an interval that starts earlier than that.

## The rule

- Each `%phoint` interval starts at most 1 ms before the previous one ends.

## Why

A speaker produces phones one after another; a longer overlap means an interval is wrong. This is the Phon tiers specification, which Chatter follows for these tiers (its rule 3.4). CLAN CHECK accepts the file with one word; Chatter is stricter. CHECK rejects the files with two words for their ` / ` separator (its errors 11 and 48), which the specification defines for `%phoint`; the legal ones are recorded divergences.

Specification:
[Phon CHAT tiers 1.0 (draft) at commit `c9fc8966`](https://github.com/speechmetrics/phon-chat-tiers/blob/c9fc896612fe251e4b147e32e1a8c97904335f83/spec/phon-chat-tiers.md), section 3, rules 3.1 and 3.4.

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `interval-starts-before-the-previous-ends.cha` | `t 150_250` after `æ 100_200` | E743 line 9 |
| `one-millisecond-overlap-control.cha` | The second word starts 1 ms before the first ends | nothing |
| `two-millisecond-overlap.cha` | The second word starts 2 ms before the first ends | E743 line 9 |
| `gap-between-groups-control.cha` | A gap between the two words | nothing |
