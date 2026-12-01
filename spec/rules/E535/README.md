# E535: Unsupported @Media type

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E535/README.md)

`@Media` names the recording, then its type, `audio` or `video`, then
optionally a status (E536). Chatter reports E535 for any other type. A
`@Media` with no type at all is not a `@Media` line, and is reported as
an unparsable line (E316).

`missing` is a status, never a type: the CHAT manual places it after the
type (`@Media: abe88, audio, missing`), so `@Media: abe88, missing` is an
unsupported type too (a ruling of 2026-11-25, for review; CLAN CHECK
rejects it, its error 114). A header with an unsupported type declares no
linkage, so it is not also reported for missing timing (E544).

## The rule

- The second field of `@Media` is `audio` or `video`.

## Why

The type tells every tool what kind of recording to look for and whether
there is one. An unknown type leaves that unknown. This is Chatter's
decision, and CLAN CHECK rejects the same headers (its errors 113 and
114).

CHAT manual:
[Media Header](https://talkbank.org/0info/manuals/CHAT.html#Media_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `unsupported-media-type.cha` | `@Media` of type `badtype` | E535 line 6 |
| `missing-media-type.cha` | `@Media` with nothing after the comma | E316 line 6 |
| `audio-media-type.cha` | `@Media` of type `audio` | nothing |
| `missing-written-as-the-media-type.cha` | `missing` in the type's place, with no type | E535 line 6 |
