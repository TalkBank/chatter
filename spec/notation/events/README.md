# Events

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/notation/events/README.md)

Sounds that are not speech, such as a cough or a laugh, are written as
events: `&=` and a description. An event is not a word: it gets no item
on `%mor`.

## How to write them

The description is one token. It may hold characters that mean something
elsewhere in CHAT, such as stress marks (`ˈ`, `ˌ`), the tag marker `„`,
the vocative marker `‡` or an equals sign; inside an event they are
description text and do not split it.

CHAT manual:
[Local Events](https://talkbank.org/0info/manuals/CHAT.html#Local_Event).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `compound-description.cha` | `&=clears:throat`: a colon inside a description | nothing |
| `descriptions.cha` | Five events whose descriptions hold stress marks, `„`, `‡` and `=`, then one word, the only `%mor` item | nothing |
