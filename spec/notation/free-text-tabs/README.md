# Tabs in free text

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/notation/free-text-tabs/README.md)

Free-text headers and tiers, such as `@Comment` and `%com`, hold prose.
Chatter's whitespace rules (one tab after the colon, one space between
items, no tab between items) apply to structured lines; free text is
outside them, so a tab inside a comment is part of its text and is not an
error.

CLAN CHECK rejects these files (its error 132, a tab that does not begin a
line). Chatter accepts them; each example is a recorded divergence in
`spec/check-divergences.toml`. A tab between items of a structured line,
such as a main tier or an `@ID` field, remains an error (E370, E316), and so
does a tab right after a media bullet, whose delimiter is a space (E316).

CHAT manual:
[Comment Header](https://talkbank.org/0info/manuals/CHAT.html#Comment_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-tab-inside-a-comment-header.cha` | A tab between two phrases of an `@Comment` | nothing |
| `a-tab-inside-a-comment-tier.cha` | A tab between two phrases of a `%com` | nothing |
| `a-tab-after-a-bullet-in-a-comment-tier.cha` | A tab right after a media bullet inside a `%com`: the whitespace after a bullet is its delimiter, a space (re2c accepted it; CLAN CHECK 132 rejects it too) | E316 line 7 |
| `a-tab-after-a-bullet-in-a-user-defined-tier.cha` | The same in a `%x` tier, whose text is otherwise not interpreted (re2c accepted it) | E316 line 7 |
