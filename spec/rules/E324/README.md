# E324: Unrecognised content

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E324/README.md)

Chatter reports E324 for a line it cannot recognise before a dependent tier's label, such as `%%mor:`, with W600 (alignment not checked) on the utterance whose tier it is; other unrecognised main-tier content is unparsable (E316, E321).

## The rule

- Every line and item has a form CHAT defines.

## Why

Unrecognised content gives tools nothing to read. This is Chatter's decision, and CLAN CHECK rejects the same files (its errors 11, 17, 27 and 48).

CHAT manual:
[Dependent Tiers](https://talkbank.org/0info/manuals/CHAT.html#DependentTiers).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `unrecognized-content.cha` | `hello } .`: a stray brace | E316 line 6 |
| `ordinary-content-control.cha` | Ordinary content without a brace | nothing |
| `stray-percent-before-a-tier.cha` | `%%mor:` | E324 line 7; W600 line 6 |
