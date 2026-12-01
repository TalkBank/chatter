# Freecodes

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/notation/freecodes/README.md)

A freecode, `[^ text]`, is a note or code placed on the main line at the
point it applies to. It is not a word: it gets no item on `%mor`, and it
is not attached to the word before it the way a scoped annotation is.

## How to write them

A freecode stands where it is written, and Chatter keeps it there: before
the first word of an utterance, between words, inside a group, or as the
first thing in a group. All of these are legal:

| Written | Where the freecode is |
| --- | --- |
| `[^ pw1] <you> [//] you went .` | before a group |
| `<hello [^ pw1] there> [/] hello .` | after a word inside a group |
| `<[^ pw1] you> [//] you went .` | opening a group |

A freecode may open any kind of group: angle brackets (annotated or
retraced), a quotation, a phonological group or a sign group. The group
must still hold something besides freecodes: `<[^ pw1]> [!]` encloses
nothing and is reported as E370, with examples under `spec/rules/E370/`.

The CHAT manual describes `[^ text]` as a local event, a comment or event
description inserted "at an exact place where it occurs in the utterance".
Transcripts use that place to attach a code to the material that follows
it inside the group. Moving the code out of the group would change what
it sits next to, and could attach it to the preceding word instead, so
the position inside the group is kept as written.

CLAN CHECK accepts a freecode before a group and after a word inside one.
It rejects a freecode directly after a group's opening mark, for every
kind of group, with its error 161 ("Space character is required before
'[' code item"), a spacing check that does not depend on the kind of
group. Chatter accepts these on purpose; each one is recorded in
`spec/check-divergences.toml`.

CHAT manual:
[Local Events](https://talkbank.org/0info/manuals/CHAT.html#Local_Event).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `opening-a-retraced-group.cha` | `<want> [//] <[^ pw1] you> [//] you went .`: a freecode opening a retraced group; `%mor` has items only for `you went` | nothing |
| `opening-an-angle-group.cha` | `<[^ pw1] hello> [!]`: a freecode opening an annotated angle group | nothing |
| `opening-a-quotation.cha` | A freecode opening a quotation | nothing |
| `opening-a-phonological-group.cha` | A freecode opening a phonological group | nothing |
| `opening-a-sign-group.cha` | A freecode opening a sign group | nothing |
| `before-a-retraced-group.cha` | `[^ pw1] <you> [//]`: the freecode before the group | nothing |
| `after-a-word-in-a-group.cha` | `<hello [^ pw1] there> [/]`: a freecode after a word inside a group | nothing |
