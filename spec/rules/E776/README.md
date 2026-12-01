# E776: Plus terminator glued to the word before

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E776/README.md)

A terminator that starts with `+` (`+...`, `+/.`, `+//.`, `+/?`, `+!?`, `+"/.`, `+".`, `+//?`, `+..?`, `+.`) is separated from the word before it by a space, whatever the word. Chatter reports E776 on the utterance for one written straight after it. A plain `.`, `?` or `!` may touch its word.

## The rule

- A `+` terminator has a space between it and the word before.

## Why

`+` also joins the parts of a compound (`ice+cream`), so `tower+/.` reads as a compound. This is Chatter's decision, and CLAN CHECK rejects the same files (its errors 19, 66 and 67).

CHAT manual:
[Terminators](https://talkbank.org/0info/manuals/CHAT.html#Terminators).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-compound-word-keeps-its-plus.cha` | A compound word keeps its plus | nothing |
| `after-exclamation-question.cha` | `tower+!?` | E776 line 6 |
| `after-interrupted-question.cha` | `tower+/?` | E776 line 6 |
| `after-interruption.cha` | `tower+/.` | E776 line 6 |
| `after-plus-period.cha` | `tower+.` | E776 line 6 |
| `after-quotation-follows.cha` | `tower+"/.` | E776 line 6 |
| `after-quotation-precedes.cha` | `tower+".` | E776 line 6 |
| `after-self-interrupted-question.cha` | `tower+//?` | E776 line 6 |
| `after-self-interruption.cha` | `tower+//.` | E776 line 6 |
| `after-trailing-off-question.cha` | `tower+..?` | E776 line 6 |
| `after-trailing-off.cha` | `tower+...` | E776 line 6 |
| `glued-after-a-filler.cha` | Glued after a filler | E776 line 6 |
| `glued-after-a-fragment-slash-terminator.cha` | Glued after a fragment, slash terminator | E776 line 6 |
| `glued-after-a-fragment.cha` | Glued after a fragment | E776 line 6 |
| `glued-after-a-nonword.cha` | Glued after a nonword | E776 line 6 |
| `glued-after-an-omitted-word.cha` | Glued after an omitted word | E776 line 6 |
| `glued-after-untranscribed-material.cha` | Glued after untranscribed material | E776 line 6 |
| `plain-exclamation-mark-may-touch-the-word.cha` | Plain exclamation mark may touch the word | nothing |
| `plain-period-may-touch-the-word.cha` | Plain period may touch the word | nothing |
| `plain-question-mark-may-touch-the-word.cha` | Plain question mark may touch the word | nothing |
| `plus-terminator-separated-by-a-space.cha` | Plus terminator separated by a space | nothing |
