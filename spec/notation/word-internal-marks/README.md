# Marks inside a word

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/notation/word-internal-marks/README.md)

A word can carry marks that say how it was pronounced or how it is built,
without becoming more than one word. Each of the words below is one item
on `%mor`, written there as the word itself, without its marks.

## How to write them

| Mark | Example | Meaning |
| --- | --- | --- |
| `:` | `no:::`, `s:paghetti` | the sound before it is lengthened; at the end of a word or inside it |
| `^` | `spa^ghetti` | a pause inside the word |
| `ˈ` `ˌ` | `ˌbaˈna:nas`, `ˌhello` | primary and secondary stress, before the syllable they mark; a word may carry secondary stress alone |
| `(...)` | `(be)cause` | sounds the speaker left out of a word whose meaning is clear |
| `+` | `ice+cream` | the parts of a compound |
| `~` | `le~ha` | a clitic attached to the word |

A colon written between two parts of a word, as in `s:paghetti`, is a
lengthening and not a separator: `s:paghetti` is one word.

CHAT manual:
[Disfluency Transcription](https://talkbank.org/0info/manuals/CHAT.html#Lengthening_Marker),
[Primary Stress](https://talkbank.org/0info/manuals/CHAT.html#PrimaryStress_Element),
[Secondary Stress](https://talkbank.org/0info/manuals/CHAT.html#SecondaryStress_Element),
[Incomplete and Omitted Words](https://talkbank.org/0info/manuals/CHAT.html#Omitted_Words),
[Compounds and Linkages](https://talkbank.org/0info/manuals/CHAT.html#Compounds_and_Linkages).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `lengthening.cha` | `no:::` and `s:paghetti`: lengthening at the end of a word and inside it | nothing |
| `syllable-pause.cha` | `spa^ghetti`: one word, one `%mor` item | nothing |
| `primary-and-secondary-stress.cha` | `ˌbaˈna:nas`: secondary and primary stress in one word | nothing |
| `secondary-stress-alone.cha` | `ˌhello`: a word with only secondary stress, as connected speech can have it (CLAN CHECK accepts it too) | nothing |
| `shortening.cha` | `(be)cause`, which `%mor` reads as `because` | nothing |
| `compound.cha` | `ice+cream`, one `%mor` item `icecream` | nothing |
| `capitalized-compound.cha` | `Mickey+Mouse`: a compound of capitalized parts, one `%mor` item | nothing |
| `clitic.cha` | `le~ha` in Arabic, one `%mor` item holding both parts | nothing |
| `combined-boundaries.cha` | Repeated compounds, clitics, syllable pauses, stress, lengthening and combined suffix boundaries | nothing |
| `shortening-with-form-and-pos.cha` | `hel(lo)@b$n` retains its shortening, special form and part-of-speech hint on the same word | nothing |
