# Long events

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/notation/long-events/README.md)

A sound or a movement that goes on while the speaker talks is marked where
it begins and where it ends, so the words between are known to have been
said during it.

## How to write them

| Mark | Meaning |
| --- | --- |
| `&{l=` description ... `&}l=` description | a long vocal event, such as laughing, around the words said during it |
| `&{n=` description ... `&}n=` description | a long nonvocal event, such as waving |

The marks are not words and get no `%mor` item. A nonvocal event can also
be closed in one token, `&{n=points}`, which CLAN CHECK reads the same way.

CHAT manual:
[Local Events](https://talkbank.org/0info/manuals/CHAT.html#Local_Event)
(its section Long Events).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `vocal-and-nonvocal.cha` | `&{l=laughs ... &}l=laughs`, `&{n=waving ... &}n=waving`, and a nonvocal event closed in one token, `&{n=points}` | nothing |
