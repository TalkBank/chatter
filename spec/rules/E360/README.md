# E360: Invalid media bullet

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E360/README.md)

A media bullet is two millisecond counts between bullet delimiters, `start_end`. Chatter reports E360 at a delimited bullet it recognizes but cannot accept: a count too large to be a time, an all-zero pair on a dependent tier, or the legacy skip bullet with a trailing dash. Text that looks like a bullet but is not delimited is not a bullet at all; it is reported as unparsable content (E316), not E360.

## The rule

- Both counts of a bullet fit a millisecond time.
- An inline bullet on a dependent tier is not the all-zero pair `0_0`; it may start at zero.
- A bullet has no trailing dash: the legacy skip form is not supported, inside speech or at the end of the tier.

## Why

The CHAT manual defines a bullet as the start and end of a stretch of the recording; a count too large to be a time, or an inline pair that marks no time at all, points at nothing. The skip bullet is a retired form. Chatter keeps the rest of a tier when it rejects a bullet, and never invents a timing in its place. CLAN CHECK rejects some of the overflowing counts (its error 112) and accepts the other examples; Chatter is stricter.

CHAT manual:
[Time Alignment](https://talkbank.org/0info/manuals/CHAT.html#TimeAlignment_Scope).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `undelimited-skip-like-text-is-not-a-bullet.cha` | Undelimited skip-like text after the terminator is not a bullet | E316 line 6 |
| `undelimited-zero-pair-text-is-not-a-bullet.cha` | Undelimited `0_0` after the terminator is not a bullet | E316 line 6 |
| `timestamps-too-large-to-be-timestamps.cha` | Timestamps too large to be timestamps | E360 line 6; E360 line 6 |
| `an-inline-dependent-tier-bullet-rejects-the-all-zero-pair.cha` | An inline dependent-tier bullet rejects the all-zero pair | E360 line 7; E360 line 7 |
| `an-inline-dependent-tier-bullet-may-start-at-zero.cha` | An inline dependent-tier bullet may start at zero | nothing |
| `overflow-only-the-inline-start-timestamp.cha` | Overflow only the inline start timestamp | E360 line 7; E360 line 7 |
| `overflow-only-the-inline-end-timestamp.cha` | Overflow only the inline end timestamp | E360 line 7; E360 line 7 |
| `a-delimited-legacy-skip-bullet-at-tier-end-is-unsupported.cha` | A delimited legacy skip bullet at tier end is unsupported | E360 line 7; E360 line 7 |
| `removing-the-skip-suffix-restores-a-final-timing-bullet.cha` | Removing the skip suffix restores a final timing bullet | nothing |
| `a-delimited-legacy-skip-bullet-inside-speech-is-unsupported.cha` | A delimited legacy skip bullet inside speech is unsupported | E360 line 7; E360 line 7 |
| `removing-the-skip-suffix-restores-an-internal-timing-bullet.cha` | Removing the skip suffix restores an internal timing bullet | nothing |
| `nested-overflow-retains-surrounding-content-without-invented.cha` | Nested overflow retains surrounding content without invented timing | E360 line 6; E360 line 6 |
| `comment-header-overflow-is-not-a-zero-timestamp.cha` | Comment header overflow is not a zero timestamp | E360 line 6; E360 line 6 |
| `a-user-defined-tier-bullet-too-large.cha` | A count too large to be a time, in a bullet in `%xnote` text: a bullet in a user-defined tier is a media bullet (CHECK accepts it; Chatter is stricter) | E360 line 7 |
| `wor-overflow-retains-source-without-invented-timing.cha` | `%wor` overflow retains source without invented timing | E360 line 7; E316 line 7 |
| `rejected-final-timing-does-not-promote-an-earlier-inline-bul.cha` | Rejected final timing does not promote an earlier inline bullet | E360 line 7; E360 line 7 |
| `rejected-explicit-terminal-slot-does-not-absorb-an-inline-bu.cha` | Rejected explicit terminal slot does not absorb an inline bullet | E360 line 7; E360 line 7 |
| `internal-overflow-retains-words-on-both-sides.cha` | Internal overflow retains words on both sides | E360 line 6; E360 line 6 |
| `admitted-body-and-ending-control.cha` | An admitted body and ending | nothing |
| `unsupported-legacy-terminal-skip-bullet.cha` | Unsupported legacy terminal skip bullet | E360 line 18; E360 line 18 |
| `overflowing-terminal-timestamp.cha` | Overflowing terminal timestamp | E360 line 18; E360 line 18 |
| `the-largest-representable-counts-pass-numeric-admission.cha` | The largest bullet counts pass numeric admission; only the missing `@Media` is reported | E752 line 6 |
