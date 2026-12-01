# E730: Gap between bullets (reserved)

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E730/README.md)

E730 is reserved, and Chatter does not report it. Time may pass between one utterance's bullet and the next.

## The rule

- None: silence between turns is valid.

## Why

A gap is silence, or speech not transcribed, and neither is a fault in the file. CLAN CHECK reports a gap only when asked to check bullet continuity (`+c0`); it accepts the file by default, as Chatter does.

CHAT manual:
[Media Linking](https://talkbank.org/0info/manuals/CHAT.html#Media_Linking).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `gap-between-turns-control.cha` | Eight seconds between CHI's and MOT's bullets | nothing |
