# E353: Other-completion with no earlier turn

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E353/README.md)

The linker `++` says the speaker completes another speaker's utterance, or latches onto it. Chatter reports E353 when it is the first utterance in the file. The utterance it follows need not trail off (`+...`).

It is an opt-in check: Chatter runs it under `chatter validate --strict-linkers` (registry profile `strict_linkers`), and the examples here are judged under that profile. It is off by default because many existing corpora do not follow the convention.

## The rule

- A `++` utterance follows another speaker's utterance.

## Why

A completion of nothing completes nothing. CLAN CHECK does not check these sequences and accepts the files; Chatter, when asked, is stricter, by the maintainer's ruling of 2026-12-02 (a form CHECK or common sense calls illegal is illegal in Chatter). The same ruling accepts `++` after a turn that did not trail off, as CHECK does: the manual's `++` also marks latching, which needs no trailing off, and only the self-completion `+,` carries a "must". That form was E354 until the ruling retired it.

CHAT manual:
[Utterance Linkers](https://talkbank.org/0info/manuals/CHAT.html#Utterance_Linkers).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `an-other-completion-with-no-earlier-turn.cha` | `++` in the file's first utterance | E353 line 6 |
| `an-other-completion-may-follow-a-trailing-off-turn.cha` | `++` after another speaker's `+...` | nothing |
| `an-other-completion-may-follow-a-complete-utterance.cha` | `++` after another speaker's complete utterance | nothing |
| `an-other-completion-may-follow-a-ca-turn-with-no-terminator.cha` | `++` after another speaker's CA turn with no terminator | nothing |
