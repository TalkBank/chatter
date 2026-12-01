# Scoped annotations

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/notation/scoped-annotations/README.md)

An annotation in square brackets says something about the word, or the
group of words in angle brackets, just before it. Several annotations may
follow the same word or group, each in its own brackets, and each keeps
its own meaning and place.

## How to write them

| Annotation | Meaning |
| --- | --- |
| `[=? text]` | an alternative transcription of the word |
| `[% text]` | a comment on the word |
| `[?]` | the transcriber is not sure of the word |
| `[!!]` | the word is contrastively stressed |
| `[e]` | the word is left out of `%mor` |
| `[>]` | the words overlap with what follows |
| `[<]` | the words overlap with what came before |

A group may hold an event instead of words, as in `<&=laughs> [<]`.
Annotations are not words and get no `%mor` item.

CHAT manual:
[Alternative Transcription](https://talkbank.org/0info/manuals/CHAT.html#AlternativeTranscription_Scope),
[Comments](https://talkbank.org/0info/manuals/CHAT.html#Comment_Scope),
[Best Guess](https://talkbank.org/0info/manuals/CHAT.html#BestGuess_Scope),
[Contrastive Stressing](https://talkbank.org/0info/manuals/CHAT.html#ContrastiveStressing_Scope),
[Exclude from %mor](https://talkbank.org/0info/manuals/CHAT.html#MorExclude_Scope),
[Overlap Follows](https://talkbank.org/0info/manuals/CHAT.html#OverlapFollows_Scope),
[Overlap Precedes](https://talkbank.org/0info/manuals/CHAT.html#OverlapPrecedes_Scope).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `alternative-and-comment.cha` | `bird [=? lark] [% guess]`: two annotations on one word | nothing |
| `uncertain-overlapped-group.cha` | `<really> [?] [<]` answering `<really> [>]` | nothing |
| `event-in-overlapped-group.cha` | `<&=laughs> [<]`: a laugh overlapping the mother's words | nothing |
| `stressing-and-exclusion.cha` | `that [!!] one`, contrastive stressing, and `the [e] dog`, a word left out of `%mor` | nothing |
| `grouped-nonvocal-event-and-annotated-retrace.cha` | A compact nonvocal event in one annotated group and an independently annotated retrace in another | nothing |
