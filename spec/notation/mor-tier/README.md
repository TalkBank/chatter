# The morphology tier

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/notation/mor-tier/README.md)

`%mor` gives the morphological analysis of an utterance: one item for
every word that counts, in order, ending with the utterance's terminator.
An item is a part of speech and a lemma joined by `|`, followed by
features after `-`. The forms below are the ones taggers write today;
what makes an item unreadable is E702's page.

## How to write them

| Form | Example | Meaning |
| --- | --- | --- |
| features | `noun\|cake-Plur` | flat features after `-` |
| a keyed feature | `noun\|cookie-Number=Plur` | a feature with its name; it comes last |
| a multivalue | `pron\|what-Acc-Int,Rel` | a comma between two values |
| a clitic | `propn\|Mommy~aux\|be-Fin-Ind-Pres-S3` | one word, two items joined by `~` |
| two clitics | `pron:pers\|we-Nom-S1~aux\|have-Tense=Past~aux\|have-Fin-Mood=Ind` | `we'd've` |
| a linked lemma | `noun\|ice_cream` | the main tier's `ice_cream`, one word |

An utterance with no word that counts has a `%mor` tier with only its
terminator.

CHAT manual:
[Morphological Tier](https://talkbank.org/0info/manuals/CHAT.html#Morphological_Tier),
[MOR Format](https://talkbank.org/0info/manuals/CHAT.html#MOR_Format).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `features.cha` | Five items with flat features | nothing |
| `keyed-feature.cha` | `noun\|cookie-Number=Plur` | nothing |
| `multivalue.cha` | `pron\|what-Acc-Int,Rel` | nothing |
| `clitic.cha` | `Mommy's` as `propn\|Mommy~aux\|be...` | nothing |
| `postclitics.cha` | `we'd've` with two clitics | nothing |
| `compound-lemma.cha` | `ice_cream` with the lemma `ice_cream` | nothing |
| `no-items.cha` | `&-uh .` with `%mor` holding only `.` | nothing |
