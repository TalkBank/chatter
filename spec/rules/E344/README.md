# E344: Quotation precedes with no quotation before it

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E344/README.md)

The terminator `+".` says the quotation came before. Chatter reports E344 when the nearest earlier utterance by the same speaker does not begin with `+"`, or there is none. Other speakers' turns in between do not sever the connection.

It is an opt-in check: Chatter runs it under `chatter validate --strict-linkers` (registry profile `strict_linkers`), and the examples here are judged under that profile. It is off by default because many existing corpora do not follow the convention.

## The rule

- Before `+".`, the same speaker's nearest earlier utterance begins with `+"`.

## Why

A terminator pointing back to a quotation that is not there misattributes the speech. CLAN CHECK does not check these sequences and accepts the files; Chatter, when asked, is stricter.

CHAT manual:
[Utterance Linkers](https://talkbank.org/0info/manuals/CHAT.html#Utterance_Linkers).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-terminator-with-no-preceding-utterance-by-the-same-speaker.cha` | A `+".` terminator with no earlier `+"` utterance by the same speaker | E344 line 7 |
| `the-quoted-utterance-precedes-the-terminator.cha` | The quoted utterance precedes the terminator | nothing |
| `another-speaker-does-not-sever-the-preceding-quotation.cha` | Another speaker does not sever the preceding quotation | nothing |
| `ordinary-same-speaker-speech-severs-the-preceding-quotation.cha` | Ordinary same-speaker speech severs the preceding quotation | E344 line 9 |
