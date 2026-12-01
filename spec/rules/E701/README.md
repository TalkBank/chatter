# E701: Utterance bullet before the previous one

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E701/README.md)

An utterance's timing bullet gives where it starts and ends in the recording. Chatter reports E701 when its start is earlier than the preceding timed utterance by the same speaker. E362 compares successive utterance-final bullets in document order. E704 reports a same-speaker overlap of more than 500 ms.

## The rule

- Each timed utterance starts no earlier than the previous timed utterance by the same speaker. Untimed turns and other speakers' timestamps do not change that predecessor.

## Why

Tools play and align a transcript in order; a bullet that goes back in time breaks every one of them. This is Chatter's decision, and CLAN CHECK rejects the same files (its error 133).

CHAT manual:
[Media Linking](https://talkbank.org/0info/manuals/CHAT.html#Media_Linking).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `bullet-before-previous.cha` | The second utterance timed before the first | E701 line 8 |
| `bullet-before-previous-ca.cha` | The same, in a transcript with `@Options: CA` | E701 line 9 |
| `reported-interval-still-becomes-the-predecessor.cha` | A backward second interval advances both sequences, including across an untimed turn | E362 line 8; E701 line 8; E704 line 8 |
