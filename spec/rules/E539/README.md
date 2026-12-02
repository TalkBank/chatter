# E539: Unsupported @Transcription value

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E539/README.md)

`@Transcription` says how the transcript was made: `eye_dialect`,
`partial`, `full`, `detailed`, `coarse`, `checked` or `anonymized`.
Chatter reports E539 for any other value, including a capitalised or
hyphenated spelling and a value of several words: the header is known, so
its value is read whole and judged, never refused as an unknown header
(E525).

## The rule

- `@Transcription` is one of the seven values, spelled exactly.

## Why

Users choose transcripts by how they were made, which works only with one
spelling for each kind. The maintainer ruled it illegal on 2026-12-02 (a form CLAN CHECK or common sense calls illegal is illegal in Chatter). CLAN CHECK rejects the
same values (its error 11), except that it accepts `eye-dialect` with a
hyphen; Chatter is stricter there.

CHAT manual:
[Transcription Header](https://talkbank.org/0info/manuals/CHAT.html#Transcription_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `unknown-word.cha` | `badtype` | E539 line 6 |
| `capitalised-full.cha` | `Full` | E539 line 6 |
| `hyphenated-eye-dialect.cha` | `eye-dialect` | E539 line 6 |
| `checked-with-suffix.cha` | `checked_extra` | E539 line 6 |
| `several-words-with-brackets.cha` | several words with an unbalanced bracket | E539 line 6 |
| `value-eye-dialect.cha` | `eye_dialect` | nothing |
| `value-partial.cha` | `partial` | nothing |
| `value-full.cha` | `full` | nothing |
| `value-detailed.cha` | `detailed` | nothing |
| `value-coarse.cha` | `coarse` | nothing |
| `value-checked.cha` | `checked` | nothing |
| `value-anonymized.cha` | `anonymized` | nothing |
