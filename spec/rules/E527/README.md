# E527: @Eg without a matching @Bg

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E527/README.md)

`@Bg` opens a gem (a stretch of the transcript marked for analysis) and
`@Eg` closes it. Chatter reports E527 at an `@Eg` that closes nothing: no
gem is open, or the one it names was already closed.

## The rule

- Every `@Eg` closes a gem that is open at that point.
- A gem is closed once.

## Why

Analysis programs select the utterances between a `@Bg` and its `@Eg`. An
`@Eg` that closes nothing leaves the boundaries of every gem around it in
doubt. This is Chatter's decision, and CLAN CHECK rejects the same files
(its error 46).

CHAT manual:
[Bg Header](https://talkbank.org/0info/manuals/CHAT.html#Bg_Header),
[Eg Header](https://talkbank.org/0info/manuals/CHAT.html#Eg_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `end-without-begin.cha` | An `@Eg` with no `@Bg` before it | E527 line 7 |
| `labelled-gem-closed-twice.cha` | `@Eg: episode1` twice for one `@Bg` | E527 line 9 |
| `unlabelled-gem-closed-twice.cha` | A bare `@Eg` twice for one bare `@Bg` | E527 line 9 |
| `end-closes-open-gem.cha` | An `@Eg` closing the open gem | nothing |
