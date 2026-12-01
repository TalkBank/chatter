# W110: Media filename differs from the file name only in letter case

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/W110/README.md)

The `@Media` filename and the transcript's own file name can be the same name except for letter case, for example `Session.cha` declaring `@Media: session, audio`. Chatter warns with W110, naming both spellings. Case folding is ASCII only; two names that differ in another way, including the case of a non-ASCII letter, are a real mismatch (E531).

Each example here is validated under the transcript name given in `transcript-names.toml`, since names that differ only in case cannot share a directory on a case-insensitive volume.

## The rule

- The `@Media` filename and the file name are spelled the same, letter case included.

## Why

A recording is looked up by the name `@Media` gives. A name that differs only in case is found on a case-insensitive file system (macOS by default) and not on a case-sensitive one, so the same transcript finds its media on one host and loses it on another. CLAN CHECK compares the names without regard to case (its error 157) and accepts these files; W110 is a warning (kind Style). `chatter fix` has no automatic repair, because which spelling the recording uses is not visible to it.

CHAT manual:
[Media Header](https://talkbank.org/0info/manuals/CHAT.html#Media_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `media-lowercase-file-capitalized.cha` | `@Media: session` in `Session.cha` | W110 line 6 |
| `media-capitalized-file-lowercase.cha` | `@Media: Interview` in `interview.cha` | W110 line 6 |
| `identical-spellings-control.cha` | Identical spellings | nothing |
| `a-different-name-is-a-mismatch.cha` | A genuinely different name | E531 line 6 |
| `non-ascii-case-is-a-different-name.cha` | `cafÉ` and `café` differ in the case of a non-ASCII letter | E531 line 6 |
