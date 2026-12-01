# E351: Self-completion with no earlier turn

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E351/README.md)

The linker `+,` says the speaker completes their own interrupted utterance. Chatter reports E351 when the speaker has no earlier utterance in the file.

It is an opt-in check: Chatter runs it under `chatter validate --strict-linkers` (registry profile `strict_linkers`), and the examples here are judged under that profile. It is off by default because many existing corpora do not follow the convention.

## The rule

- A `+,` utterance follows an earlier utterance by the same speaker.

## Why

A completion of nothing completes nothing. CLAN CHECK does not check these sequences and accepts the files; Chatter, when asked, is stricter.

CHAT manual:
[Utterance Linkers](https://talkbank.org/0info/manuals/CHAT.html#Utterance_Linkers).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-self-completion-with-no-earlier-turn.cha` | `+,` in the speaker's first utterance | E351 line 6 |
