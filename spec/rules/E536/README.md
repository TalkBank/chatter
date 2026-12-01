# E536: Unsupported @Media status

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E536/README.md)

After its type, `@Media` may give a status: `missing`, `unlinked` or
`notrans`. Chatter reports E536 for any other status. The status is
optional.

## The rule

- A third `@Media` field, when present, is `missing`, `unlinked` or
  `notrans`.

## Why

The status tells tools whether the recording exists and whether the
transcript is aligned to it, which decides what they may do with the
file. An unknown status leaves that unknown. This is Chatter's decision,
and CLAN CHECK rejects the same header (its error 113).

CHAT manual:
[Media Header](https://talkbank.org/0info/manuals/CHAT.html#Media_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `unsupported-media-status.cha` | `@Media` with status `badstatus` | E536 line 6 |
| `no-media-status.cha` | `@Media` with no status | nothing |
