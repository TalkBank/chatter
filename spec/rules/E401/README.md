# E401: Two dependent tiers of one kind

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E401/README.md)

An utterance has at most one dependent tier of each kind: one `%mor`, one `%com`, and so on. Chatter reports E401 on the second.

## The rule

- An utterance has at most one dependent tier of each kind.

## Why

Two tiers of one kind give two answers where analyses read one. This is Chatter's decision, and CLAN CHECK rejects the same files (its error 40).

CHAT manual:
[Dependent Tiers](https://talkbank.org/0info/manuals/CHAT.html#DependentTiers).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `different-tiers-under-one-utterance.cha` | Different tiers under one utterance | nothing |
| `duplicate-dependent-tier.cha` | Two %mor lines under one utterance | E401 line 8 |
| `duplicate-gra-with-independent-tier-findings.cha` | Duplicate GRA with independent tier findings | E401 line 10; E761 line 9; E604 line 6; W111 line 11; E603 line 7; E605 line 8 |
| `two-com-lines-under-one-utterance.cha` | Two %com lines under one utterance | E401 line 8 |
