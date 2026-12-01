# E356: Underline begin without an end

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E356/README.md)

CA transcripts mark underlined (emphasised) speech with a pair of control characters, a begin and an end. Chatter reports E356 at an underline begin that has no end after it in the same utterance.

## The rule

- An underline begin is closed by an underline end later in the same utterance, inside a word, between words or inside annotated and replacement text.

## Why

Underlining is a span: a begin with no end leaves the extent of the emphasis unknown, so nothing that reads the transcript can tell which speech it covers. CLAN CHECK accepts these files; Chatter is stricter.

CHAT manual:
[CA Subwords](https://talkbank.org/0info/manuals/CHAT.html#CA_Subwords).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `an-underline-begin-with-no-end.cha` | An underline begin with no end in the utterance | E356 line 6 |
| `balanced-word-internal-control.cha` | Balanced word-internal control | nothing |
| `remove-the-closing-word-internal-marker.cha` | Remove the closing word-internal marker | E356 line 6 |
| `unmatched-marker-inside-an-annotated-group.cha` | Unmatched marker inside an annotated group | E356 line 6 |
| `balanced-standalone-markers-inside-an-annotated-group.cha` | Balanced standalone markers inside an annotated group | nothing |
| `delete-the-standalone-closing-marker-inside-the-group.cha` | Delete the standalone closing marker inside the group | E356 line 6 |
| `balanced-underline-inside-nested-replacement-text.cha` | Balanced underline inside nested replacement text | nothing |
| `delete-the-closing-underline-marker-in-nested-replacement-te.cha` | Delete the closing underline marker in nested replacement text | E356 line 6 |
| `pitch-and-partial-word-underlining-coexist.cha` | Pitch and partial-word underlining coexist | nothing |
| `delete-only-the-closing-underline-pair.cha` | Delete only the closing underline pair | E356 line 7 |
