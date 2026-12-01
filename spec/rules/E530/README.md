# E530: Lazy gem inside a gem scope

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E530/README.md)

A lazy gem header `@G` marks a gem that runs to the next `@G`: a flat series, neither nested nor overlapping. Chatter reports E530 at a `@G` while a `@Bg` scope is open. A series of `@G` headers outside any scope is legal, with or without a label.

## The rule

- A `@G` does not appear between a `@Bg` and its `@Eg`.
- `@G` stands alone or with a colon, a tab and a label; a colon with no label is empty header content (E553).

## Why

A lazy gem runs to the next `@G`; inside an explicit scope it has no defined extent. CLAN CHECK accepts a labelled `@G` inside a scope, so Chatter is stricter there. CHECK also rejects a bare `@G` with no colon (its error 2), which the manual allows: `@G` "can either be used alone without a colon or else used with a colon followed by a tab". That is a recorded divergence (a ruling of 2026-11-25, for review).

CHAT manual:
[G Header](https://talkbank.org/0info/manuals/CHAT.html#G_Header), [Bg Header](https://talkbank.org/0info/manuals/CHAT.html#Bg_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `lazy-gem-inside-bg.cha` | A `@G` inside a `@Bg` scope | E530 line 8 |
| `bare-lazy-marker-inside-a-closed-begin-end-pair.cha` | A bare `@G` inside a `@Bg`/`@Eg` pair | E530 line 7 |
| `a-series-of-lazy-gems-on-their-own.cha` | A series of lazy gems on their own | nothing |
| `bare-lazy-gem-markers-outside-explicit-scopes.cha` | Bare `@G` markers outside any scope | nothing |
| `colon-form-still-requires-label-text.cha` | `@G:` with no label | E553 line 6 |
| `colon-without-separator-or-label-is-not-a-bare-marker.cha` | `@G:` with no tab or label | E316 line 6; E525 line 6 |
