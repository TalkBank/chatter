# E770: Bullet with no material to time

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E770/README.md)

A bullet times the material before it in the utterance. Chatter reports E770 on the utterance for a bullet with no material before it, or none since the previous bullet: speech, `0`, an event, an action or a pause counts; a linker, a precode or a group's opening does not, and later speech cannot supply it.

## The rule

- A bullet in an utterance has material before it.
- A bullet has material since the previous bullet in the utterance (a ruling of 2026-11-25, for review).

## Why

A bullet with nothing before it, or nothing since the previous bullet, times nothing. This is Chatter's decision, and CLAN CHECK rejects the same files (its error 73).

CHAT manual:
[Audio and Video Time Marks](https://talkbank.org/0info/manuals/CHAT.html#Audio_and_Video_Time_Marks).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-linker-does-not-supply-preceding-material.cha` | A linker does not supply preceding material | E770 line 7 |
| `a-pause-establishes-timed-material.cha` | A pause establishes timed material | nothing |
| `a-retraced-group-cannot-conceal-a-leading-bullet.cha` | A retraced group cannot conceal a leading bullet | E770 line 7 |
| `an-event-establishes-material.cha` | An event establishes material | nothing |
| `each-leading-bullet-retains-its-own-invalid-scope.cha` | Each leading bullet retains its own invalid scope | E770 line 7; E770 line 7 |
| `explicit-zero-establishes-nonverbal-material.cha` | Explicit zero establishes nonverbal material | nothing |
| `leading-bullet-before-later-speech.cha` | Leading bullet before later speech | E770 line 7 |
| `material-inside-a-retraced-group-precedes-its-bullet.cha` | Material inside a retraced group precedes its bullet | nothing |
| `recovered-material-before-a-bullet.cha` | Unparsable material before a bullet: that error only | E316 line 7 |
| `a-final-bullet-with-nothing-since-the-previous-one.cha` | A final bullet with nothing since the previous bullet | E770 line 7 |
| `a-word-between-the-two-bullets-control.cha` | A word between the two bullets | nothing |
