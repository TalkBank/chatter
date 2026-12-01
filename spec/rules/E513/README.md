# E513: Participant entry without a role

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E513/README.md)

An `@Participants` entry is a speaker code, an optional name and a role. Chatter reports E513 at an entry that has a speaker code and nothing after it. A role that is not one of CHAT's roles is E532; an entry with more than a name and a role is E554.

## The rule

- Every `@Participants` entry ends with a role.

## Why

The manual identifies a participant by "their speaker ID, their name and their role"; the name may be left out, the role may not, and the matching `@ID` cannot supply it. CLAN CHECK rejects the same files (its errors 12, 18, 100 and 142).

CHAT manual:
[Participants Header](https://talkbank.org/0info/manuals/CHAT.html#Participants_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-code-with-no-role.cha` | `CHI` alone, with no role | E513 line 4; E513 line 4 |
| `code-name-and-role.cha` | Code, name and role | nothing |
| `named-participants-with-a-joined-multiword-unicode-name.cha` | A multiword Unicode name joined with an underscore (`Éva_Marie`) | nothing |
| `delete-the-second-participant-name-and-role.cha` | The second participant's name and role deleted | E513 line 4; E513 line 4 |
