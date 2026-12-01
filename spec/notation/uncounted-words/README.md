# Words that are not counted

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/notation/uncounted-words/README.md)

Not everything a speaker produces is a word of their language, and not
every word the transcript records was actually said. CHAT marks these
forms so that a count of words, a `%mor` tier or a search leaves them out,
while the transcript still shows where they were.

## How to write them

| Form | Example | Use it for |
| --- | --- | --- |
| `&-` | `&-uh` | a filled pause (a filler) |
| `&~` | `&~gaga` | a nonword that is neither a filler nor a fragment |
| `&+` | `&+sh` | a phonological fragment: the start of a word not finished |
| `0` | `0is` | a word the speaker left out, written where it belongs |
| `xxx` | `xxx` | speech the transcriber could not make out |
| `yyy` | `yyy` | speech not made out as words, transcribed by sound on `%pho` |
| `www` | `www` | material deliberately not transcribed, explained on `%exp` |

The prefix is written against the word, with no space.

None of these forms gets an item on `%mor` or `%gra`. That is why the
examples below carry a `%mor` tier: Chatter accepts it only when it has one
item for every word that counts and none for these. A tier that aligns
with every spoken form, such as `%pho`, still has an item for `yyy`, which
is what `yyy` is for.

CHAT manual:
[Fragments, Fillers, and Nonwords](https://talkbank.org/0info/manuals/CHAT.html#PhonologicalFragment_Code),
[Incomplete and Omitted Words](https://talkbank.org/0info/manuals/CHAT.html#Omitted_Words),
[Untranscribed Material](https://talkbank.org/0info/manuals/CHAT.html#UntranscribedMaterial_Code).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `filler.cha` | `&-uh I want that`: the filler gets no `%mor` item | nothing |
| `nonword.cha` | `&~gaga where is it ?`: a nonword before a question | nothing |
| `fragment.cha` | `&+sh she went home`: a fragment before the word that follows | nothing |
| `omitted-word.cha` | `the dog 0is barking`: the omitted auxiliary gets no `%mor` item | nothing |
| `unintelligible.cha` | `xxx the ball`: speech that could not be made out | nothing |
| `unintelligible-with-sounds.cha` | `I want yyy` with `%pho`: three `%pho` items, two `%mor` items | nothing |
| `untranscribed.cha` | `www` with an `%exp` tier saying what was left out | nothing |
