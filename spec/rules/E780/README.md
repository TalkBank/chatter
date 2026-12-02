# E780: Redundant utterance language

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E780/README.md)

A `[- CODE]` precode puts one utterance in a language other than the one it
would otherwise be in. Every utterance without a precode is in the primary
language of the transcript, the first code of `@Languages`. Chatter reports
E780 at the precode when it names that primary language, since the utterance
is already in it.

## The rule

- A `[- CODE]` precode names a language other than the first code of
  `@Languages`.
- The language in force is the file's primary language for every utterance
  and every speaker. A speaker's `@ID` language does not change it, and a
  precode does not carry over to the next utterance.
- Without an admitted `@Languages` declaration (missing, unreadable or
  repeated), no language is in force, so no precode repeats it; the header's
  own error reports that file.

## Why

A precode marks a switch. Writing one that switches nowhere makes the
utterance look like a code switch and hides the transcriber's intent, so
check that the precode was meant and remove the repetition. This is the
utterance-level case of [E257](../E257/README.md), where a word language
marker repeating the language in force is removed. Chatter enforces it more
strictly than CLAN CHECK, which accepts the repetition.

E755 covers a precode naming a language `@Languages` does not declare; a
precode naming the primary language is always declared, so the two never
meet on one precode.

CHAT manual:
[Language Switching](https://talkbank.org/0info/manuals/CHAT.html#Language_Switching),
[Languages Header](https://talkbank.org/0info/manuals/CHAT.html#Languages_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `precode-names-the-file-language.cha` | `[- eng]` where `eng` is the first of two declared languages | E780 line 6 |
| `precode-names-the-file-language-in-a-monolingual-file.cha` | `[- eng]` where `eng` is the only declared language | E780 line 6 |
| `speaker-language-does-not-change-the-language-in-force.cha` | `[- eng]` from a speaker whose `@ID` language is `spa`: the file's primary language is still in force | E780 line 6 |
| `precode-names-a-second-declared-language.cha` | `[- spa]` switches to the second declared language | nothing |
| `precode-names-english-in-a-spanish-file.cha` | `[- eng]` where `spa` is the primary language | nothing |
| `speaker-language-is-not-in-force.cha` | `[- spa]` from a speaker whose `@ID` language is `spa` is still a switch | nothing |
| `a-precode-does-not-carry-to-the-next-utterance.cha` | Two consecutive `[- spa]` utterances each switch from `eng` | nothing |
