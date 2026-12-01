# E202: Missing form type

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E202/README.md)

E202 named a special form marker `@` with no form letter after it. Such a word does not read as a word: a bare `@` is unparsable content (E316), and a letter that is not a form type is an invalid form marker (E203). A form suffix inside a scoped, phonological or sign group is legal.

## The rule

- No transcript reports E202; a bare `@` is E316 and an unknown form letter is E203.

## Why

A word ending in `@` gives no form, so the reader cannot tell what kind of form it is. CLAN CHECK rejects the same files (its errors 20, 36, 65, 72 and 147).

CHAT manual:
[Special Form Markers](https://talkbank.org/0info/manuals/CHAT.html#Special_Form_Markers).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-form-marker-with-no-form.cha` | `hello@`: a form marker with no form | E316 line 6 |
| `an-unknown-form-letter.cha` | `dog@j`: a letter that is not a form type | E203 line 6 |
| `a-doubled-is-one-defect-named-by-e203.cha` | A doubled `@` is one defect, named by E203 | E203 line 6 |
| `the-same-dangling-marker-on-another-word-re-filed-from-e243.cha` | The same dangling marker on another word | E316 line 8 |
| `valid-form-suffix-inside-a-scoped-group-after-multibyte-text.cha` | A form suffix inside a scoped group after multibyte text | nothing |
| `missing-form-suffix-inside-a-scoped-group-after-multibyte-te.cha` | A form marker with no form inside a scoped group after multibyte text | E316 line 6 |
| `valid-form-suffix-in-a-phonology-group.cha` | A form suffix in a phonological group | nothing |
| `missing-form-suffix-in-a-phonology-group.cha` | A form marker with no form in a phonological group | E316 line 6 |
| `valid-form-suffix-in-a-sign-group.cha` | A form suffix in a sign group | nothing |
| `missing-form-suffix-in-a-sign-group.cha` | A form marker with no form in a sign group | E316 line 6 |
| `an-extra-question-delimiter-does-not-imply-a-missing-form-su.cha` | An extra question delimiter is not a missing form suffix | E316 line 6 |
| `an-extra-exclamation-delimiter-does-not-imply-a-missing-form.cha` | An extra exclamation delimiter is not a missing form suffix | E316 line 6 |
| `a-question-delimiter-inside-a-retraced-scope-is-not-a-form-m.cha` | A question delimiter inside a retraced scope is not a form marker | E316 line 6 |
