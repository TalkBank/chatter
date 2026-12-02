# Conversation Analysis marks on words

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/notation/ca-word-marks/README.md)

Conversation Analysis transcription marks voice quality and pitch on the
words themselves. A pair of delimiters encloses the stretch it describes,
and an element marks a point. Both are written against the word, never
between spaces, and neither makes a word of its own: each word below is
one `%mor` item.

## How to write them

| Mark | Kind | Meaning |
| --- | --- | --- |
| `°...°` | delimiter | softer than the surrounding speech |
| `°°...°°` | delimiter | much softer |
| `↑` | element | the pitch steps up |
| `⍨` | element | laughter inside the word |
| U+0002 U+0001 ... U+0002 U+0002 | delimiter | underlined: these control characters begin and end it, around words or inside one |

Marks stack: `°↑hello°` is soft and starts with a step up.

The marks are symbols no alphabet uses, so a transcript in any language can
write its own letters freely. The laugh mark `⍨` (U+2368) and the yawn
delimiter `⍥` (U+2365) were once the Greek capitals `Ἡ` (U+1F29) and `Ϋ`
(U+03AB) until the CHAT maintainer replaced them on 2026-12-02; those two
are now ordinary letters with no notation meaning, so a Greek word such as `ΠΡΟΫΠΟΘΕΣΗ` is one plain word.

CHAT manual:
[CA Delimiters](https://talkbank.org/0info/manuals/CHAT.html#CA_Delimiters),
[Softer](https://talkbank.org/0info/manuals/CHAT.html#Softer_Delimiter),
[Pitch Up](https://talkbank.org/0info/manuals/CHAT.html#PitchUp_Element).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `softer.cha` | `°soft°` and `°°softer°°` | nothing |
| `pitch-inside-word.cha` | `he↑llo`: an element inside a word | nothing |
| `stacked.cha` | `°↑hello°`: a delimiter and an element before the first letter | nothing |
| `laugh-inside-a-word.cha` | `he⍨llo`: the laugh element inside a word | nothing |
| `greek-capitals-are-letters.cha` | `ΠΡΟΫΠΟΘΕΣΗ` and `Ἡμέρα` in a Greek (`ell`) transcript: the former laugh and yawn characters are letters | nothing |
| `underline.cha` | Underlining, the control characters U+0002 U+0001 and U+0002 U+0002, around a word and inside one | nothing |
