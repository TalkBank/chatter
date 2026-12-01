# E600: Header fragment not parsed

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E600/README.md)

The fragment API parses one header line given on its own by a library caller. Chatter reports E600 when that line is not exactly one complete header. A whole file never reaches this code: an unparsable header line in a file is reported by the file's own rules. So the example table is empty.

## The rule

- A header fragment is exactly one complete header line.

## Why

A fragment that is not one header cannot be lowered to the model, and the caller must be told rather than handed a fabricated header. The note that a tier's alignment was not checked, which shared this code until 2026-11-25, is now W600.

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
