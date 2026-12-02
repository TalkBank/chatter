# E752: Bullets without @Media

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E752/README.md)

A bullet is a time in a recording, so a file with bullets names its recording in `@Media`. Chatter reports E752 at the first bullet of a file with no `@Media`, a bullet inside an utterance included. The opposite case, `@Media` naming a linked recording with no bullet, is E544.

## The rule

- A file with a bullet has `@Media`.

## Why

A time in an undeclared recording cannot be resolved. The maintainer ruled it illegal on 2026-12-02 (a form CLAN CHECK or common sense calls illegal is illegal in Chatter), and CLAN CHECK rejects the same files (its error 112).

CHAT manual:
[Media Header](https://talkbank.org/0info/manuals/CHAT.html#Media_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `bullet-without-media.cha` | An utterance-final bullet and no `@Media` | E752 line 6 |
| `bullet-inside-the-utterance.cha` | A bullet between two words and no `@Media` | E752 line 6 |
| `nested-timing-without-media.cha` | A bullet inside a bracketed group is still evidence of a recording | E752 line 6 |
