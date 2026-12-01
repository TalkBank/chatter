# E001: Internal error

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E001/README.md)

E001 marks an internal invariant failure: a fault in Chatter, not in the transcript. When it appears the run failed, and neither a valid nor an invalid verdict follows. Preserve the input and report the failure; do not change the transcript to work around it.

## The rule

- No CHAT input reports E001; it is never a judgment of a transcript.

## Why

An internal failure says nothing about the transcript, so no example can show one.

## Examples

No CHAT input reaches this code, so the table is empty.

| File | What it shows | Must report |
| --- | --- | --- |
