# The comment tier

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/notation/comment-tier/README.md)

`%com` holds a comment on the utterance, in the transcriber's own words.
It is free text: Chatter keeps it exactly as written and reads none of its
characters as CHAT notation, so quotation marks, angle brackets,
parentheses, asterisks, IPA and CA symbols may all appear. A long comment
may carry on on continuation lines that start with a tab.

CHAT manual:
[Comment Tier](https://talkbank.org/0info/manuals/CHAT.html#Comment_Tier).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `odd-characters.cha` | Comments holding quotes, `<5>`, `(happen)`, `!!`, `***`, `#{this}`, IPA and CA symbols | nothing |
| `dollar-sign.cha` | A comment holding `$` after other characters, as in `5$` and `@^$` (CLAN CHECK rejects it; see `spec/check-divergences.toml`) | nothing |
| `continuation-line.cha` | A comment carried on by a continuation line that starts with a tab and a space | nothing |
| `a-comment-begun-on-a-continuation-line.cha` | A `%com` whose text starts on a continuation line (CLAN CHECK rejects it; see `spec/check-divergences.toml`) | nothing |
