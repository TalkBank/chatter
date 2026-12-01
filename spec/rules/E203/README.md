# E203: More than one form marker

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E203/README.md)

A special form marker (`@b`, `@c`, `@o`, `@u` and the others) follows a word and says what kind of form it is. Chatter reports E203 at a word that carries more than one, before a part of speech, after a syllable pause or lengthening, or on a phonetic form. A form marker placed inside a shortening, as in `c(a@b)t`, is not a word suffix at all and is unparsable content (E316).

## The rule

- A word carries at most one form marker, and it follows the complete word.

## Why

Ruled by the maintainer on 2026-08-27: multiple suffixes might make logical sense, but they are computationally messy, so they are disallowed. CLAN CHECK accepts two form markers, so Chatter is stricter there; both reject a marker inside a shortening (CHECK errors 97 and 147).

CHAT manual:
[Special Form Markers](https://talkbank.org/0info/manuals/CHAT.html#Special_Form_Markers), [Noncompletion](https://talkbank.org/0info/manuals/CHAT.html#Noncompletion_Code).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `two-form-markers-on-one-word.cha` | Two form markers on one word | E203 line 6 |
| `a-form-marker-before-a-language-suffix.cha` | A form marker and a language marker as two `@` suffixes | E203 line 6 |
| `a-form-marker-cannot-be-embedded-inside-a-shortening.cha` | A form marker cannot be embedded inside a shortening | E316 line 6 |
| `removing-the-embedded-marker-leaves-a-legal-shortening.cha` | Removing the embedded marker leaves a legal shortening | nothing |
| `moving-the-form-marker-to-the-word-suffix-is-legal.cha` | Moving the form marker to the word suffix is legal | nothing |
| `two-form-markers-embedded-inside-one-shortening.cha` | Two form markers embedded inside one shortening | E316 line 6 |
| `embedded-form-marker-combined-with-a-valid-outer-suffix.cha` | An embedded form marker combined with a valid outer suffix | E316 line 6 |
| `a-second-form-marker-before-a-part-of-speech.cha` | A second form marker before a part of speech | E203 line 7 |
| `one-form-marker-before-a-part-of-speech.cha` | One form marker before a part of speech | nothing |
| `a-second-form-marker-after-a-syllable-pause.cha` | A second form marker after a syllable pause | E203 line 7 |
| `one-form-marker-after-a-syllable-pause.cha` | One form marker after a syllable pause | nothing |
| `a-second-form-marker-after-lengthening.cha` | A second form marker after lengthening | E203 line 7 |
| `one-form-marker-after-lengthening.cha` | One form marker after lengthening | nothing |
| `a-second-form-marker-on-a-phonetic-form.cha` | A second form marker on a phonetic form | E203 line 7 |
| `one-form-marker-on-a-phonetic-form.cha` | One form marker on a phonetic form | nothing |
| `an-undeclared-form-marker-on-a-wor-word.cha` | `he@llo` on `%wor`: a `%wor` word is a word, and `@llo` is no form marker (Tree-sitter accepted it) | E203 line 7; E316 line 7 |
