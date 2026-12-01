# The grammatical relations tier

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/notation/gra-tier/README.md)

`%gra` gives the dependency structure of an utterance: one relation for
every `%mor` item, each clitic counted as an item, and one for the
terminator. A relation is `index|head|LABEL`: the item's position, the
position of its head (`0` for the root) and a Universal Dependencies
relation, optionally with subtypes after `-` (`NMOD-POSS`).

CHAT manual:
[Grammatical Relations](https://talkbank.org/0info/manuals/CHAT.html#GrammaticalRelations_Tier).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `one-word.cha` | `1\|0\|ROOT 2\|1\|PUNCT` | nothing |
| `sentence.cha` | A subject, a root and an object | nothing |
| `clitic.cha` | `where's your cup ?`: the clitic is its own relation, and `NMOD-POSS` carries a subtype | nothing |
