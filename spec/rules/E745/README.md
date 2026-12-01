# E745: %phoint tokens do not match the %pho phones

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E745/README.md)

Each `%phoint` group gives the timed elements of the `%pho` word in its position, in order: each phone, a geminate as one element, a pause and the intra-word pause `^`. Marks such as stress, syllable breaks and compound or intonation marks are not timed. Chatter reports E745 on `%phoint` when a group's tokens are not those elements.

## The rule

- Each `%phoint` group's tokens are the timed elements of its `%pho` word.

## Why

Each interval times one element of the transcription; with an element missing, joined or split, the times belong to the wrong phones. This is the Phon tiers specification, which Chatter follows for these tiers (its rule 3.2 and definition D4). CLAN CHECK accepts the malformed files; Chatter is stricter. CHECK rejects the marks control for its timed `^` (its error 11), which the specification makes a timed element; that is a recorded divergence.

Specification:
[Phon CHAT tiers 1.0 (draft) at commit `c9fc8966`](https://github.com/speechmetrics/phon-chat-tiers/blob/c9fc896612fe251e4b147e32e1a8c97904335f83/spec/phon-chat-tiers.md), section 3, rule 3.2.

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `phone-missing-from-phoint.cha` | `k` and `æ` timed, `t` missing | E745 line 9 |
| `marks-and-intra-word-pause-control.cha` | Every kind of mark left out, and `^` timed | nothing |
| `two-phones-in-one-interval.cha` | `ka` as one token | E745 line 9 |
| `geminate-split-in-two.cha` | The geminate `tt` as two tokens | E745 line 9 |
| `ligature-with-diacritic-control.cha` | `t͡sʰ` as one token | nothing |
| `no-break-space-in-the-text.cha` | A no-break space after the phone, inside the token | E745 line 9 |
| `timed-geminate-and-utterance-pause.cha` | A geminate is one timed element, and a standalone pause has its own interval group | nothing |
| `grouped-actual-phones-with-two-word-interval-groups.cha` | Two grouped actual words contribute two interval groups, preserving each group member's phone | nothing |
| `a-timed-wildcard-phone.cha` | A standalone wildcard supplies one timed element | nothing |
