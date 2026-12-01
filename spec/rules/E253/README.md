# E253: Word with no content

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E253/README.md)

Chatter reports E253 for a main tier whose items are only authored separators, which supply no word content. A blank main tier is rejected while parsing instead, as a missing element (E342).

## The rule

- A main tier holds at least one word.

## Why

Separators mark breaks between words, so a tier of separators alone holds no speech. CLAN CHECK rejects the same files (its errors 48, 70 and 123) and accepts the control.

CHAT manual:
[Separators](https://talkbank.org/0info/manuals/CHAT.html#Separators).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-main-tier-containing-a-word-is-not-empty.cha` | A main tier containing a word is not empty | nothing |
| `authored-punctuation-alone-supplies-no-word-content.cha` | Authored punctuation alone supplies no word content | E306 line 6; E253 line 6; E259 line 6 |
| `spaces-and-a-terminator-alone.cha` | A main tier of spaces and a terminator: no word, a missing element | E342 line 6 |
