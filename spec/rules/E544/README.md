# E544: Linked media without timing

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E544/README.md)

A `@Media` header with no status says the transcript is linked to its
recording. Chatter reports E544, at the `@Media` header, when such a
transcript carries no timing at all: no bullet on any utterance and no
timed word on a `%wor` tier. A `%wor` tier without bullets, or with no
words, is not timing.

## The rule

- A transcript whose `@Media` has no status carries timing.
- Otherwise its `@Media` says `unlinked` (not yet aligned), `missing` or
  `notrans`.

## Why

Tools that play or realign a transcript trust this header to say whether
its timings exist. A linked transcript with none sends them looking for
alignment that is not there. By an existing maintainer ruling (2026-11-30), a named recording with no timing is marked `unlinked`. CLAN CHECK
accepts all four violations below; Chatter is stricter.

CHAT manual:
[Media Header](https://talkbank.org/0info/manuals/CHAT.html#Media_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `audio-without-timing.cha` | Linked audio and no bullets | E544 line 6 |
| `video-without-timing.cha` | Linked video and no bullets | E544 line 6 |
| `wor-tier-without-timing.cha` | A `%wor` tier with no bullets | E544 line 6 |
| `empty-wor-tier.cha` | A `%wor` tier with no words | E544 line 6 |
| `bullet-on-main-tier.cha` | A bullet on the utterance | nothing |
| `wor-tier-timing.cha` | Bullets on the `%wor` words | nothing |
| `partial-wor-tier-timing.cha` | Bullets on some `%wor` words, one ending where it starts | E362 line 8 |
| `missing-media.cha` | `@Media` with status `missing` and no timing | nothing |
| `a-file-ending-inside-a-postcode.cha` | `[+ b` left open at the end of a file with linked media, no bullet and no `@End` | E544 line 6; E321 line 7; E502 end of file |
| `an-unclosed-group-before-a-bullet-ending-the-file.cha` | `<hello •100_200•` with no close and no terminator, the last line of a file with no `@End` | E544 line 6; E321 line 7; E502 end of file |
