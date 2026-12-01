# E404: Dependent tier with no utterance

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E404/README.md)

A dependent tier belongs to the utterance before it. A dependent tier with no utterance before it is reported as an unparsable line: the main parser as E316, the second parser as E319. E404 is the name of this fault; no parser reports it by that code.

## The rule

- A dependent tier follows an utterance.

## Why

A dependent tier with no utterance annotates nothing. This is Chatter's decision, and CLAN CHECK rejects the same file (its errors 39 and 140).

CHAT manual:
[Dependent Tiers](https://talkbank.org/0info/manuals/CHAT.html#DependentTiers).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `dependent-tier-before-any-utterance.cha` | `%mor` before the first utterance | E316 line 6 |
