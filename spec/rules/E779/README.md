# E779: Flow tier terminator before the end

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E779/README.md)

A `%flo` tier is the utterance in flowing form, one utterance with one terminator at its end. Chatter reports E779 on a `%flo` tier that holds a terminator character (`.`, `?` or `!`) anywhere before that end: a second utterance's terminator, a period in an abbreviation or a number, a `+` terminator in the middle, or two final terminators. A pause (`(.)`, `(1.5)`, `(.5)`, also with a separator comma against it, `(.),`) is not a terminator, and a media bullet after the final terminator is the utterance's timing, not text after the end.

## The rule

- `%flo` has one terminator, at its end; no `.`, `?` or `!` stands before it, except inside a pause.
- A CA transcript (`@Options: CA`) may leave `%flo` without a final terminator (E305), but not with one in the middle.

## Why

The flowing version of an utterance is that utterance rewritten free of transcription conventions, so it ends as the utterance does and nowhere earlier. The CHAT manual has periods removed from abbreviations and numbers written out because a period reads as an utterance delimiter. This is Chatter's decision, and CLAN CHECK rejects the same files (its error 36, and 50 for two final terminators).

CHAT manual:
[Flow Tier](https://talkbank.org/0info/manuals/CHAT.html#Flow_Tier),
[Terminators](https://talkbank.org/0info/manuals/CHAT.html#Terminators).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-period-inside-the-flow-tier.cha` | `I wanna. I wanna go .` | E779 line 7 |
| `a-question-mark-inside-a-word.cha` | `wh?at` | E779 line 7 |
| `an-exclamation-mark-inside-the-flow-tier.cha` | `I wanna! I wanna go .` | E779 line 7 |
| `a-period-in-an-abbreviation.cha` | `Mr. Smith` | E779 line 7 |
| `a-period-in-a-number.cha` | `3.5` | E779 line 7 |
| `a-trailing-off-inside-the-flow-tier.cha` | `I wanna +... I wanna go .` | E779 line 7 |
| `two-final-terminators.cha` | `go . .` | E779 line 7 |
| `conversation-analysis-mode-does-not-waive-it.cha` | A CA `%flo` with no final terminator and a period inside | E779 line 8 |
| `a-pause-is-not-a-terminator.cha` | `(.)` inside `%flo` | nothing |
| `a-long-pause-is-not-a-terminator.cha` | `(...)` inside `%flo` | nothing |
| `a-timed-pause-is-not-a-terminator.cha` | `(1.5)` inside `%flo` | nothing |
| `a-fraction-of-a-second-pause-is-not-a-terminator.cha` | `(.5)` inside `%flo` | nothing |
| `a-comma-is-not-a-terminator.cha` | `I wanna, I wanna go .` | nothing |
| `a-comma-against-a-pause.cha` | `go (.), now .`: a separator comma written against a pause | nothing |
| `a-comma-against-a-timed-pause.cha` | `go (1.5), now .` | nothing |
| `a-media-bullet-after-the-final-terminator.cha` | `go . •0_1000•`: the utterance's media bullet after the final period | nothing |
| `a-final-trailing-off.cha` | `%flo` ending `+...` | nothing |
| `a-final-interruption.cha` | `%flo` ending `+/.` | nothing |
| `a-final-self-interrupted-question.cha` | The complete `+//?` closes the flowing version of a self-interrupted question | nothing |
| `a-quotation-follows-a-flowing-utterance.cha` | The complete `+"/.` closes the quote introduction on `%flo` | nothing |
| `conversation-analysis-flow-without-a-final-marker.cha` | A CA flow tier ends in a multibyte letter without a terminator | nothing |
| `a-final-question-after-a-multibyte-word.cha` | A question mark after a word ending in a multibyte vowel closes the flow tier | nothing |
