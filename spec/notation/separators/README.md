# Separators

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/notation/separators/README.md)

A separator marks a boundary inside an utterance without ending it. The
Conversation Analysis continuation marks, filed here because both parsers
read them in the same place, are described in their own section below.

## How to write them

| Separator | Meaning |
| --- | --- |
| `„` | a tag question follows, as in `it is good „ isn't it ?` |
| `‡` | a vocative or summons ends, as in `Mommy ‡ I want it .` |
| `→` | level intonation at the end of a unit (Conversation Analysis) |
| `↗`, `↘` | rising to mid, falling to mid (Conversation Analysis) |
| `∞` | an unmarked ending (Conversation Analysis) |
| `≡` | uptake inside a turn, as in `≡yes` (Conversation Analysis) |
| `[^c]` | the clause continues (Conversation Analysis) |

The tag marker gets an item on `%mor` and on `%wor`, and a comma and the
vocative marker keep their places on `%wor`. When a CA main tier ends at
one of these separators, its `%wor` can end there too.

CHAT manual, Separators:
[Tag or Sentence Final Particle](https://talkbank.org/0info/manuals/CHAT.html#Tag_Satellite_Marker),
[Vocative](https://talkbank.org/0info/manuals/CHAT.html#Vocative_Satellite_Marker),
[Level Intonation](https://talkbank.org/0info/manuals/CHAT.html#Level_Intonation),
[CA Intonation](https://talkbank.org/0info/manuals/CHAT.html#CA_Intonation),
[Uptake](https://talkbank.org/0info/manuals/CHAT.html#Uptake_Marker),
[CA Continuation](https://talkbank.org/0info/manuals/CHAT.html#CA_Continuation).

## TCU continuations (CHAT-CA Transcription)

The manual's CHAT-CA Transcription chapter has two marks for a turn
constructional unit that one speaker continues on a later line. The mark
ends the first segment and starts the line that continues it, and both
lines belong to the same speaker.

| Mark | Meaning |
| --- | --- |
| `≋` | technical continuation: the unit was broken by another speaker's interruption, and its speaker takes it up again after the other speaker's line |
| `≈` | no break continuation: the same speaker continues the unit on the next line, with no interruption forcing the break |

The manual writes the continuing line's mark with a plus, as the linkers
`+≋` and `+≈`; Chatter also reads the bare mark at the start of the line.

In a Conversation Analysis transcript (`@Options: CA`) a line may end with
`→`, `≈` or `≋` instead of a terminator.

CHAT manual, CHAT-CA Transcription:
[No Break TCU Continuation](https://talkbank.org/0info/manuals/CHAT.html#NoBreakTCUContinuation_Terminator),
[Technical Break TCU Continuation](https://talkbank.org/0info/manuals/CHAT.html#TechnicalBreakTCUContinuation_Terminator).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `tag-marker.cha` | `„` before a tag question, with its own `%mor` item `punct` and its place on `%wor` | nothing |
| `ca-level-pitch.cha` | A CA line ending in level intonation `→` | nothing |
| `ca-no-break.cha` | `⇘ ≈` ending a CA line, and the same speaker's next line starting with `≈` | nothing |
| `ca-technical-break.cha` | `⇗ ≋` ending a CA line, another speaker's line, and the first speaker's continuation starting with `≋` | nothing |
| `vocative.cha` | `Mommy ‡ I want it`: the vocative marker after the name | nothing |
| `ca-pitch-and-uptake.cha` | A CA line with rising-to-mid `↗`, falling-to-mid `↘` and an unmarked ending `∞`, and uptake `≡` | nothing |
| `ca-continuation-code.cha` | `[^c]`, the CA clause continuation code, inside a line | nothing |
| `ca-no-break-linker.cha` | The manual's form: the continuing line starts with the linker `+≈` | nothing |
| `ca-technical-break-linker.cha` | The manual's form: after the interruption, the continuing line starts with the linker `+≋` | nothing |
| `word-tier.cha` | A comma and the vocative marker on the main tier keep their places on `%wor` | nothing |
| `ca-word-tier-ends-at-a-separator.cha` | A comma, tag marker and vocative marker each end a CA word tier | nothing |
