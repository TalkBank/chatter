# E532: Invalid participant role

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E532/README.md)

The last word of each `@Participants` entry, and the eighth field of
each `@ID`, is the participant's role, taken from the standard list in the
CHAT manual (`Target_Child`, `Mother`, `Investigator` and the rest).
Chatter reports E532 for a role not on the list, in either header. The
spelling and letter case must match the list. The declared role and the
role in the matching ID also have to agree.

## The rule

- A role is one of the manual's standard roles, spelled exactly.
- The role in an `@ID` matches the role declared for that speaker.
- `Mom`, `Dad`, misspellings and lower-case forms (`mother`) are not
  roles.

## Why

Analyses select speakers by role across corpora, which works only if
every corpus spells the roles the same way. This is Chatter's decision,
and CLAN CHECK rejects the same headers (its errors 15 and 142).

CHAT manual:
[Participants Header](https://talkbank.org/0info/manuals/CHAT.html#Participants_Header), [ID Header](https://talkbank.org/0info/manuals/CHAT.html#ID_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `invalid-participant-role.cha` | The role `InvalidRole` in both headers | E532 line 4; E532 line 6 |
| `name-in-role-position.cha` | `MOT Éva Marie`: the role missing, so the name `Marie` is read as the role | E532 line 4; E532 line 6 |
| `misspelled-and-colloquial-roles.cha` | `Target_child`, `Mom`, `Dad`, `Adul`, `Teachr`, `Studnt` | E532 line 4; E532 line 5; E532 line 6; E532 line 7; E532 line 8; E532 line 9; E532 line 10 |
| `lowercase-roles.cha` | Standard roles written in lower case | E532 line 4; E532 line 5; E532 line 6; E532 line 7; E532 line 8; E532 line 9; E532 line 10 |
| `valid-roles-disagree-between-headers.cha` | `Target_Child` in `@Participants` and `Child` in the matching ID | E532 line 5 |
| `roles-from-the-manual.cha` | `Target_Child`, `Mother`, `Investigator` | nothing |
| `family-and-education-roles.cha` | Family and education roles in both headers | nothing |
