# E781: Replacement not directly after its word

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E781/README.md)

A replacement `[: text]` gives the standard form of the word written just before it. Chatter reports E781 at a replacement that stands after anything else: an annotation (`hello [?] [: hi]`), a group, an event, an action, a quotation, or another replacement (`hello [: hi] [: ho]`). A replacement with nothing at all before it is E759.

## The rule

- A replacement follows a word, directly, before any annotation of that word.
- A word has at most one replacement.

## Why

The replacement is the word's standard form, so it belongs to one word and comes before whatever annotates the word with its replacement. This is Chatter's decision, and CLAN CHECK rejects the same files (its error 141).

CHAT manual:
[Replacement](https://talkbank.org/0info/manuals/CHAT.html#Replacement_Scope).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-word-cannot-carry-two-replacements.cha` | A word cannot carry two replacements | E781 line 6 |
| `replacement-cannot-attach-to-a-plain-group.cha` | A replacement cannot attach to a group with no annotation | E781 line 6 |
| `replacement-cannot-attach-to-action.cha` | Replacement cannot attach to action | E781 line 6 |
| `replacement-cannot-attach-to-annotated-group.cha` | Replacement cannot attach to annotated group | E781 line 6 |
| `replacement-cannot-attach-to-event.cha` | Replacement cannot attach to event | E781 line 6 |
| `replacement-cannot-attach-to-quotation.cha` | Replacement cannot attach to quotation | E781 line 6 |
| `replacement-cannot-follow-a-scoped-word-annotation.cha` | Replacement cannot follow a scoped word annotation | E781 line 6 |
| `word-replacement-precedes-its-scoped-annotation.cha` | Word replacement precedes its scoped annotation | nothing |
