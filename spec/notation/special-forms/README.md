# Special form markers

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/notation/special-forms/README.md)

Some words are not in any dictionary or have a special status: a word a
child invented, an onomatopoeia, a word from another language. CHAT marks
them with a suffix after `@`, so that searches can find them and a tagger
knows not to look them up. A word marked this way is still a word: it gets
its own item on `%mor`, where the tagger gives it the category `x`, or
`L2|xxx` for a second-language word.

## How to write them

The marker follows the word with no space. A few of the markers:

| Marker | Meaning | Example |
| --- | --- | --- |
| `@c` | child-invented form | `bingbing@c` |
| `@o` | onomatopoeia | `woofwoof@o` |
| `@s:` and a language code | a word from a second language | `hao3@s:zho` |
| `@x` | a form to exclude from analysis | `stuff@x` |
| `@z:` and a label | a code the project defines | `baba@z:m` |

A word may also carry a part-of-speech hint after `$`, such as `run$n` for
the noun *run*.

CHAT manual:
[Special Form Markers](https://talkbank.org/0info/manuals/CHAT.html#Special_Form_Markers),
[User-defined Special Forms](https://talkbank.org/0info/manuals/CHAT.html#User_Special_Form),
[Second-language Forms](https://talkbank.org/0info/manuals/CHAT.html#SecondLanguage_Marker).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `child-invented.cha` | `bingbing@c`, tagged with the category `x` on `%mor` | nothing |
| `onomatopoeia.cha` | `woofwoof@o` | nothing |
| `second-language.cha` | `hao3@s:zho` in an English utterance, with `zho` declared in `@Languages` | nothing |
| `excluded.cha` | `stuff@x` | nothing |
| `user-defined.cha` | `baba@z:m`, a project's own label `m` | nothing |
| `part-of-speech.cha` | `run$n`: a hint that *run* is a noun here | nothing |
| `combined-suffixes.cha` | Child, onomatopoeic, second-language, excluded, user-defined and POS-hint suffixes together | nothing |
