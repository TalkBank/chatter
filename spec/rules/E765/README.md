# E765: Separator or pause glued to what follows

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E765/README.md)

A separator (`:` or `;`) and a pause are items of their own, with a space after them. Chatter reports E765 on the utterance for one with the next item written straight after it, inside a group too. A pause glued to the word before is E751; a semicolon is E769 whatever its spacing.

## The rule

- A separator or pause has a space between it and what follows.

## Why

Written glued, `:and` reads as one token but is two items in the file. This is Chatter's decision. CLAN CHECK rejects the colon and semicolon files (its errors 11 and 48) and accepts the glued pauses; Chatter is stricter there.

CHAT manual:
[Separators](https://talkbank.org/0info/manuals/CHAT.html#Separators).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `colon-glued.cha` | `:and` | E765 line 6 |
| `semicolon-glued-to-a-semicolon.cha` | `;;`: two semicolons, the first glued to the second | E769 line 6; E769 line 6; E765 line 6 |
| `pause-glued.cha` | `(.)and` | E765 line 6 |
| `pause-glued-in-a-group.cha` | `<(.)and then>` | E765 line 6 |
| `pause-in-a-group-control.cha` | `<(.) and then>` | nothing |
| `an-interposed-word-with-a-doubled-colon.cha` | `&*MOT::café`: an interposed word with a doubled colon, an error marker glued to a pause | E316 line 7; E342 line 7; E765 line 7 |
