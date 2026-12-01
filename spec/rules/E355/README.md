# E355: Other-completion of the same speaker

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E355/README.md)

The linker `++` completes a different speaker's utterance. Chatter reports E355 when the preceding utterance is the same speaker's; completing one's own utterance is `+,`.

It is an opt-in check: Chatter runs it under `chatter validate --strict-linkers` (registry profile `strict_linkers`), and the examples here are judged under that profile. It is off by default because many existing corpora do not follow the convention.

## The rule

- A `++` utterance follows a different speaker's utterance.

## Why

Other-completion of oneself mislabels a self-completion. CLAN CHECK does not check these sequences and accepts the files; Chatter, when asked, is stricter.

CHAT manual:
[Utterance Linkers](https://talkbank.org/0info/manuals/CHAT.html#Utterance_Linkers).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `an-other-completion-of-the-same-speakers-turn.cha` | `++` after the same speaker's trailing-off utterance | E355 line 7 |
