# E512: Empty participant code in @Participants

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E512/README.md)

Each `@Participants` entry is a speaker code, an optional name and a
role. An entry's first word is always read as its code, so a transcript
cannot contain an entry without one: an entry that gives only a role,
such as `Target_Child`, is read as the code `Target_Child` with no role,
and is reported as an empty role (E513). E512 itself is reported only for
a model built by a program, never for a file.

## The rule

- Every `@Participants` entry begins with its speaker code.
- An entry with one word is a code without a role (E513).

## Why

A participant's code is how every utterance and `@ID` refers to them.
This is Chatter's decision, and CLAN CHECK rejects the same header (its
error 60).

CHAT manual:
[Participants Header](https://talkbank.org/0info/manuals/CHAT.html#Participants_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `role-without-code.cha` | `@Participants` giving only the role `Target_Child`, so `CHI` speaks undeclared | E513 line 4; E308 line 5 |
| `code-and-role.cha` | A code and a role | nothing |
