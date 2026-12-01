# Retraces and repetitions

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/notation/retraces/README.md)

Speakers repeat themselves, correct themselves and start over. CHAT marks
the words they took back, so that a count of words, a `%mor` tier or a
search sees only what the speaker finally said, while the transcript still
records everything they said.

## How to write them

A marker in square brackets follows the material it takes back:

| Marker | Use it when the speaker |
| --- | --- |
| `[/]` | repeats the same words |
| `[//]` | corrects what they said |
| `[///]` | reformulates the whole message |
| `[/-]` | abandons a start and says something else |

The marker takes back the one word before it. To take back more than one
word, put them in angle brackets: `<I want> [/]`. The words that follow the
marker are the ones that count.

Retraced words are left out of `%mor` and `%gra`: each tier has one item for
every word that counts, and none for the words taken back. That is why
every example below carries a `%mor` tier: Chatter accepts it only when the
retraced words are left out.

A retraced word may carry its own replacement and error code, as in
`tika@u [: kitty] [* p:n] [//]`.

CHAT manual:
[Retracing and Repetition](https://talkbank.org/0info/manuals/CHAT.html#Retracing_Scope).

Mistakes with retraces have their own pages: a marker with nothing after
it (E370), a marker that takes back only another marker (E377), and a
marker that takes back no words, such as `&=laughs [//]` (E378).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `repetition.cha` | `I [/] I want that`: one repeated word, so `%mor` has three items | nothing |
| `group-repetition.cha` | `<I want> [/]`: angle brackets take back two words | nothing |
| `correction.cha` | `<the dog> [//] the cat`: a correction; only `the cat ran away` counts | nothing |
| `reformulation.cha` | `<I want the> [///] give me that`: a new start for the whole message | nothing |
| `false-start.cha` | `<the book> [/-] where is the magazine ?`: an abandoned start | nothing |
| `replaced-word-corrected.cha` | A mispronounced word with its target and error code, then corrected | nothing |
| `group-contents.cha` | A retraced group holding an action with a paralinguistic note, a retraced group, a retrace, a long vocal event and a long nonvocal event | nothing |
