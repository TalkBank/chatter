# E766: Linker not at the start of an utterance

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E766/README.md)

A linker (`+"`, `++`, `+<`, `+^`, `+,` and the rest) ties an utterance to the one before, so it comes first: linkers form an initial run, before any language precode. Chatter reports E766 on the utterance for a linker anywhere else.

## The rule

- Linkers are an utterance's first items, before its language precode.

## Why

A linker after content links nothing. This is Chatter's decision, and CLAN CHECK rejects the same files (its error 78).

CHAT manual:
[Utterance Linkers](https://talkbank.org/0info/manuals/CHAT.html#Utterance_Linkers).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `quotation-linker-mid-utterance.cha` | `+"` after `ran` | E766 line 6 |
| `linker-after-a-word.cha` | `++` after `know` | E766 line 6 |
| `overlap-linker-mid-utterance.cha` | `+<` after `hello` | E766 line 6 |
| `initial-linkers-control.cha` | Linkers before a language precode, as an utterance's first items | nothing |
| `initial-linkers-across-a-continuation-control.cha` | Two initial linkers with a line continuation between them, still the utterance's first items | nothing |
| `linker-after-bamboo.cha` | A linker after `bamboo` | E766 line 10 |
| `linker-after-birch.cha` | A linker after `birch` | E766 line 12 |
| `linker-after-cedar.cha` | A linker after `cedar` | E766 line 14 |
| `linker-after-fern.cha` | A linker after `fern` | E766 line 16 |
| `linker-after-the-precode.cha` | A linker after the language precode | E766 line 10 |
| `changed-initial-linker-control.cha` | An initial linker changed to another | nothing |
| `ca-initial-linkers-control.cha` | The same in a CA transcript | nothing |
| `ca-linker-after-bamboo.cha` | The same in a CA transcript, after `bamboo` | E766 line 11 |
| `ca-linker-after-birch.cha` | The same in a CA transcript, after `birch` | E766 line 13 |
| `ca-linker-after-cedar.cha` | The same in a CA transcript, after `cedar` | E766 line 15 |
| `ca-linker-after-fern.cha` | The same in a CA transcript, after `fern` | E766 line 17 |
| `ca-linker-after-the-precode.cha` | The same in a CA transcript, after the precode | E766 line 11 |
| `ca-changed-initial-linker-control.cha` | The same in a CA transcript | nothing |
| `a-plus-terminator-written-twice-after-a-filler.cha` | `+...` glued into a `+/.` after a filler | E766 line 6; E316 line 6 |
| `a-precode-alone-ending-the-file.cha` | `*SPK:` holding only `[- zho]`, after an utterance with a linker after its precode, and no `@End` | E766 line 7; E321 line 8; E502 end of file |
