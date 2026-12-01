# E387: Replacement on a fragment

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E387/README.md)

A replacement `[: text]` gives the standard form of the word it follows. Chatter reports E387 at a replacement on a phonological fragment (`&+`), with or without lengthening, segment repetition or a phonetic form.

## The rule

- A phonological fragment carries no replacement.

## Why

A fragment is a piece of a word that was never said whole; it has no standard form to give. CLAN CHECK rejects the same files (its error 141) and accepts the controls.

CHAT manual:
[Phonological Fragment](https://talkbank.org/0info/manuals/CHAT.html#PhonologicalFragment_Code), [Replacement](https://talkbank.org/0info/manuals/CHAT.html#Replacement_Scope).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `replacement-on-a-fragment.cha` | A replacement on a fragment | E387 line 6 |
| `a-fragment-on-its-own.cha` | A fragment on its own | nothing |
| `replacement-on-a-lengthened-fragment.cha` | Replacement on a lengthened fragment | E387 line 7 |
| `lengthened-fragment-without-replacement.cha` | Lengthened fragment without replacement | nothing |
| `replacement-on-a-fragment-with-interior-lengthening.cha` | Replacement on a fragment with interior lengthening | E387 line 7 |
| `fragment-with-interior-lengthening-without-replacement.cha` | Fragment with interior lengthening without replacement | nothing |
| `replacement-on-a-fragment-with-segment-repetition.cha` | Replacement on a fragment with segment repetition | E387 line 7 |
| `fragment-with-segment-repetition-without-replacement.cha` | Fragment with segment repetition without replacement | nothing |
| `replacement-on-a-fragment-with-phonetic-form.cha` | Replacement on a fragment with phonetic form | E387 line 7 |
| `phonetic-fragment-without-replacement.cha` | Phonetic fragment without replacement | nothing |
| `a-replaced-fragment-before-a-word.cha` | `&+fri [: friend] world`: a replaced fragment before a word | E387 line 6 |
