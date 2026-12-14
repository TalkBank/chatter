# E757: Bracketed code glued to its neighbour

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E757/README.md)

A bracketed code (`[/]`, `[!]`, `[= text]`, `[: text]` and the rest) is followed by a space before the next word. Chatter reports E757 on the utterance for a code whose `]` has the next item written straight after it, inside groups, quotations, phonology and sign groups too. A bracketed code also takes a space before it: Chatter reports E757 at an annotation, replacement or postcode written straight against the item before it (`hello[?]`, `hello[: hi]`, `[?][!]`, `.[+ bch]`), and at a freecode glued to either neighbour.

## The rule

- A bracketed code's `]` is followed by a space or the end of the utterance's content.
- A bracketed code's `[` is preceded by a space.
- A freecode has a space before it, as well as after.

## Why

Glued to its `]`, the next word reads as part of the code. This is Chatter's decision, and CLAN CHECK rejects the same files (its error 19), except the glued replacement, which it accepts; Chatter is stricter there.

CHAT manual:
[Group Scopes](https://talkbank.org/0info/manuals/CHAT.html#Group_Scopes).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `retrace-glued-to-the-next-word.cha` | `[/]x` | E757 line 6 |
| `stress-glued-to-the-next-word.cha` | `[!]there` | E757 line 6 |
| `explanation-glued-to-the-next-word.cha` | `[= toy]there` | E757 line 6 |
| `scoped-annotation-separated.cha` | A scoped annotation, then a space | nothing |
| `a-freecode-glued-to-the-following-word.cha` | `we [^ c]ll` (CHECK error 19) | E757 line 6 |
| `a-freecode-glued-to-the-preceding-word.cha` | `we[^ c] ll` (CHECK error 161) | E757 line 6 |
| `a-freecode-between-two-words.cha` | `we [^ c] ll` | nothing |
| `a-freecode-glued-to-a-preceding-replacement.cha` | `chirp [: chirp][^ c]` (CHECK error 161) | E757 line 6 |
| `annotated-event-separated-from-the-following-annotated-word.cha` | An annotated event, a space, an annotated word | nothing |
| `annotated-event-glued-to-the-following-annotated-word.cha` | The same with the space removed | E757 line 6 |
| `annotated-action-separated-from-the-following-replaced-word.cha` | An annotated action, a space, a replaced word | nothing |
| `annotated-action-glued-to-the-following-replaced-word.cha` | The same with the space removed | E757 line 6 |
| `annotated-quotation-separated-from-the-following-word.cha` | An annotated quotation, a space, a word | nothing |
| `annotated-quotation-glued-to-the-following-word.cha` | The same with the space removed | E757 line 6 |
| `separated-annotations-inside-a-retraced-group.cha` | Annotations inside a retraced group, each followed by a space | nothing |
| `glued-annotation-inside-a-retraced-group.cha` | The same with one space removed | E757 line 6 |
| `separated-event-annotation-inside-a-quotation.cha` | An annotated event inside a quotation | nothing |
| `glued-event-annotation-inside-a-quotation.cha` | The same with the space removed | E757 line 6 |
| `separated-annotations-inside-a-phonology-group.cha` | Annotations inside a phonology group | nothing |
| `glued-annotation-inside-a-phonology-group.cha` | The same with one space removed | E757 line 6 |
| `separated-annotations-inside-a-sign-group.cha` | Annotations inside a sign group | nothing |
| `glued-annotation-inside-a-sign-group.cha` | The same with one space removed | E757 line 6 |
| `replacement-code-separated-from-the-following-word.cha` | `[: that]`, then a space | nothing |
| `replacement-code-glued-to-the-following-word.cha` | `[: that]again` | E757 line 6 |
| `annotated-replacement-separated-inside-a-retraced-group.cha` | A replacement with an annotation inside a retraced group | nothing |
| `annotated-replacement-glued-inside-a-retraced-group.cha` | The same with the space after the annotation removed | E757 line 6 |
| `a-glued-action-annotation-lacks-required-whitespace.cha` | A glued action annotation lacks required whitespace | E757 line 6 |
| `a-glued-annotation-pair-lacks-required-whitespace.cha` | Two annotations with no whitespace between them (`[?][!]`) | E757 line 6 |
| `a-glued-event-annotation-lacks-required-whitespace.cha` | A glued event annotation lacks required whitespace | E757 line 6 |
| `a-glued-group-annotation-lacks-required-whitespace.cha` | A glued group annotation lacks required whitespace | E757 line 6 |
| `a-glued-postcode-lacks-required-whitespace.cha` | A postcode glued to the terminator (`.[+ bch]`) | E757 line 6 |
| `a-glued-replacement-lacks-required-whitespace.cha` | A glued replacement lacks required whitespace | E757 line 6 |
| `a-glued-word-annotation-lacks-required-whitespace.cha` | A glued word annotation lacks required whitespace | E757 line 6 |
| `a-retrace-marker-cannot-be-glued-to-its-preceding-group.cha` | A retrace marker cannot be glued to its preceding group | E757 line 6 |
| `a-space-separates-a-group-from-its-retrace-marker.cha` | A space separates a group from its retrace marker | nothing |
