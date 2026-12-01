# E250: Secondary stress without primary

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E250/README.md)

The secondary stress mark `ˌ` marks a syllable stressed less than the primary one. Chatter reports E250 at a word with secondary stress and no primary stress.

## The rule

- A word with secondary stress also has primary stress.

## Why

Secondary stress is relative to a word's primary stress, so it cannot be the only stress the word has. CLAN CHECK accepts the file; Chatter is stricter.

CHAT manual:
[Secondary Stress](https://talkbank.org/0info/manuals/CHAT.html#SecondaryStress_Element).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `secondary-stress-without-primary.cha` | Secondary stress without primary | E250 line 6 |
| `secondary-stress-with-primary-stress-is-legal.cha` | Secondary stress with primary stress | nothing |
