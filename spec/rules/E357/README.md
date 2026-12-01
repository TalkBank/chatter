# E357: Underline end without a begin

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E357/README.md)

CA transcripts mark underlined (emphasised) speech with a pair of control characters, a begin and an end. Chatter reports E357 at an underline end that closes no open underline in the same utterance.

## The rule

- An underline end closes an underline begun earlier in the same utterance.

## Why

An end with nothing open marks no span; it is a stray character, usually the remains of a deleted begin. CLAN CHECK accepts these files; Chatter is stricter.

CHAT manual:
[CA Subwords](https://talkbank.org/0info/manuals/CHAT.html#CA_Subwords).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `an-underline-end-with-no-begin.cha` | An underline end with no begin in the utterance | E357 line 6 |
| `balanced-word-internal-control.cha` | Balanced word-internal control | nothing |
| `remove-the-opening-word-internal-marker.cha` | Remove the opening word-internal marker | E357 line 6 |
| `unmatched-marker-inside-an-annotated-group.cha` | Unmatched marker inside an annotated group | E357 line 6 |
| `balanced-standalone-markers-inside-an-annotated-group.cha` | Balanced standalone markers inside an annotated group | nothing |
| `delete-the-standalone-opening-marker-inside-the-group.cha` | Delete the standalone opening marker inside the group | E357 line 6 |
| `pitch-and-partial-word-underlining-coexist.cha` | Pitch and partial-word underlining coexist | nothing |
| `delete-only-the-opening-underline-pair.cha` | Delete only the opening underline pair | E357 line 7 |
