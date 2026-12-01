# The phonology tier

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/notation/pho-tier/README.md)

`%pho` gives the pronunciation of an utterance, usually in IPA: one item
for every spoken word, including `yyy` (see uncounted-words), in order.
Unlike `%mor` it has no terminator.

## How to write them

- Each item is the sounds of one word: `mɛ`, `sɛ`, `sa`.
- A compound keeps its `+`: `foo+bar`.
- Tone marks are part of the item: `ma¹⁵`, `kjaꜞ`.
- A pause may be written on `%pho` where the main tier has it: `(..)`.
- A phonological group in `‹ ›` on the main tier may be written as a group on `%pho`.

CHAT manual:
[Phonology Tier](https://talkbank.org/0info/manuals/CHAT.html#Phonology_Tier),
[Phonological Group](https://talkbank.org/0info/manuals/CHAT.html#Phonological_Group).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `words.cha` | Three words, three items | nothing |
| `ipa.cha` | French in IPA | nothing |
| `compound.cha` | `foo+bar` on both tiers | nothing |
| `tones.cha` | Superscript and modifier-letter tone marks | nothing |
| `pause.cha` | A pause in the same place on both tiers | nothing |
| `groups.cha` | `‹a b› c` on both tiers | nothing |
| `ordered-groups-on-both-phonology-tiers.cha` | Two phonology groups separated by one word on each of `%mod` and `%pho`, with different model and actual phones | nothing |
