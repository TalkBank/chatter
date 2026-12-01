# E256: Curly single quote in a word

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E256/README.md)

Chatter reports E256 at a curly single quotation mark (`’` or `‘`) used as a word character, usually an apostrophe introduced by autocorrect or speech recognition. CHAT words use the ASCII apostrophe `'`. A curly quote that replaces the letter of a shortening is unparsable content (E316).

## The rule

- Words use the ASCII apostrophe, never a curly single quote.

## Why

The curly quote is not a CHAT word character, and a word containing it no longer matches the same word spelled with `'`. CLAN CHECK rejects the same files (its errors 138 and 139) and accepts the control.

CHAT manual:
[The Misuse of Standard Punctuation](https://talkbank.org/0info/manuals/CHAT.html#The_Misuse_of_Standard_Punctuation).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-curly-apostrophe-in-a-word.cha` | A curly apostrophe in a word | E256 line 6 |
| `a-legal-shortening-before-a-character-mutation.cha` | A legal shortening before a character mutation | nothing |
| `replace-the-shortening-letter-with-a-left-curly-single-quote.cha` | Replace the shortening letter with a left curly single quote | E316 line 6 |
| `replace-the-shortening-letter-with-a-right-curly-single-quot.cha` | Replace the shortening letter with a right curly single quote | E316 line 6 |
