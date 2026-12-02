# E756: Empty dependent tier

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E756/README.md)

A dependent tier with free-text content (`%com`, `%add`, `%tim`, a language tier, a user-defined `%x` tier and the rest) holds something. Chatter reports E756 on a tier whose content is empty or only white space, a no-break space or a bare continuation included. An unsupported tier label is E605, and its content is not checked.

## The rule

- A free-text dependent tier has content other than white space.

## Why

A tier with nothing in it annotates nothing. The maintainer ruled it illegal on 2026-12-02 (a form CLAN CHECK or common sense calls illegal is illegal in Chatter). CLAN CHECK rejects most of these files (its error 31, and 123 for trailing white space) and accepts the empty user-defined tiers; Chatter is stricter.

CHAT manual:
[Dependent Tiers](https://talkbank.org/0info/manuals/CHAT.html#DependentTiers).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `empty-user-defined-tier.cha` | `%xtst` with only a space | E756 line 7 |
| `empty-eng-tier.cha` | `%eng` empty | E756 line 7 |
| `empty-com.cha` | `%com` empty | E756 line 7 |
| `empty-tim.cha` | `%tim` empty | E756 line 7 |
| `whitespace-only-com.cha` | `%com` with a space and a tab | E756 line 7 |
| `whitespace-only-add.cha` | `%add` with a space and a tab | E756 line 7 |
| `empty-unsupported-tier.cha` | `%foo` empty: an unsupported tier, not checked for content | E605 line 7 |
| `no-break-space-on-an-unsupported-tier.cha` | `%foo` with a no-break space | E605 line 7 |
| `no-break-space-on-a-user-defined-tier.cha` | `%xfoo` with a no-break space | E756 line 7 |
| `unsupported-tier-with-content.cha` | `%foo` with content | E605 line 7 |
| `user-defined-tier-with-content-control.cha` | `%xfoo` with content | nothing |
| `com-with-only-a-continuation.cha` | `%com` with a continuation line and nothing on it | E756 line 7 |
| `empty-flow-tier.cha` | `%flo` empty: E756, and no E305 for a terminator it cannot hold | E756 line 7 |
| `whitespace-only-flow-tier.cha` | `%flo` holding only spaces | E756 line 7 |
