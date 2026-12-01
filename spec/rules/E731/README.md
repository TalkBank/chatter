# E731: Same-speaker bullet overlap (reserved)

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E731/README.md)

E731 is reserved, and Chatter does not report it. A speaker's utterance starting before their previous one ends is E704, which accepts up to 500 ms of overlap; E731 sets no second, stricter limit.

## The rule

- None beyond E704.

## Why

One rule for one fault: E704 already holds a speaker's own bullets apart, with the tolerance CLAN CHECK uses (its error 133). CHECK accepts this file, as Chatter does.

CHAT manual:
[Media Linking](https://talkbank.org/0info/manuals/CHAT.html#Media_Linking).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `overlap-at-the-tolerance-control.cha` | CHI starts exactly 500 ms before their previous bullet ends | nothing |
