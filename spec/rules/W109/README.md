# W109: Media filename not in canonical Unicode form

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/W109/README.md)

The `@Media` filename and the transcript's own file name can be the same name under Unicode canonical equivalence (their NFC forms match) while one or both are spelled in a decomposed form, a base letter plus a combining mark instead of the single precomposed character. Chatter warns with W109, naming which side is not NFC. When the NFC forms differ it is a real mismatch (E531). An unrelated fault elsewhere in the file does not change W109, and a malformed `@Media` line carries no filename to judge.

Each example here is validated under the transcript name given in `transcript-names.toml`, since a decomposed name cannot be a tracked file name.

## The rule

- The `@Media` filename and the file name are both in NFC.
- `chatter fix --code W109 --apply <file>` rewrites only the `@Media` token to NFC; a file name that needs it is renamed separately.

## Why

TalkBank names are UTF-8 NFC, so the same name has one byte spelling across the corpus; a decomposed spelling usually comes from an editor or file system that defaults to NFD. W109 is registered as a warning (kind Style): the names are canonically equal and name the same media. CLAN CHECK compares the bytes and rejects a mismatch of normalization (its error 157); those are recorded divergences, and whether a normalization mismatch should be an error is open for review (a ruling of 2026-11-25).

CHAT manual:
[Media Header](https://talkbank.org/0info/manuals/CHAT.html#Media_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `decomposed-transcript-name.cha` | The transcript name decomposed, the `@Media` name precomposed | W109 line 6 |
| `decomposed-media-name.cha` | The `@Media` name decomposed, the transcript name precomposed | W109 line 6 |
| `both-decomposed-in-different-orders.cha` | Both decomposed, with their combining marks in different orders | W109 line 6 |
| `both-precomposed-control.cha` | Both precomposed | nothing |
| `both-decomposed-identically.cha` | Both decomposed, identically | W109 line 6 |
| `case-and-normalization-differ.cha` | The media name is decomposed and its first letter is uppercase | W109 line 6; W110 line 6 |
| `a-different-name-is-a-mismatch.cha` | A genuinely different name | E531 line 6 |
| `precomposed-names-with-unrelated-recovery.cha` | Precomposed names beside an unrelated unparsable word | E316 line 7 |
| `decomposed-media-with-unrelated-recovery.cha` | A decomposed `@Media` name beside an unrelated unparsable word | E316 line 7; W109 line 6 |
| `precomposed-name-in-a-malformed-media-header.cha` | A precomposed name in a `@Media` line with a stray comma | E316 line 6; E525 line 6 |
| `decomposed-name-in-a-malformed-media-header.cha` | A decomposed name in a `@Media` line with a stray comma | E316 line 6; E525 line 6 |
