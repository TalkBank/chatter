# E259: Comma with no spoken word before it

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E259/README.md)

Chatter reports E259 at a comma with no spoken word before it in the utterance, following document order through nested content: an event, a filler, a nonword or untranscribed material does not license it, and neither does an original word marked omitted by a replacement.

## The rule

- A comma follows at least one spoken word earlier in the utterance.

## Why

A comma marks a break in speech, so it needs speech before it. CLAN CHECK rejects most of these files (its error 48) and accepts the omitted replacement form; Chatter is stricter there.

CHAT manual:
[Comma](https://talkbank.org/0info/manuals/CHAT.html#Comma), [Local Event](https://talkbank.org/0info/manuals/CHAT.html#Local_Event), [Filler](https://talkbank.org/0info/manuals/CHAT.html#Filler_Code).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-comma-after-a-filler.cha` | A comma after a filler | E259 line 6 |
| `a-comma-after-a-nonword.cha` | A comma after a nonword | E259 line 6 |
| `a-comma-after-an-event.cha` | A comma after an event | E259 line 6 |
| `a-comma-after-untranscribed-material.cha` | A comma after untranscribed material | E259 line 6 |
| `a-comma-glued-to-a-filler.cha` | A comma glued to a filler | E259 line 6 |
| `a-comma-glued-to-a-nonword.cha` | A comma glued to a nonword | E259 line 6 |
| `a-comma-glued-to-an-event.cha` | A comma glued to an event | E259 line 6 |
| `a-comma-glued-to-untranscribed-material.cha` | A comma glued to untranscribed material | E259 line 6 |
| `initial-comma-before-one-separating-space.cha` | Initial comma before one separating space | E259 line 6 |
| `initial-comma-before-several-separating-spaces.cha` | Initial comma before several separating spaces | E259 line 6 |
| `mark-the-original-replacement-form-as-omitted.cha` | Mark the original replacement form as omitted | E259 line 6 |
| `original-spoken-form-licenses-a-comma-after-a-nested-replace.cha` | Original spoken form licenses a comma after a nested replacement | nothing |
| `replace-the-only-preceding-spoken-word-with-an-event-inside.cha` | Replace the only preceding spoken word with an event inside the group | E259 line 6 |
| `replacing-the-licensing-word-with-an-event-retains-the-findi.cha` | Replacing the licensing word with an event retains the finding but refuses a repair | E316 line 6; E259 line 6 |
| `spoken-content-still-licenses-a-comma-before-an-unrelated-st.cha` | Spoken content still licenses a comma before an unrelated stray bracket | E316 line 6 |
| `spoken-control.cha` | Spoken control | nothing |
| `spoken-word-before-a-comma-inside-an-annotated-group.cha` | Spoken word before a comma inside an annotated group | nothing |
| `a-continuation-holding-only-quotation-linkers.cha` | A continuation line holding only quotation terminators and commas | E316 line 6; E259 line 7; E316 line 7 |
