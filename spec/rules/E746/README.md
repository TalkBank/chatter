# E746: %phoint group count differs from %pho

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E746/README.md)

`%phoint` has one group, separated by ` / `, for each word of `%pho`. Chatter reports E746 on `%phoint` when the counts differ.

## The rule

- `%phoint` has as many groups as `%pho` has words.

## Why

Each group times one word; with a group missing, the times belong to the wrong words. This is the Phon tiers specification, which Chatter follows for these tiers (its rule 3.6). CLAN CHECK accepts this file; Chatter is stricter.

Specification:
[Phon CHAT tiers 1.0 (draft) at commit `c9fc8966`](https://github.com/speechmetrics/phon-chat-tiers/blob/c9fc896612fe251e4b147e32e1a8c97904335f83/spec/phon-chat-tiers.md), section 3, rule 3.6.

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `one-group-for-two-words.cha` | `kæt dɔɡ` on `%pho`, one group on `%phoint` | E746 line 9 |
