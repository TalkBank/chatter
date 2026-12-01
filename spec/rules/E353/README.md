# E353: Other-completion with no earlier turn

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E353/README.md)

The linker `++` says the speaker completes another speaker's utterance. Chatter reports E353 when it is the first utterance in the file.

It is an opt-in check: Chatter runs it under `chatter validate --strict-linkers` (registry profile `strict_linkers`), and the examples here are judged under that profile. It is off by default because many existing corpora do not follow the convention.

## The rule

- A `++` utterance follows another speaker's utterance.

## Why

A completion of nothing completes nothing. CLAN CHECK does not check these sequences and accepts the files; Chatter, when asked, is stricter.

CHAT manual:
[Utterance Linkers](https://talkbank.org/0info/manuals/CHAT.html#Utterance_Linkers).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `an-other-completion-with-no-earlier-turn.cha` | `++` in the file's first utterance | E353 line 6 |
