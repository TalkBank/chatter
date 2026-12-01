# E352: Self-completion without an interruption

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E352/README.md)

The linker `+,` completes the same speaker's interrupted utterance. Chatter reports E352 when the speaker's earlier utterance did not end with the interruption terminator `+/.`, or every earlier interruption has already been completed: each interruption satisfies one self-completion.

It is an opt-in check: Chatter runs it under `chatter validate --strict-linkers` (registry profile `strict_linkers`), and the examples here are judged under that profile. It is off by default because many existing corpora do not follow the convention.

## The rule

- A `+,` utterance completes an earlier `+/.` utterance by the same speaker that no other `+,` has completed.

`+≈` continues the same speaker's CA turn and does not consume an interruption.

## Why

A self-completion of a complete utterance says the speaker was interrupted when they were not. CLAN CHECK does not check these sequences and accepts the files; Chatter, when asked, is stricter.

CHAT manual:
[Utterance Linkers](https://talkbank.org/0info/manuals/CHAT.html#Utterance_Linkers).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-self-completion-after-a-complete-utterance.cha` | `+,` after the speaker's complete utterance | E352 line 7 |
| `a-resumed-turn-can-be-interrupted-again-before-its-next-comp.cha` | A resumed turn can be interrupted again before its next completion | nothing |
| `an-already-consumed-interruption-cannot-satisfy-another-self.cha` | An interruption already completed cannot satisfy another self-completion | E352 line 11 |
| `ca-continuation-after-interposed-speech.cha` | CA interposed speech and a separate no-break continuation pass strict linker validation. The morphology describes the main speaker only. | nothing |
