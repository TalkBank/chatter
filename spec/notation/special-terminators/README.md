# Special terminators

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/notation/special-terminators/README.md)

Every utterance ends with a terminator. Besides the period, question mark
and exclamation mark, CHAT has terminators that start with `+` and say how
the utterance ended: trailed off, interrupted by someone else, broken off
by the speaker, or followed by a quotation.

## How to write them

| Terminator | The utterance |
| --- | --- |
| `+...` | trails off |
| `+..?` | trails off as a question |
| `+/.` | is interrupted by another speaker |
| `+/?` | is a question interrupted by another speaker |
| `+//.` | is broken off by the speaker, who starts again |
| `+//?` | is a question the speaker breaks off |
| `+!?` | is a question asked with surprise or emphasis |
| `+.` | is broken at a phrase boundary for transcription (a transcription break) |
| `+"/.` | is followed by a quotation on the next line |
| `+".` | ends a quotation the previous line introduced |

The dependent tiers that end with a terminator, `%mor` and `%wor`,
repeat the main tier's terminator exactly, so a program reading one tier
alone knows how the utterance ended. Every example below carries both.

CHAT manual:
[Utterance Terminators](https://talkbank.org/0info/manuals/CHAT.html#Utterance_Terminator),
[Trailing Off](https://talkbank.org/0info/manuals/CHAT.html#TrailingOff_Terminator),
[Interruption](https://talkbank.org/0info/manuals/CHAT.html#Interruption_Terminator),
[Self-Interruption](https://talkbank.org/0info/manuals/CHAT.html#SelfInterruption_Terminator),
[Transcription Break](https://talkbank.org/0info/manuals/CHAT.html#TranscriptionBreak_Terminator),
[Quoted New Line](https://talkbank.org/0info/manuals/CHAT.html#QuotedNewLine_Terminator),
[Quotation Precedes](https://talkbank.org/0info/manuals/CHAT.html#QuotationPrecedes_Terminator).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `trailing-off.cha` | `I want +...` | nothing |
| `trailing-off-question.cha` | `you want +..?`, then an answer | nothing |
| `interruption.cha` | `what did you +/.`, then the other speaker | nothing |
| `interrupted-question.cha` | `are you +/?`, then the other speaker | nothing |
| `self-interruption.cha` | `I want +//.`, then the same speaker again | nothing |
| `self-interrupted-question.cha` | `can I +//?`, then the same speaker again | nothing |
| `broken-question.cha` | `what if +!?` | nothing |
| `transcription-break.cha` | `smells good +.` and `yeah +.` at phrase boundaries | nothing |
| `quotation-follows.cha` | `and he said +"/.`, then the quotation | nothing |
| `quoted-period.cha` | `and then he said +".` with timed `%wor` items | nothing |
