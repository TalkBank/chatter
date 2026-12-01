# E736: Unknown syllabification code

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E736/README.md)

A `%modsyl` or `%phosyl` unit's code is one of `O`, `N`, `C`, `L`, `R`, `E`, `A`, `D` and `U`. Chatter reports E736 on the tier for a unit with any other code, a space-like character included.

## The rule

- A unit's constituent code is one of the nine the specification defines.

## Why

An analysis cannot place a phone in its syllable from a code it does not know. This is the Phon tiers specification, which Chatter follows for these tiers. CLAN CHECK accepts these files; Chatter is stricter.

Specification:
[Phon CHAT tiers 1.0 (draft) at commit `c9fc8966`](https://github.com/speechmetrics/phon-chat-tiers/blob/c9fc896612fe251e4b147e32e1a8c97904335f83/spec/phon-chat-tiers.md), section 1.

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `unknown-code.cha` | `t:Z` | E736 line 8 |
| `nonbreaking-space-as-a-code.cha` | A no-break space after the colon | E736 line 8 |
| `known-code-control.cha` | The same tier with `N` there | nothing |
| `all-syllable-constituents.cha` | All nine codes on model and actual syllabification tiers whose phones reconstruct their sources | nothing |
