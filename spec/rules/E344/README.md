# E344: Quotation precedes with no quotation before it

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E344/README.md)

The terminator `+".` says the quotation came before. Chatter reports E344 when the same speaker has no earlier `+"` utterance that is still waiting for its attribution: none at all, or only ones an earlier `+".` already attributed. Turns in between, the same speaker's or another's, do not sever the connection. A quoted line (`+"`) needs no attribution at all: a bare quoted line is legal.

It is an opt-in check: Chatter runs it under `chatter validate --strict-linkers` (registry profile `strict_linkers`), and the examples here are judged under that profile. It is off by default because many existing corpora do not follow the convention.

## The rule

- Before `+".`, the same speaker has a `+"` utterance that no earlier `+".` has attributed.

## Why

A terminator pointing back to a quotation that is not there misattributes the speech. CLAN CHECK does not check these sequences and accepts the files; Chatter, when asked, is stricter, by the maintainer's ruling of 2026-12-02 (a form CHECK or common sense calls illegal is illegal in Chatter). The same ruling accepts the forms CHECK accepts and the manual allows: an aside between a quotation and its attribution (the manual shows only the adjacent case and forbids nothing), and a bare quoted line with no `+"/.` before it and no `+".` after it (the manual's Quoted Line section), which was E346 until that ruling retired it.

CHAT manual:
[Utterance Linkers](https://talkbank.org/0info/manuals/CHAT.html#Utterance_Linkers).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-terminator-with-no-preceding-utterance-by-the-same-speaker.cha` | A `+".` terminator with no earlier `+"` utterance by the same speaker | E344 line 7 |
| `the-quoted-utterance-precedes-the-terminator.cha` | The quoted utterance precedes the terminator | nothing |
| `another-speaker-does-not-sever-the-preceding-quotation.cha` | Another speaker does not sever the preceding quotation | nothing |
| `ordinary-same-speaker-speech-does-not-sever-the-preceding-quotation.cha` | An aside by the same speaker between a quotation and its `+".` | nothing |
| `a-bare-quoted-line-is-legal.cha` | A `+"` utterance with no `+"/.` before it and no `+".` after it | nothing |
| `a-bare-quoted-line-beside-another-speakers-quotation.cha` | A bare quoted line by one speaker beside another speaker's attributed quotation | nothing |
| `a-ca-quotation-precedes-chain-amid-unterminated-speech.cha` | A CA quotation-precedes chain amid unterminated speech | nothing |
| `bare-ca-quoted-lines-with-no-terminators.cha` | Bare CA quoted lines with no terminators and no attribution | nothing |
