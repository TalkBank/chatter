# E367: Nonvocal never closed

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E367/README.md)

A nonvocal `&{n=LABEL` begins a stretch that a later `&}n=LABEL` with the same label ends, in the same utterance or a later one. Chatter reports E367 at a begin still open at the end of the file.

## The rule

- Every `&{n=LABEL` is closed by an `&}n=LABEL` with the same label later in the file.

## Why

The CHAT manual defines the nonvocal pair like the long event, a begin and an end with the same label that may span utterances; a begin never closed leaves its extent unknown. CLAN CHECK accepts these files; Chatter is stricter.

CHAT manual:
[Local Events](https://talkbank.org/0info/manuals/CHAT.html#Local_Event), whose Long Events section defines the pairs.

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-nonvocal-begin-never-closed.cha` | A nonvocal begun and never closed | E367 line 6 |
| `a-nonvocal-closed-in-a-later-utterance.cha` | A nonvocal closed in a later utterance | nothing |
