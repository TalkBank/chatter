# E504: Missing required header

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E504/README.md)

Every CHAT file must have `@Begin`, `@Languages` and `@Participants`.
Chatter reports E504 once for each one missing, at the end of the file
(there is no line to point at), naming the header.

## The rule

- `@Begin`, `@Languages` and `@Participants` are obligatory. (`@UTF8` and
  `@End` are required too, and have their own codes, E503 and E502.)
- A missing `@Participants` also leaves every speaker undeclared, which is
  reported as E522 on each line that uses one.
- A missing `@Languages` leaves a word's explicit language marker, such as
  `hola@s:spa`, nothing to refer to; the file is still reported once, as
  E504.

## Why

`@Languages` says which language every word is in, and `@Participants`
says who every speaker code is. A transcript without them cannot be read
correctly by a person or a program. This is Chatter's decision, and CLAN
CHECK rejects the same files (its errors 61, 77 and 126).

CHAT manual:
[Begin Header](https://talkbank.org/0info/manuals/CHAT.html#Begin_Header),
[Languages Header](https://talkbank.org/0info/manuals/CHAT.html#Languages_Header),
[Participants Header](https://talkbank.org/0info/manuals/CHAT.html#Participants_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `no-participants-header.cha` | No `@Participants`, so the `@ID` line and the turn name an undeclared speaker | E504 end of file; E522 line 4; E522 line 5 |
| `no-languages-header.cha` | No `@Languages` | E504 end of file |
| `no-languages-header-with-language-marker.cha` | No `@Languages`, with a word marked `@s:spa` | E504 end of file |
| `required-headers-present.cha` | The three required headers present | nothing |
| `mixed-language-with-declarations.cha` | A word marked `@s:spa`, with both languages declared | nothing |
