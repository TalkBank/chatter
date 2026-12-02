# E362: Bullet timing runs backwards

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E362/README.md)

A media bullet gives the start and end of an utterance, or of the stretch of it an internal bullet times, in milliseconds, and a `%wor` word bullet the start and end of one word. Chatter reports E362 at a main-tier bullet, terminal or internal, that ends at or before its start, at a main-tier bullet that starts earlier than the previous main-tier bullet, and at a `%wor` word interval that ends at or before its start.

## The rule

- Every bullet starts before it ends; a zero-length bullet is reported too.
- Main-tier bullets start in nondecreasing order.
- `%wor` word intervals may overlap, start out of order, or be absent; a word whose timing is unknown stays untimed rather than carrying a zero-length interval.

## Why

The CHAT manual's time alignment gives each utterance its interval in the recording, and utterances are transcribed in time order; an interval that ends before it starts, or that goes back in time, points at no stretch of the recording. A main-tier bullet that goes back in time also breaks the tier's begin-time order (E701) and, for one speaker, overlaps their own earlier turn (E704), so that example reports all three. CLAN CHECK rejects the main-tier cases (its errors 82 and 133) and accepts the `%wor` intervals; Chatter is stricter there.

CHAT manual:
[Time Alignment](https://talkbank.org/0info/manuals/CHAT.html#TimeAlignment_Scope).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-bullet-that-ends-before-it-starts.cha` | A bullet that ends before it starts | E362 line 7 |
| `a-bullet-that-starts-before-the-previous-bullet.cha` | A bullet that starts before the previous bullet | E362 line 8; E701 line 8; E704 line 8 |
| `bullets-in-order.cha` | Bullets in order | nothing |
| `an-internal-bullet-that-ends-before-it-starts.cha` | An internal bullet that ends before it starts | E362 line 7 |
| `internal-bullets-in-order.cha` | An internal bullet before the terminal bullet, both in order | nothing |
| `a-word-timing-interval-that-ends-before-it-starts.cha` | A word timing interval that ends before it starts | E362 line 8 |
| `a-zero-duration-word-timing-interval-has-no-extent.cha` | A zero-duration word timing interval has no extent | E362 line 8 |
| `word-intervals-may-overlap-and-start-out-of-order-or-be-abse.cha` | Word intervals may overlap and start out of order, or be absent | nothing |
| `interleaved-speaker-timing.cha` | Each terminal bullet advances document order, while each speaker keeps their own predecessor across other speakers and untimed turns | E362 line 9; E701 line 12; E704 line 12; E362 line 13; E701 line 13; E704 line 13 |
| `fixed/interleaved-speaker-timing.cha` | Interleaved speakers and untimed turns with chronologically ordered intervals | nothing |
