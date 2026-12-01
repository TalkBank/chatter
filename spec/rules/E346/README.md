# E346: Quoted utterance outside a quotation sequence

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E346/README.md)

The linker `+"` marks an utterance as quoted speech. Chatter reports E346 when nothing says whose quotation it is: no earlier utterance by the same speaker ended with `+"/.` and no later one ends with `+".`.

It is an opt-in check: Chatter runs it under `chatter validate --strict-linkers` (registry profile `strict_linkers`), and the examples here are judged under that profile. It is off by default because many existing corpora do not follow the convention.

## The rule

- A `+"` utterance follows the same speaker's `+"/.` or precedes the same speaker's `+".`.

## Why

A quotation with no attribution cannot be tied to the speech that introduces it. CLAN CHECK does not check these sequences and accepts the files; Chatter, when asked, is stricter.

CHAT manual:
[Utterance Linkers](https://talkbank.org/0info/manuals/CHAT.html#Utterance_Linkers).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-utterance-with-no-before-it-and-no-after-it.cha` | A `+"` utterance with no `+"/.` before it and no `+".` after it | E346 line 7 |
| `the-linker-follows-a-quotation-follows-terminator.cha` | The linker follows a quotation-follows terminator | nothing |
| `ca-quotation-precedes-chain-tolerates-surrounding-unterminat.cha` | A CA quotation-precedes chain tolerates surrounding unterminated speech | nothing |
| `ca-omitted-terminators-do-not-supply-a-quotation-relationshi.cha` | CA omitted terminators do not supply a quotation relationship | E346 line 8 |
| `an-attribution-belongs-to-its-own-speaker.cha` | An attribution belongs to its own speaker | E346 line 7 |
