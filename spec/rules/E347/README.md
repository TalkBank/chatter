# E347: Indexed overlap with no partner

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E347/README.md)

A CA overlap opening with an index (`⌈2`, `⌊2`) asserts that it pairs with an opening of the same index from another speaker. A numbered top stays available until a later turn opens a top with the same index. Chatter reports E347 at an indexed opening that the file's overlap relation leaves unresolved: no partner during that use of the index, a repeated bottom, an opening by the same speaker, or a top whose bottom went to a sibling of the same index.

## The rule

- A numbered bottom can answer the live numbered top from another speaker regardless of distance. A later source turn that reuses the number retires the previous turn.

## Why

The index is a claim that two stretches of speech overlap; when the text shows no partner the claim is false. An unindexed orphan is a warning (W347), not this error. CLAN CHECK accepts these files; Chatter is stricter.

CHAT manual:
[CA Overlaps](https://talkbank.org/0info/manuals/CHAT.html#CA_Overlaps), [Top Begin Overlap](https://talkbank.org/0info/manuals/CHAT.html#TopBeginOverlap_Delimiter).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `an-indexed-top-overlap-with-no-bottom.cha` | An indexed top overlap with no bottom | E347 line 7 |
| `matching-indexed-speakers.cha` | Matching indexed speakers | nothing |
| `removing-the-top-leaves-an-indexed-bottom-orphan.cha` | Removing the top leaves an indexed bottom orphan | E347 line 8 |
| `changing-the-bottom-index-leaves-two-indexed-orphans.cha` | Changing the bottom index leaves two indexed orphans | E347 line 7; E347 line 8 |
| `one-indexed-top-can-match-two-different-respondents.cha` | One indexed top can match two different respondents | nothing |
| `repeated-same-index-regions-retain-both-matches.cha` | Repeated same-index regions retain both matches | nothing |
| `removing-one-repeated-response-leaves-one-indexed-top-orphan.cha` | Removing one repeated response leaves one indexed top orphan | E347 line 7 |
| `repeated-regions-retain-independent-multi-party-responses.cha` | Repeated regions retain independent multi-party responses | nothing |
| `indexed-openings-30-utterances-apart.cha` | A numbered opening stays available for its answer | nothing |
| `indexed-openings-31-utterances-apart.cha` | A numbered opening can be answered beyond the unnumbered reach | nothing |
| `reused-index-blocks-earlier-speaker.cha` | Reuse retains the first turn's same-speaker evidence. The second turn refuses its own bottom and a repeated answer | E347 line 8; E347 line 9; E347 line 11; E347 line 13 |
