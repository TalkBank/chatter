# E364: Malformed word content

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E364/README.md)

E364 named a word whose parts do not fit together. The case it showed, a language marker `@s:` followed by `+` and no language, is reported by the rules that own it: an unreadable word (E316) and a language shortcut with nothing to resolve to (E249).

## The rule

- No transcript reports E364; each fault is reported by the rule that owns it.

## Why

A named rule tells the transcriber what to fix. CLAN CHECK rejects the same file (its error 120).

CHAT manual:
[Language Switching](https://talkbank.org/0info/manuals/CHAT.html#Language_Switching).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-language-marker-with-no-language.cha` | `hello@s:+`: a language marker with no language | E316 line 6; E249 line 6 |
