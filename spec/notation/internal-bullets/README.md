# Bullets inside an utterance

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/notation/internal-bullets/README.md)

A media bullet, two times in milliseconds between `U+0015` characters,
links a stretch of a transcript to its recording. Most bullets close an
utterance, but one may also stand inside it, timing the words before it,
and a long utterance may carry on on a continuation line that starts with
a tab.

## How to write them

A bullet inside an utterance follows the words it times, with a space
before it. The file must name its recording with `@Media`. A continuation
line is part of the same utterance.

CHAT manual:
[Internal Media](https://talkbank.org/0info/manuals/CHAT.html#Internal_Media),
[Media Linking](https://talkbank.org/0info/manuals/CHAT.html#Media_Linking).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `pause-on-a-continuation-line.cha` | A CA utterance timed by a bullet, carried on by a continuation line holding a pause and its own bullet | nothing |
