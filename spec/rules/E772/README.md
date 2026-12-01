# E772: Pause inside a phonetic group on a Phon source tier

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E772/README.md)

A pause inside a phonetic group (`‹a (.)›`) on `%mod` or `%pho` has no defined form on the Phon tiers built from it. Chatter reports E772 on each Phon tier built from such a source, and checks nothing else on it; a missing source (E771) is reported first.

## The rule

- A Phon tier's source has no pause inside a phonetic group.

## Why

The Phon tiers have no way to write such a word, so nothing on them can be checked against it. This is the Phon tiers specification, which Chatter follows for these tiers (its rules 1.6, 2.7 and 3.8). CLAN CHECK accepts these files; Chatter is stricter.

Specification:
[Phon CHAT tiers 1.0 (draft) at commit `c9fc8966`](https://github.com/speechmetrics/phon-chat-tiers/blob/c9fc896612fe251e4b147e32e1a8c97904335f83/spec/phon-chat-tiers.md), rules 1.6, 2.7 and 3.8.

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `alignment-group-pause-precedes-a-one-sided-pause.cha` | Alignment group pause precedes a one-sided pause | E772 line 8; E714 line 6 |
| `alignment-group-pause-precedes-an-empty-pair-side.cha` | Alignment group pause precedes an empty pair side | E772 line 8 |
| `all-companions-share-the-same-admitted-sources.cha` | All companions share the same admitted sources | nothing |
| `cached-group-failure-cannot-outrank-a-missing-model-source.cha` | Cached group failure cannot outrank a missing model source | E772 line 8; E771 line 10; E772 line 8 |
| `interval-group-pause-precedes-a-missing-bullet.cha` | Interval group pause precedes a missing bullet | E772 line 7 |
| `shared-group-failure-retains-each-companion-rule.cha` | Shared group failure retains each companion rule | E772 line 10; E772 line 10; E772 line 10 |
| `syllabification-group-pause-precedes-malformed-units.cha` | Syllabification group pause precedes malformed units | E772 line 7 |
