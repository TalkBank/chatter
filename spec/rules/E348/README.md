# E348: Stray overlap end

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E348/README.md)

A CA overlap end (`⌉`, `⌋`) closes a region its own speaker opened. Chatter reports E348 at an end that closes nothing: the speaker has no open region of the end's side, the speaker's open region with the end's index is of the other side (a `⌈` region closed with `⌋`), the speaker's open regions of the end's side carry another index, or a bare end has only numbered candidates. Regions are tracked per speaker across utterances, so a region may close on the speaker's next line.

## The rule

- An overlap end closes an open region of its own speaker and side. Its number must match the opening. A bare end closes a bare opening.
- When a bare end has exactly one numbered candidate on its side, Chatter suggests that number. With multiple candidates, the author must identify the intended opening.

## Why

An end marks where the speaker's simultaneous speech stopped, so it is meaningful only against a region that speaker opened. Unlike an unresolved opening (W347), this does not depend on how far Chatter looks: the speaker's own open regions decide it, so an end that closes nothing is a fault in the file. It is an error (ruling of 2026-11-25; it was a warning before). CLAN CHECK accepts these files; Chatter is stricter. An opening that is never closed is legal: onset-only marking asserts nothing about where the overlap stops.

CHAT manual:
[CA Overlaps](https://talkbank.org/0info/manuals/CHAT.html#CA_Overlaps).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `an-onset-only-overlap-is-legal.cha` | Onset-only marking: an opening with no end | nothing |
| `an-end-with-nothing-open.cha` | A speaker closes a top region they never opened | E348 line 7 |
| `a-region-closed-on-the-speaker-s-next-line.cha` | A top region closed on the same speaker's next line | nothing |
| `another-speaker-s-end-closes-nothing.cha` | The end moved to a speaker with no open top region | E348 line 8 |
| `an-end-of-the-wrong-side.cha` | A top region closed with a floor mark | E348 line 7 |
| `an-end-of-the-wrong-index.cha` | A top region of index 2 closed with an index-3 end | E348 line 7 |
| `a-bare-end-needs-the-opening-index.cha` | Both bare ends need the number from their own opening | E348 line 7; E348 line 8 |
| `a-bare-end-closes-an-unnumbered-opening.cha` | A bare end closes the bare opening while a numbered opening remains live | nothing |
| `a-bare-end-cannot-choose-a-number.cha` | A bare end has two numbered candidates; subsequent numbered ends still close both | E348 line 7 |
