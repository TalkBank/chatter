# E732: Utterance without a bullet (reserved)

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E732/README.md)

E732 is reserved, and Chatter does not report it. A file linked to media need not give every utterance a bullet.

## The rule

- None: an utterance may have no bullet.

## Why

Transcripts are often timed only in part. CLAN CHECK requires a bullet on every utterance only when asked to check bullet continuity (`+c1`); it accepts the file by default, as Chatter does.

CHAT manual:
[Media Linking](https://talkbank.org/0info/manuals/CHAT.html#Media_Linking).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `untimed-utterance-control.cha` | A timed utterance followed by an untimed one | nothing |
