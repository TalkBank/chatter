# E531: @Media names a different file

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E531/README.md)

`@Media` identifies the transcript's recording. For a local recording,
Chatter reports E531 when its name differs from the transcript's name.
A difference only in letter case receives W110 because resolution depends
on the file system. A remote URL identifies its recording directly.

## The rule

- A local `@Media` name matches the transcript's file name without its extension.
- A local difference only in letter case receives W110.
- A remote media URL keeps its own name.

## Why

A tool that plays or aligns a local transcript finds its recording by name.
A different name points at another recording, or at none. CLAN CHECK also
rejects a mismatched local name (error 157) and accepts the case-only
difference and the remote URL.

CHAT manual:
[Media Header](https://talkbank.org/0info/manuals/CHAT.html#Media_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `different-media-name.cha` | `@Media: different` in `different-media-name.cha` | E531 line 6 |
| `other_sample.cha` | `@Media: media_sample` in `other_sample.cha` | E531 line 6 |
| `media-case-differs.cha` | `@Media: MEDIA-CASE-DIFFERS`: the same name in other letter case | W110 line 6 |
| `media_sample.cha` | `@Media: media_sample` in `media_sample.cha` | nothing |
| `remote-media-with-a-different-basename.cha` | An HTTPS recording whose path has a different basename from the transcript | nothing |
