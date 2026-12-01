# E528: Gem begin and end labels differ

**Last modified:** 2026-12-01 15:53 EST

A labelled gem is closed by an `@Eg` with the same label. Chatter reports
E528 at an `@Eg` whose label (or lack of one) matches no open gem. The
gem it was meant to close stays open, so when nothing else closes it, it
is also reported as unclosed (E526) at its `@Bg`.

## The rule

- An `@Eg` carries the label of the open gem it closes; a bare `@Eg`
  closes a bare `@Bg`.
- An `@Eg` cannot close a different gem because a gem of its label was
  open earlier.

## Why

The label is what pairs an end with its beginning when gems nest. An end
whose label pairs it with nothing open leaves the gem structure
ambiguous. This is Chatter's decision, and CLAN CHECK rejects the same
files (its errors 45 and 46).

CHAT manual:
[Bg Header](https://talkbank.org/0info/manuals/CHAT.html#Bg_Header),
[Eg Header](https://talkbank.org/0info/manuals/CHAT.html#Eg_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `end-label-differs.cha` | `@Eg: Game` matches no opening and leaves `@Bg: Story` open | E528 line 8; E527 line 8; E526 line 6 |
| `closed-label-cannot-close-another.cha` | `@Eg: work` a second time, while `play` is still open | E528 line 11 |
| `bare-end-after-closed-bare-pair.cha` | A bare `@Eg` after the bare pair closed, while `play` is open | E528 line 11 |
| `matching-labels.cha` | `@Bg: Story` closed by `@Eg: Story` | nothing |
