# E246: Lengthening with nothing spoken before it

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E246/README.md)

The lengthening mark `:` follows the sound it lengthens. Chatter reports E246 at a `:` with no spoken material before it in the word: after a shortening, whose material was not said, whatever the colon count, form marker or nonword category. Ordinary words, fillers and phonetic forms with spoken text before their colons are legal. A word that begins with `:` is a separator glued to the word (E765).

## The rule

- Lengthening follows spoken material in the same word.

## Why

Lengthening stretches a sound that was said; after a shortening there is none. CLAN CHECK rejects the word starting with a colon (its error 11) and the shortened nonword (its errors 42 and 65), and accepts the other shortening cases; Chatter is stricter there.

CHAT manual:
[Lengthening](https://talkbank.org/0info/manuals/CHAT.html#Lengthening_Marker), [Noncompletion](https://talkbank.org/0info/manuals/CHAT.html#Noncompletion_Code).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-word-starting-with-a-colon.cha` | A word starting with a colon: a glued separator, not lengthening | E765 line 6 |
| `filler-with-two-colons.cha` | Filler with two colons | nothing |
| `lengthening-after-a-shortened-nonword-syllable.cha` | Lengthening after a shortened nonword syllable | E246 line 7 |
| `lengthening-after-a-shortened-syllable.cha` | Lengthening after a shortened syllable | E246 line 7 |
| `lengthening-after-a-shortening-with-a-form-marker.cha` | Lengthening after a shortening, with a form marker | E246 line 7 |
| `lengthening-after-a-spoken-syllable.cha` | Lengthening after a spoken syllable | nothing |
| `lengthening-follows-spoken-text.cha` | Lengthening follows spoken text | nothing |
| `lengthening-has-no-preceding-spoken-text.cha` | Lengthening has no preceding spoken text | E246 line 6; E209 line 6 |
| `lengthening-in-a-nonword.cha` | Lengthening in a nonword | nothing |
| `lengthening-with-a-form-marker.cha` | Lengthening with a form marker | nothing |
| `ordinary-word-with-three-colons.cha` | Ordinary word with three colons | nothing |
| `ordinary-word-with-two-colons.cha` | Ordinary word with two colons | nothing |
| `phonetic-filler-with-three-colons.cha` | Phonetic filler with three colons | nothing |
| `phonetic-filler-with-two-colons.cha` | Phonetic filler with two colons | nothing |
| `spoken-text-after-shortening-licenses-lengthening.cha` | Spoken text after shortening licenses lengthening | nothing |
| `triple-lengthening-after-a-shortened-syllable.cha` | Triple lengthening after a shortened syllable | E246 line 7 |
| `triple-lengthening-after-a-spoken-syllable.cha` | Triple lengthening after a spoken syllable | nothing |
| `a-filler-with-three-colons.cha` | A filler lengthened with three colons | nothing |
