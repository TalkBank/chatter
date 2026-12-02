# E725: %modsyl count differs from %mod

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E725/README.md)

`%modsyl` syllabifies each word of `%mod`, one item per `%mod` word. Chatter reports E725 on `%modsyl` when the counts differ. When it is `%mod` that lost a word, `%mod` is also short of the utterance (E733).

## The rule

- `%modsyl` has one item per `%mod` word.

## Why

Syllabification is aligned with the model pronunciation word by word; a count mismatch misaligns it. By the maintainer's standing ruling, Chatter validates the Phon tiers natively by the Phon specification. CLAN CHECK accepts these files; Chatter is stricter.

CHAT manual:
[Model Phonology](https://talkbank.org/0info/manuals/CHAT.html#Model_Phonology).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `modsyl-missing-a-word.cha` | Two `%mod` words, one `%modsyl` item | E725 line 9 |
| `modsyl-with-an-extra-word.cha` | One `%mod` word, two `%modsyl` items | E725 line 9; E733 line 7 |
| `modsyl-for-every-word.cha` | One `%modsyl` item per `%mod` word | nothing |
