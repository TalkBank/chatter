# Overlap points

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/notation/overlap-points/README.md)

When two speakers talk at once, CHAT marks where the overlap begins and
ends in each speaker's utterance. The top marks `⌈` and `⌉` go in the
utterance that was going on; the bottom marks `⌊` and `⌋` go in the one
that overlapped it.

## How to write them

A mark may be written against a word, at its edge or inside it, or stand
alone between spaces. Where several overlaps need telling apart, each mark
carries the same digit from 2 to 9, as in `⌈2` and `⌊2`.

An overlap mark is not a word: `⌈your⌉` and `butt⌈er⌉` are one `%mor` item
each.

CHAT manual:
[CA Overlaps](https://talkbank.org/0info/manuals/CHAT.html#CA_Overlaps),
[Top Begin Overlap](https://talkbank.org/0info/manuals/CHAT.html#TopBeginOverlap_Delimiter).

The index 1 is not used (E373).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `whole-word.cha` | `⌈your⌉` overlapped by `⌊yes⌋` | nothing |
| `inside-word.cha` | `butt⌈er⌉`: the overlap starts inside a word | nothing |
| `action-in-overlap.cha` | `⌊0 &=laughs⌋`: an utterance with no words, only an event, overlapping | nothing |
| `action-overlapped.cha` | `⌈0 &=laughs⌉`: an utterance with only an event, overlapped by another speaker | nothing |
| `indexed.cha` | `⌈2 where is it ⌉2` and `⌊2 here ⌋2`: marks standing alone, with an index | nothing |
