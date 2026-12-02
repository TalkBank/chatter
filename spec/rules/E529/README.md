# E529: Gem nested inside a gem of the same label

**Last modified:** 2026-12-02 09:50 EST

Gems may nest, but a gem may not open inside an open gem of the same
label, and a bare gem may not open inside an open bare gem. Chatter
reports E529 at the inner `@Bg`.

## The rule

- A `@Bg` does not repeat the label of a gem that is still open.
- A bare `@Bg` does not open inside an open bare gem.
- A label may be reused after its earlier gem has closed, and a gem may
  nest inside a gem of a different label.

## Why

An `@Eg` finds its `@Bg` by label. With two open gems of one label, which
one an `@Eg` closes is undefined, so the gem boundaries cannot be read.
The maintainer ruled it illegal on 2026-12-02 (a form CLAN CHECK or common sense calls illegal is illegal in Chatter). CLAN CHECK accepts both violations below;
Chatter is stricter. The [two-range limit](../E555/README.md) also
applies when the labels are distinct.

CHAT manual:
[Bg Header](https://talkbank.org/0info/manuals/CHAT.html#Bg_Header),
[Eg Header](https://talkbank.org/0info/manuals/CHAT.html#Eg_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `same-label-nested.cha` | `@Bg: test` inside an open `test` gem | E529 line 8 |
| `unlabelled-nested.cha` | A bare `@Bg` inside an open bare gem | E529 line 7 |
| `different-label-nested.cha` | A `work` gem inside a `play` gem | nothing |
| `label-reused-after-close.cha` | `episode1` opened again after it closed | nothing |
