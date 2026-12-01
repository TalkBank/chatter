# E704: A speaker's utterance starts before their previous one ends

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E704/README.md)

When utterances carry time bullets, Chatter reports E704 on an utterance that starts more than 500 ms before the same speaker's previous utterance ends. Up to 500 ms of overlap is accepted. Untranscribed speech (`www`, `xxx`, `yyy`) occupies time like any other. Overlap markers (`⌈ ⌉`, `⌊ ⌋`) are not this rule; a speaker's markers answering their own are the overlap check's (W347).

## The rule

- A speaker's timed utterance does not start more than 500 ms before the end of that speaker's previous timed utterance.

## Why

One speaker cannot produce two stretches of speech at once, so a long self-overlap means a bullet is wrong. This is Chatter's decision, and CLAN CHECK rejects the same files (its error 133).

CHAT manual:
[Media Linking](https://talkbank.org/0info/manuals/CHAT.html#Media_Linking).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `www-turn-overlaps-the-next.cha` | A `www` turn ending 7 seconds after the speaker's next turn starts | E704 line 9 |
| `xxx-turn-overlaps-the-next.cha` | The same timing with `xxx` | E704 line 9 |
| `yyy-turn-overlaps-the-next.cha` | The same timing with `yyy` | E704 line 9 |
| `word-turn-overlaps-the-next.cha` | The same timing with a word | E704 line 9 |
| `same-starts-with-a-half-second-first-turn.cha` | Two starts at 1,000 ms with 500 ms of same-speaker overlap | nothing |
| `same-starts-one-millisecond-past-tolerance.cha` | The first interval ends 1 ms later, causing 501 ms of overlap | E704 line 8 |
