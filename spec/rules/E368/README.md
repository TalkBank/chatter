# E368: Nonvocal end without a begin

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E368/README.md)

A nonvocal `&}n=LABEL` ends a stretch that an earlier `&{n=LABEL` with the same label began. Chatter reports E368 at an end with no same-label begin open before it.

## The rule

- Every `&}n=LABEL` closes an `&{n=LABEL` with the same label opened earlier in the file.

## Why

The CHAT manual defines the nonvocal pair as a begin and an end with the same label; an end with nothing open marks nothing. CLAN CHECK accepts these files; Chatter is stricter.

CHAT manual:
[Local Events](https://talkbank.org/0info/manuals/CHAT.html#Local_Event), whose Long Events section defines the pairs.

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-nonvocal-end-with-no-begin.cha` | A nonvocal end with no begin | E368 line 6 |
| `an-end-that-closes-an-earlier-begin.cha` | An end that closes an earlier begin | nothing |
