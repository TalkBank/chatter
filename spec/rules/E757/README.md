# E757: Bracketed code glued to the next word

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E757/README.md)

A bracketed code (`[/]`, `[!]`, `[= text]`, `[: text]` and the rest) is followed by a space before the next word. Chatter reports E757 on the utterance for a code whose `]` has the next item written straight after it, inside groups, quotations, phonology and sign groups too. A freecode (`[^ note]`) stands alone between words, so it also takes a space before it: E757 marks a freecode glued to either neighbour.

## The rule

- A bracketed code's `]` is followed by a space or the end of the utterance's content.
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
