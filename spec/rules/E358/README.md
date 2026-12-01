# E358: Long feature never closed

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E358/README.md)

A long feature `&{l=LABEL` begins a stretch of the recording that a later `&}l=LABEL` with the same label ends, in the same utterance or a later one. Chatter reports E358 at a begin still open at the end of the file.

## The rule

- Every `&{l=LABEL` is closed by an `&}l=LABEL` with the same label later in the file. An end marker for a nonvocal scope cannot close a long feature.

## Why

The CHAT manual defines the long event as a begin and an end with the same label, which may span utterances; a begin never closed leaves the event's extent unknown. CLAN CHECK accepts these files; Chatter is stricter.

CHAT manual:
[Local Events](https://talkbank.org/0info/manuals/CHAT.html#Local_Event), whose Long Events section defines the pairs.

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-long-feature-begin-never-closed.cha` | A long feature begun and never closed | E358 line 6 |
| `a-label-does-not-cross-scope-families.cha` | A long-feature opening and a nonvocal closing have the same label but cannot pair | E358 line 6; E368 line 7 |
| `a-long-feature-closed-in-a-later-utterance.cha` | A long feature closed in a later utterance | nothing |
