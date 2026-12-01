# E764: Prefixed form glued to the word before

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E764/README.md)

A filler (`&-um`), a nonword (`&~gaga`) and a phonological fragment (`&+fr`) are words of their own, with a space before them; so are an event (`&=laughs`), another speaker's event (`&*MOT:yes`) and the long-feature and nonvocal markers (`&{l=singing`, `&}n=crying`), which begin with the same `&`. Chatter reports E764 on the utterance for one written straight after the word before.

## The rule

- A `&`-prefixed form, word or event, has a space between it and the word before.

## Why

Written glued, `dog&-um` reads as one token to the transcriber but is two words in the file, and nothing else reports it. This is Chatter's decision, and CLAN CHECK rejects the same files (its error 65, and its errors 48 and 66 for the events).

CHAT manual:
[Fillers](https://talkbank.org/0info/manuals/CHAT.html#Filler_Code).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `filler-glued.cha` | `dog&-um` | E764 line 6 |
| `nonword-glued.cha` | `dog&~gaga` | E764 line 6 |
| `fragment-glued.cha` | `dog&+fr` | E764 line 6 |
| `an-event-glued-to-the-preceding-word.cha` | `hello&=laughs` | E764 line 6 |
| `another-speakers-event-glued-to-the-preceding-word.cha` | `now&*MOT:yes` | E764 line 7 |
| `an-event-after-a-space.cha` | `hello &=laughs` | nothing |
| `a-long-feature-begin-glued-to-the-preceding-word.cha` | `am&{l=singing` | E764 line 6 |
| `a-nonvocal-end-glued-to-the-preceding-word.cha` | `please&}n=crying` | E764 line 6 |
