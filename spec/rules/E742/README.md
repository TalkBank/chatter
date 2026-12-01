# E742: %phoint interval ends before it starts

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E742/README.md)

Each `%phoint` token gives a phone of `%pho` and its interval in milliseconds, `start_end`. Chatter reports E742 on `%phoint` for an interval whose start is not before its end.

## The rule

- In every `%phoint` interval, start is less than end.

## Why

An interval that ends before it starts covers no time. This is the Phon tiers specification, which Chatter follows for these tiers (its rule 3.3). CLAN CHECK accepts this file; Chatter is stricter.

Specification:
[Phon CHAT tiers 1.0 (draft) at commit `c9fc8966`](https://github.com/speechmetrics/phon-chat-tiers/blob/c9fc896612fe251e4b147e32e1a8c97904335f83/spec/phon-chat-tiers.md), section 3, rule 3.3.

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `interval-ends-before-it-starts.cha` | `t 250_200` | E742 line 9 |
