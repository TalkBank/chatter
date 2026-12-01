# E359: Long feature end without a begin

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E359/README.md)

A long feature `&}l=LABEL` ends a stretch that an earlier `&{l=LABEL` with the same label began. Chatter reports E359 at an end with no same-label begin open before it.

## The rule

- Every `&}l=LABEL` closes an `&{l=LABEL` with the same label opened earlier in the file.

## Why

The CHAT manual defines the long event as a begin and an end with the same label; an end with nothing open, or with a different label, marks no event. CLAN CHECK accepts these files; Chatter is stricter.

CHAT manual:
[Local Events](https://talkbank.org/0info/manuals/CHAT.html#Local_Event), whose Long Events section defines the pairs.

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-long-feature-end-with-no-begin.cha` | A long feature end with no begin | E359 line 6 |
| `an-end-that-closes-an-earlier-begin.cha` | An end that closes an earlier begin | nothing |
