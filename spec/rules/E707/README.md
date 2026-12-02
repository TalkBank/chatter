# E707: %mor or %gra on an utterance without a terminator

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E707/README.md)

`%mor` keeps the utterance's terminator as its last item, and `%gra` gives that item a relation, so the two tiers exist only for an utterance that ends with a terminator. Chatter reports E707 on the first `%mor` or `%gra` tier of an utterance whose main tier has no terminator, whatever that tier holds: a `%mor` that invents a period, one that honestly has no terminator, or a `%gra` on its own. A `%mor` without the terminator its utterance has is E305, and a different terminator is E716.

## The rule

- An utterance that carries `%mor` or `%gra` ends with a terminator.
- So a CA utterance written without a terminator (`@Options: CA`) carries neither tier.

## Why

The CHAT manual's rules for the MOR line say utterance delimiters are preserved on it and should be the same as on the main line. A `%mor` period under a main tier that has none is an invented token, with a `%gra` relation for something the speaker never produced; CLAN CHECK rejects it (its error 140). A `%mor` with no terminator at all leaves the analysis without the utterance's type, which `%mor` and `%gra` are built to carry; CHECK accepts it, because it waives the utterance delimiter on every tier of a CA transcript, and Chatter is stricter: CA transcripts are not given `%mor`. That divergence is recorded in the CHECK parity manifest's stricter-than-CHECK list.

CHAT manual:
[Morphological Tier](https://talkbank.org/0info/manuals/CHAT.html#Morphological_Tier).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `utterance-terminator-missing.cha` | The utterance has no terminator, its `%mor` has one | E305 line 6; E707 line 7 |
| `mor-terminator-missing.cha` | The utterance has a terminator, its `%mor` has none | E305 line 7 |
| `conversation-analysis-morphology-invents-a-terminator.cha` | A CA utterance with no terminator, its `%mor` and `%gra` with a period and its relation | E707 line 8 |
| `conversation-analysis-morphology-invents-a-terminator-after-an-intonation-arrow.cha` | A CA utterance ending in an intonation arrow, its `%mor` and `%gra` with a period | E707 line 8 |
| `conversation-analysis-morphology-alone-invents-a-terminator.cha` | A CA utterance with no terminator, its `%mor` (no `%gra`) with a period | E707 line 8 |
| `conversation-analysis-morphology-without-a-terminator.cha` | A CA utterance with no terminator, its `%mor` and `%gra` without one | E305 line 8; E316 line 8; E707 line 8 |
| `conversation-analysis-morphology-without-a-terminator-after-an-intonation-arrow.cha` | A CA utterance ending in an intonation arrow, its `%mor` and `%gra` without a terminator | E305 line 8; E316 line 8; E707 line 8 |
| `conversation-analysis-morphology-alone-without-a-terminator.cha` | A CA utterance with no terminator, its `%mor` (no `%gra`) without one | E305 line 8; E316 line 8; E707 line 8 |
| `conversation-analysis-grammar-alone.cha` | A CA utterance with no terminator, with `%gra` and no `%mor` | E604 line 7; E707 line 8 |
| `conversation-analysis-morphology-without-its-utterance-terminator.cha` | A CA utterance with a period, its `%mor` without one | E305 line 8; E316 line 8 |
| `conversation-analysis-morphology-for-a-terminated-utterance.cha` | A CA utterance with a period, its `%mor` and `%gra` with the period and its relation | nothing |
| `conversation-analysis-unterminated-utterances-without-morphology.cha` | CA utterances with no terminator and no `%mor` or `%gra` | nothing |
