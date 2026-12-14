# E783: Postcode with no terminator before it

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E783/README.md)

A postcode `[+ code]` codes the whole utterance and is written after its terminator. Chatter reports E783 at a postcode with no terminator before it: written before the terminator (`hello [+ bch] .`), or on an utterance with none (`hello [+ bch]`), in a Conversation Analysis transcript too.

## The rule

- A postcode follows the utterance's terminator, CA transcripts included.

## Why

The CHAT manual defines a postcode as following the terminator, and Chatter's model holds the two together as the utterance's ending (maintainer ruling, 2026-12-08: a postcode always needs a terminator before it). CLAN CHECK rejects the same files (its error 75).

CHAT manual:
[Precodes and Postcodes](https://talkbank.org/0info/manuals/CHAT.html#Precodes_and_Postcodes).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `postcode-before-terminator-after-action.cha` | Postcode before terminator after action | E783 line 6 |
| `postcode-before-terminator-after-annotated-group.cha` | Postcode before terminator after annotated group | E783 line 6 |
| `postcode-before-terminator-after-event.cha` | Postcode before terminator after event | E783 line 6 |
| `postcode-before-terminator-after-quotation.cha` | Postcode before terminator after quotation | E783 line 6 |
| `postcode-before-terminator-after-word.cha` | Postcode before terminator after word | E783 line 6 |
| `postcode-follows-the-terminator.cha` | Postcode follows the terminator | nothing |
