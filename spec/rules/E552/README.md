# E552: Timing bullets in an unlinked transcript

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E552/README.md)

`unlinked` on `@Media` says the media exists but the transcript has not
been aligned to it. Chatter reports E552, at the `@Media` header, when a
transcript marked `unlinked` contains timing bullets anyway, on its main
tiers or on a `%wor` tier.

## The rule

- A transcript whose `@Media` says `unlinked` has no timing bullets.
- When the transcript has been aligned, remove `unlinked`.

## Why

Tools decide whether to trust and play a transcript's timings from this
header. A transcript that says it is unlinked and has timings contradicts
itself. The maintainer ruled it illegal on 2026-12-02 (a form CLAN CHECK or common sense calls illegal is illegal in Chatter). CLAN CHECK rejects the main-tier case
(its error 124, "remove unlinked from @Media header") and accepts the
`%wor` case; Chatter is stricter there.

CHAT manual:
[Media Header](https://talkbank.org/0info/manuals/CHAT.html#Media_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `bullet-on-main-tier.cha` | An `unlinked` transcript with a bullet on its utterance | E552 line 6 |
| `bullet-on-wor-tier.cha` | An `unlinked` transcript with a bullet on its `%wor` tier | E552 line 6 |
