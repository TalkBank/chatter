# E526: @Bg without a matching @Eg

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E526/README.md)

Chatter reports E526 at a `@Bg` whose gem is never closed: no `@Eg` with
its label (or, for a bare `@Bg`, no bare `@Eg`) follows it before the end
of the transcript. Each unclosed `@Bg` is reported, so two unclosed bare
begins give two reports (the second is also nested inside the first,
E529).

## The rule

- Every `@Bg` is closed by a matching `@Eg` later in the transcript.

## Why

A gem is the material between its `@Bg` and `@Eg`. A gem that never
closes has no extent, so no program can tell what it marks. This is
Chatter's decision, and CLAN CHECK rejects the same files (its error 45).

CHAT manual:
[Bg Header](https://talkbank.org/0info/manuals/CHAT.html#Bg_Header),
[Eg Header](https://talkbank.org/0info/manuals/CHAT.html#Eg_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `labelled-gem-never-closed.cha` | `@Bg: episode1` with no `@Eg` | E526 line 6 |
| `unlabelled-gem-never-closed.cha` | A bare `@Bg` with no `@Eg` | E526 line 6 |
| `two-unlabelled-gems-never-closed.cha` | Two bare `@Bg`, neither closed | E526 line 6; E529 line 7 |
| `labelled-gem-closed.cha` | `@Bg: episode1` closed by `@Eg: episode1` | nothing |
| `unlabelled-gem-closed.cha` | A bare `@Bg` closed by a bare `@Eg` | nothing |
