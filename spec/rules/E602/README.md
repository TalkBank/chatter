# E602: Malformed dependent tier line

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E602/README.md)

A dependent tier line is `%`, its name, a colon and a tab, then its
content (`%com:\ta note`). A line that starts with `%` but lacks the
colon, or has a space where the tab belongs, is not a dependent tier line
at all: Chatter reports it as an unparsable line (E316). The re2c parser
names the same fault E602.

## The rule

- A dependent tier line is `%name:` followed by a tab.

## Why

The colon and tab are what separate a tier's name from its content;
without them neither can be read. This is Chatter's decision, and CLAN
CHECK rejects the same lines (its errors 2 and 4).

CHAT manual:
[Dependent Tiers](https://talkbank.org/0info/manuals/CHAT.html#DependentTiers).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `tier-name-without-colon.cha` | `%mor` with no colon | E316 line 7 |
| `space-instead-of-tab.cha` | `%com: a note`, a space after the colon | E316 line 7 |
| `name-colon-tab.cha` | `%com:` and a tab | nothing |
