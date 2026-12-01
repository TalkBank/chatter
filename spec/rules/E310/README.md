# E310: Parse failure (reserved)

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E310/README.md)

E310 is reserved for a parse that produces no tree at all, with no more specific code to report. No CHAT input is known to cause it: a file with headers and no utterances parses.

## The rule

- None: a file of headers only is valid.

## Why

A transcript may hold no utterances yet. CLAN CHECK accepts this file, as Chatter does.

CHAT manual:
[Headers](https://talkbank.org/0info/manuals/CHAT.html#Headers).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `headers-only-control.cha` | Headers and no utterances | nothing |
