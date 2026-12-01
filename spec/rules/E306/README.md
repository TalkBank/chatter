# E306: Utterance with no content

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E306/README.md)

A main tier holds something before its terminator: a word, `0`, an event. Chatter reports E306 on an utterance with nothing but a terminator, or only a comma; the main parser reports a terminator alone as a missing element (E342). Dependent tiers do not supply the missing content.

## The rule

- A main tier has content before its terminator.

## Why

An utterance of nothing is no utterance. This is Chatter's decision, and CLAN CHECK rejects the same files (its error 70).

CHAT manual:
[The Main Line](https://talkbank.org/0info/manuals/CHAT.html#The_Main_Line).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-comma-alone-does-not-supply-utterance-content.cha` | A comma alone does not supply utterance content | E306 line 7; E253 line 7; E259 line 7 |
| `dependent-text-does-not-supply-missing-main-tier-content.cha` | Dependent text does not supply missing main-tier content | E306 line 7; E253 line 7; E259 line 7 |
| `lexical-content-before-the-terminator-is-legal.cha` | Lexical content before the terminator is legal | nothing |
| `lexical-control-with-an-ordinary-dependent-tier.cha` | Lexical control with an ordinary dependent tier | nothing |
| `nothing-after-the-colon.cha` | A speaker prefix with nothing after the colon, not even the tab | E316 line 6 |
| `terminator-alone.cha` | `*CHI:\t.`: a terminator and nothing else | E342 line 6 |
