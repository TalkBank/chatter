# E729: Cross-speaker bullet overlap (reserved)

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E729/README.md)

E729 is reserved, and Chatter does not report it. Utterances of different speakers may overlap in time: one speaker's bullet may start before another's ends. A speaker's own utterances are E704's.

## The rule

- None: overlap between different speakers' bullets is valid.

## Why

People talk at the same time, and the bullets record it. CLAN CHECK reports such an overlap (its error 84) only when asked to check bullet continuity (`+c0`); it accepts the file by default, as Chatter does.

CHAT manual:
[Media Linking](https://talkbank.org/0info/manuals/CHAT.html#Media_Linking).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `cross-speaker-overlap-control.cha` | MOT starts 1,000 ms before CHI ends, beyond the same-speaker tolerance | nothing |
