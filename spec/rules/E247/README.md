# E247: More than one primary stress

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E247/README.md)

The primary stress mark `ˈ` marks the stressed syllable of a word. Chatter reports E247 at a word with more than one.

## The rule

- A word has at most one primary stress mark; secondary stress `ˌ` may mark another syllable.

## Why

A word has one main stress, so two primary marks contradict each other. CLAN CHECK accepts the file; Chatter is stricter.

CHAT manual:
[Primary Stress](https://talkbank.org/0info/manuals/CHAT.html#PrimaryStress_Element).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `two-primary-stress-marks-in-one-word.cha` | Two primary stress marks in one word | E247 line 6 |
| `one-primary-stress-marker-is-legal.cha` | One primary stress mark | nothing |
