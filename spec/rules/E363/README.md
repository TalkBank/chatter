# E363: Postcode without content

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E363/README.md)

A postcode `[+ code]` after the terminator codes the whole utterance. Chatter reports E363 at a postcode with no code inside, only nothing or spaces; the padding around a code is trimmed and is not an error.

## The rule

- A postcode holds a code.

## Why

The CHAT manual defines a postcode as a code in brackets after the terminator; an empty one codes nothing and is a leftover. Chatter does not judge which codes are meaningful, only that one is present. CLAN CHECK rejects the same files (its error 11).

CHAT manual:
[Precodes and Postcodes](https://talkbank.org/0info/manuals/CHAT.html#Precodes_and_Postcodes).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-postcode-of-one-space.cha` | A postcode holding one space | E363 line 6; E363 line 6 |
| `a-postcode-of-spaces-only.cha` | A postcode of spaces only | E363 line 6; E363 line 6 |
| `a-postcode-with-content.cha` | A postcode with content | nothing |
| `padding-inside-a-postcode-is-trimmed.cha` | Padding inside a postcode is trimmed | nothing |
| `a-postcode-broken-by-a-line-break.cha` | A postcode `[+ thir` broken by a line break with no continuation tab, so `d]` is a line of its own | E363 line 6; E326 line 7; E342 line 6; E363 line 6 |
