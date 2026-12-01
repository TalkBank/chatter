# E373: Overlap index out of range

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E373/README.md)

Overlap markers carry an optional index that pairs overlapping speech between speakers. Chatter reports E373 at a CA overlap point (`⌈⌉⌊⌋`) whose index is not 2 to 9, wherever the point sits, each point at its own place. A scoped overlap (`[<]`, `[>]`) may carry 1 to 9; zero or two digits there are not an index at all and are reported as unparsable content (E316). An overlap with no index is legal and carries none.

## The rule

- A CA overlap point's index is 2 to 9.
- A scoped overlap's index is 1 to 9, or absent.

## Why

The index exists to pair one overlap with its partner; a value outside the range pairs nothing. A CA point left unpaired by its bad index is also an unbalanced overlap (E347). CLAN CHECK accepts these files; Chatter is stricter.

CHAT manual:
[CA Overlaps](https://talkbank.org/0info/manuals/CHAT.html#CA_Overlaps), [Overlap Precedes](https://talkbank.org/0info/manuals/CHAT.html#OverlapPrecedes_Scope), [Overlap Follows](https://talkbank.org/0info/manuals/CHAT.html#OverlapFollows_Scope).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `an-overlap-index-of-one.cha` | A CA overlap point with index 1 | E373 line 6; E347 line 6 |
| `a-zero-overlap-index-is-not-an-index.cha` | A scoped overlap with index 0 is not an index | E316 line 7; E316 line 8 |
| `scoped-overlap-indices-include-the-lower-and-upper-boundary.cha` | Scoped overlap indices include the lower and upper boundary | nothing |
| `unindexed-scoped-overlaps-remain-distinct-from-numeric-indic.cha` | Unindexed scoped overlaps remain distinct from numeric indices | nothing |
| `changing-scoped-indices-to-two-digits-is-rejected-before-mod.cha` | Changing scoped indices to two digits is rejected before model admission | E316 line 7; E316 line 8 |
| `ascii-spaces-may-surround-a-valid-scoped-overlap-index.cha` | ASCII spaces may surround a valid scoped overlap index | nothing |
| `paired-standalone-ca-points-each-retain-their-invalid-index.cha` | Paired standalone CA points each retain their invalid index | E373 line 7; E373 line 7; E347 line 7 |
| `paired-grouped-ca-points-each-retain-their-invalid-index.cha` | Paired grouped CA points each retain their invalid index | E373 line 7; E373 line 7; E370 line 7; E347 line 7 |
| `paired-word-internal-ca-points-each-retain-their-invalid-ind.cha` | Paired word-internal CA points each retain their invalid index | E373 line 7; E373 line 7; E347 line 7 |
| `replacement-word-ca-points-retain-their-invalid-indices.cha` | Replacement-word CA points retain their invalid indices | E373 line 7; E373 line 7 |
| `interposed-word-ca-points-retain-their-invalid-indices.cha` | Interposed-word CA points retain their invalid indices | E373 line 7; E373 line 7 |
