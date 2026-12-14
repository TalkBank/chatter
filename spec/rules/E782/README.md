# E782: Item after the utterance's ending

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E782/README.md)

A main tier ends with its terminator, then any postcodes, then at most one media bullet. Chatter reports E782 at anything written after that: content or an annotation after the terminator (`hello . there`), a second terminator, a bullet between the terminator and a postcode, or a second bullet.

## The rule

- The ending is, in order: one terminator, its postcodes, one bullet; nothing follows it.

## Why

The terminator marks where the utterance ends; material after it belongs to no utterance, and postcodes and the bullet describe the utterance as a whole. This is Chatter's decision, and CLAN CHECK rejects the same files (its errors 36, 72, 73, 108, 112 and 149 among them, depending on what follows the ending).

CHAT manual:
[Terminators](https://talkbank.org/0info/manuals/CHAT.html#Terminators), [Postcodes](https://talkbank.org/0info/manuals/CHAT.html#Precodes_and_Postcodes).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-bullet-cannot-stand-between-terminator-and-postcode.cha` | A media bullet cannot stand between the terminator and a postcode | E782 line 7 |
| `a-second-terminator-cannot-follow-content.cha` | A second terminator cannot follow content | E782 line 6 |
| `a-word-after-the-final-terminator.cha` | A word after the final terminator | E782 line 18 |
| `content-cannot-follow-a-postcode.cha` | Content cannot follow a postcode | E782 line 6 |
| `the-ending-is-terminator-then-postcode-then-bullet.cha` | `hello . [+ bch]` and a media bullet: terminator, postcode, bullet, in order | nothing |
| `an-annotation-after-the-terminator.cha` | `hello . [?]`: an annotation after the terminator | E782 line 6 |
| `a-replacement-after-the-terminator.cha` | `hello . [: hi]`: a replacement after the terminator | E782 line 6 |
| `a-pause-after-the-terminator.cha` | `hello . (.)`: a pause after the terminator | E782 line 6 |
| `a-second-bullet-after-the-ending.cha` | `hello .` with two media bullets after it | E782 line 7 |
| `a-continuation-holding-only-quotation-linkers.cha` | A continuation line holding only quotation terminators and commas | E207 line 6; E782 line 7; E316 line 7 |
