# E503: Missing @UTF8

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E503/README.md)

A CHAT file opens with `@UTF8`, declaring that its text is UTF-8. Chatter
reports E503 when that line is missing. The rest of the file is still read,
and nothing else is reported missing because of it.

## The rule

- The first line of every CHAT file is `@UTF8`, followed by `@Begin`.
- A missing `@UTF8` is reported once, at the end of the file, where the
  missing-header reports are placed.

## Why

The declaration tells every program reading the file how its characters
are encoded; without it, a reader has to guess, and a wrong guess silently
corrupts every non-ASCII character. This is Chatter's decision, and CLAN
CHECK reports the same mistake as its error 69 ("The UTF8 header is
missing.").

CHAT manual:
[UTF8 Header](https://talkbank.org/0info/manuals/CHAT.html#UTF8_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `no-utf8-header.cha` | A transcript beginning with `@Begin` | E503 end of file |
| `utf8-header-present.cha` | The same transcript with `@UTF8` first | nothing |
