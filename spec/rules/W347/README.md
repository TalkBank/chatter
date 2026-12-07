# W347: Unresolved unindexed overlap opening

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/W347/README.md)

A CA overlap opening without an index (`⌈`, `⌊`) is paired by Chatter's overlap relation with an opening of the other side from another speaker within reach (30 utterances). Chatter reports W347, a warning, at an unindexed opening the relation leaves unresolved: no partner, a repeated floor mark, only the same speaker in reach, the partner out of reach, or a bottom that could answer more than one top. The message names which. `@Options: CA` does not change the rule.

## The rule

- An unindexed overlap opening that the relation cannot pair is reported, as a warning that leaves the file valid.
- The diagnostic search can name an out-of-reach partner up to 60 utterances away. A marker beyond that window supplies no partner evidence.

## Why

Without an index the transcript asserts no particular pairing: the pairing is Chatter's inference, made within a bounded reach, so an opening the inference cannot settle is not a fault in the file. The warning still points at a likely transcription slip, and the fix it names (an overlap index, `⌈2` with `⌊2`) is how a transcript asserts a pairing; once indexed, an unpaired opening is the error E347. W347 is therefore registered as unmodeled, not as an invalidity (ruling of 2026-11-25). CLAN CHECK accepts all of these files. A pairing proposed only by a preference ("every top gets its first answer before any gets a second") is not reported: `chatter inspect overlaps` lists it.

CHAT manual:
[CA Overlaps](https://talkbank.org/0info/manuals/CHAT.html#CA_Overlaps).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-top-with-no-answer.cha` | No bottom overlap follows: the top has no partner | W347 line 7 |
| `a-bottom-with-no-top.cha` | No top overlap precedes: the bottom has no partner | W347 line 8 |
| `one-onset-answered-once.cha` | One top, one bottom from another speaker in the next utterance | nothing |
| `unindexed-openings-30-utterances-apart.cha` | The openings pair at the limit of unindexed reach | nothing |
| `unindexed-openings-31-utterances-apart.cha` | The openings are beyond pairing reach and each identifies a distant partner | W347 line 7; W347 line 38 |
| `unindexed-openings-61-utterances-apart.cha` | The openings are beyond the diagnostic search window | W347 line 7; W347 line 68 |
| `one-onset-answered-by-two-speakers.cha` | A third speaker answering the same top | nothing |
| `a-second-floor-mark-for-one-onset.cha` | A second bottom from the same speaker for one top: it repeats | W347 line 9 |
| `a-repeated-onset-only-overlap-turn.cha` | An onset-only bottom turn written twice by the same speaker | W347 line 9 |
| `an-overlap-onset-with-no-answering-turn.cha` | Several overlaps, one of whose answering turns was removed | W347 line 16; W347 line 17; W347 line 18 |
| `a-speaker-answering-their-own-top.cha` | A bottom answering only the same speaker's top: both openings unresolved | W347 line 6; W347 line 7 |
| `an-ordinary-same-speaker-continuation-is-not-an-answer.cha` | The speaker continues without a bottom mark and another speaker answers | nothing |
| `a-top-behind-the-answering-speaker-s-own-earlier-turn.cha` | A bottom that cannot reach back past its speaker's own unmarked turn | W347 line 7; W347 line 10 |
| `a-near-top-after-the-answering-speakers-earlier-turn.cha` | The bottom pairs with the newer top. Its speaker's earlier turn cuts off the search before the older top. | W347 line 7 |
| `unindexed-top-beside-an-answered-numbered-top.cha` | The numbered bottom answers the numbered top. The adjacent unnumbered top remains without a partner. | W347 line 7 |
| `same-speaker-unindexed-openings-beyond-reach.cha` | A distant mark from the same speaker supplies neither a pairing nor evidence of a distant partner | W347 line 7; W347 line 38 |
| `a-bottom-between-two-turns-with-open-tops.cha` | One bottom that could answer either of two tops | W347 line 8; W347 line 9; W347 line 10 |
| `indices-settle-the-ambiguous-bottom.cha` | The previous file with the bottom indexed to one top; the other indexed top is then the error E347 | E347 line 8 |
| `without-the-ca-option-the-rule-is-the-same.cha` | A top with no answer and no `@Options` header | W347 line 7 |
| `an-answered-top-beside-a-same-speaker-bottom.cha` | A top answered by another speaker, and the same speaker's own bottom left unresolved | W347 line 8 |
| `skip-answered-top.cha` | A further speaker's bottom is proposed for the open top after an answered top in the same turn | nothing |
| `only-turn-with-an-open-top.cha` | Two source turns are in reach and only one still has an open top | nothing |
| `further-answer-to-nearest-turn.cha` | Both candidate turns have answers and a third speaker's answer is proposed for the nearest turn | nothing |
| `opening-supersedes-an-onset.cha` | A new opening leaves the earlier region onset-only while both openings have answers | nothing |
