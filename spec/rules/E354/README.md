# E354: Other-completion without trailing off

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E354/README.md)

The linker `++` completes another speaker's utterance. Chatter reports E354 when that speaker's preceding utterance did not end with the trailing-off terminator `+...`.

It is an opt-in check: Chatter runs it under `chatter validate --strict-linkers` (registry profile `strict_linkers`), and the examples here are judged under that profile. It is off by default because many existing corpora do not follow the convention.

## The rule

- A `++` utterance follows another speaker's utterance that ends with `+...`.

## Why

Completing someone else's utterance means they trailed off; without the terminator the transcript says they did not. CLAN CHECK does not check these sequences and accepts the files; Chatter, when asked, is stricter.

CHAT manual:
[Utterance Linkers](https://talkbank.org/0info/manuals/CHAT.html#Utterance_Linkers).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `an-other-completion-after-a-complete-utterance.cha` | `++` after another speaker's complete utterance | E354 line 8 |
| `other-completion-follows-an-explicitly-trailing-off-turn.cha` | Other-completion follows an explicitly trailing-off turn | nothing |
| `deleting-the-trailing-off-terminator-does-not-authorize-othe.cha` | Deleting the trailing-off terminator does not authorize other-completion | E305 line 7; E354 line 8 |
| `ca-terminator-exemption-does-not-invent-trailing-off-evidenc.cha` | The CA terminator exemption does not invent trailing-off evidence | E354 line 9 |
