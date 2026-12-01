# E999: Unknown error

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E999/README.md)

E999 is the code the model gives a diagnostic built without a specific one. That is a fault in Chatter, not in a transcript, and no CHAT input reaches it: a `%mor` tier without its terminator, the case this code once showed, is reported by the rules that own it, E305 and E316.

## The rule

- No transcript reports E999; each fault is reported by the rule that owns it.

## Why

A named rule tells the transcriber what to fix; a fallback code names no rule. CLAN CHECK rejects the same file (its errors 21 and 140).

CHAT manual:
[Morphological Tier](https://talkbank.org/0info/manuals/CHAT.html#Morphological_Tier).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-mor-tier-without-a-terminator.cha` | A `%mor` tier without its terminator | E305 line 7; E316 line 7 |
