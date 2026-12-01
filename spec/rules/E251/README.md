# E251: Empty word content text

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E251/README.md)

E251 reports an empty text, phonetic or shortening segment in a word. Both parsers build word segments only from nonempty text, so no CHAT input reaches it; it fires for a model built from JSON with an empty segment.

## The rule

- Every segment of a word holds text.

## Why

An empty segment says nothing that a reader could pronounce or analyse. The rule is reached only through JSON input, so it is tested there, not by a transcript example.

## Examples

No CHAT input reaches this code, so the table is empty.

| File | What it shows | Must report |
| --- | --- | --- |
