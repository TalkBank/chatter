# E209: Word with no spoken content

**Last modified:** 2026-12-01 14:29 EST

A shortening `(text)` marks sounds that were not said. Chatter reports E209 at a word made only of shortenings, with no spoken material left, as in `(the)`: a form or language suffix does not supply spoken material either. In CA mode a single parenthesized word is instead read as a CA omission; two adjacent shortenings, as in `(a)(b)`, are not, in a main-tier word or in replacement text.

## The rule

- A word has spoken material outside its shortenings. For an underscore linkage, check the whole linked expression.
- An omitted word is written `0word`, not as a shortening of the whole word.

## Why

A word that is all shortening records only sounds that were not said, which is an omitted word written the wrong way. CLAN CHECK rejects the plain cases (its error 155) and accepts the CA double shortenings, the suffix cases and the entirely unspoken ordinary linkage. Chatter rejects those forms.

CHAT manual:
[Noncompletion](https://talkbank.org/0info/manuals/CHAT.html#Noncompletion_Code), [Omitted Words](https://talkbank.org/0info/manuals/CHAT.html#Omitted_Words).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `an-entirely-shortened-word.cha` | An entirely shortened word | E209 line 6 |
| `entirely-shortened-untranscribed-spellings-have-no-spoken-co.cha` | Entirely shortened untranscribed spellings have no spoken content | E209 line 6; E209 line 7; E209 line 8 |
| `bare-untranscribed-markers-retain-spoken-content-eligibility.cha` | Bare untranscribed markers retain spoken-content eligibility | nothing |
| `ca-normalizes-parenthesized-marker-spellings-as-omissions.cha` | CA normalizes parenthesized marker spellings as omissions | nothing |
| `single-parenthesized-ca-word.cha` | A single parenthesized CA word | nothing |
| `two-shortenings-do-not-form-a-ca-omission.cha` | Two shortenings do not form a CA omission | E209 line 7 |
| `single-parenthesized-ca-replacement.cha` | A single parenthesized CA replacement | nothing |
| `two-shortenings-in-replacement-text.cha` | Two shortenings in replacement text, reported once | E209 line 7 |
| `a-ca-word-of-two-shortenings.cha` | A CA-delimited word of two shortenings | E209 line 7 |
| `ca-omission-and-shortening-with-structured-tiers.cha` | Under the same CA option, a shortening with spoken material aligns and an omission adds no IPA or sign position | nothing |
| `a-ca-word-of-one-shortening.cha` | A CA-delimited word of one shortening | nothing |
| `unindexed-overlap-and-overlap-2-open-together.cha` | An unindexed overlap and overlap 2 open together | nothing |
| `overlap-2-opening-directly-on-a-word.cha` | Overlap 2 opening directly on a word | nothing |
| `repeated-shortenings-retain-intervening-spoken-segments.cha` | Repeated shortenings retain intervening spoken segments | nothing |
| `terminal-and-initial-shortenings-retain-form-suffixes.cha` | Terminal and initial shortenings retain form suffixes | nothing |
| `language-suffixes-follow-terminal-initial-and-internal-short.cha` | Language suffixes follow terminal, initial and internal shortenings | nothing |
| `replacement-annotations-preserve-spoken-side-shortening-and.cha` | Replacement annotations preserve spoken-side shortening and form | nothing |
| `lengthening-and-shortening-do-not-hide-spoken-segments.cha` | Lengthening and shortening do not hide spoken segments | nothing |
| `a-form-suffix-does-not-supply-spoken-material.cha` | A form suffix does not supply spoken material | E209 line 6 |
| `a-language-suffix-does-not-supply-spoken-material.cha` | A language suffix does not supply spoken material | E209 line 6 |
| `an-entirely-shortened-linkage.cha` | An ordinary linkage whose components are all omitted | E209 line 6 |
