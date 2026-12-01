# E744: %phoint interval outside the utterance's bullet

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E744/README.md)

When the utterance has a bullet, every `%phoint` interval lies within it: the first starts no earlier than 1 ms before the bullet starts, and the last ends no later than 1 ms after it ends. Chatter reports E744 on `%phoint` for an interval outside that.

## The rule

- Every `%phoint` interval lies within the utterance's bullet, give or take 1 ms.

## Why

A phone of the utterance is spoken during the utterance. This is the Phon tiers specification, which Chatter follows for these tiers (its rule 3.5). CLAN CHECK accepts these files; Chatter is stricter.

Specification:
[Phon CHAT tiers 1.0 (draft) at commit `c9fc8966`](https://github.com/speechmetrics/phon-chat-tiers/blob/c9fc896612fe251e4b147e32e1a8c97904335f83/spec/phon-chat-tiers.md), section 3, rule 3.5.

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `interval-ends-after-the-utterance.cha` | `t 200_400` in an utterance timed `0_300` | E744 line 9 |
| `starts-two-milliseconds-early.cha` | An interval starting 2 ms before the utterance | E744 line 9 |
| `one-millisecond-each-way-control.cha` | An interval 1 ms wider than the utterance at each end | nothing |
| `ends-two-milliseconds-late.cha` | An interval ending 2 ms after the utterance | E744 line 9 |
| `untimed-utterance-control.cha` | An utterance with no bullet: nothing to compare with | nothing |
| `representable-maximum-endpoint-does-not-overflow-tolerance.cha` | The largest bullet and interval: the 1 ms tolerance arithmetic does not overflow | nothing |
| `zero-length-interval-at-the-maximum.cha` | An interval at the largest time, starting where it ends | E742 line 9 |
