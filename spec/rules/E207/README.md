# E207: Unknown annotation

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E207/README.md)

A bracketed code in a main tier is a code in square brackets, such as `[/]`, `[: want]` or `[- spa]`. Chatter reports E207 at a bracketed code, closed on its line, that no CHAT code's rule reads where it stands: an unknown marker (`[@ xyz]`, `[" zho]`), the retired repetition count (`[x 2]`), a code that may stand only elsewhere (the language precode `[- spa]` after a word), or a malformed known code (the overlap index in `[<0]`). An unclosed bracket is unparsable content (E316), and a filler truncated to its marker alone is unparsable too.

## The rule

- Every bracketed code in a main tier is a code CHAT defines, written where its rule allows it.
- Repetition is written out with `[/]`, not counted with `[x N]`.

## Why

The grammar recognizes any bracketed code closed on its line, the way it recognizes any `@` header and any `%` tier, so a code it cannot read is reported at the code itself rather than as an unreadable stretch that swallows what follows it. A code Chatter cannot read says nothing a tool can use. The retired count was replaced by explicit repetition in the CHAT manual. CLAN CHECK rejects the unknown markers and the retired count too (its errors 11, 52, 65, 70 and 73, among others). It accepts a language precode after content and an overlap index of zero or of two digits; Chatter rejects those by the maintainer's rulings of 2026-12-02, recorded in `spec/check-divergences.toml`.

CHAT manual:
[Explanation Scope](https://talkbank.org/0info/manuals/CHAT.html#Explanation_Scope), [Disfluency Transcription](https://talkbank.org/0info/manuals/CHAT.html#Disfluency_Transcription).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `an-unknown-annotation-marker.cha` | `[@ xyz]`: an annotation marker Chatter does not know | E207 line 6 |
| `valid-explanation-control-for-the-unknown-marker-example.cha` | A known explanation | nothing |
| `valid-explanation-after-a-replacement.cha` | An explanation after a replacement | nothing |
| `unknown-marker-after-a-replacement.cha` | An unknown marker after a replacement | E207 line 6 |
| `filler-marker-before-truncation.cha` | A filler | nothing |
| `truncate-a-filler-marker-to-a-bare-ampersand.cha` | The filler cut to a bare `&` | E316 line 6 |
| `grouped-filler-before-truncation.cha` | A filler in a group | nothing |
| `truncate-a-grouped-filler-to-a-bare-ampersand.cha` | The grouped filler cut to a bare `&` | E316 line 6 |
| `inline-annotation-attached-to-a-spoken-word.cha` | An annotation on a spoken word | nothing |
| `delete-the-host-of-an-inline-annotation.cha` | The annotation's word deleted | E759 line 6 |
| `language-precode-after-action.cha` | Language precode after action | E207 line 6 |
| `language-precode-after-annotated-group.cha` | Language precode after annotated group | E207 line 6 |
| `language-precode-after-event.cha` | Language precode after event | E207 line 6 |
| `language-precode-after-quotation.cha` | Language precode after quotation | E207 line 6 |
| `language-precode-after-word.cha` | Language precode after word | E207 line 6 |
| `a-quotation-precode-after-linkers.cha` | `[" zho]`: a quotation mark in place of the precode's dash, after linkers | E207 line 7 |
| `a-zero-overlap-index-is-not-an-index.cha` | A scoped overlap with index 0 is not an index | E207 line 7; E207 line 8 |
| `changing-scoped-indices-to-two-digits-is-rejected-before-mod.cha` | Changing scoped indices to two digits is rejected before model admission | E207 line 7; E207 line 8 |
| `a-repetition-count-cannot-precede-the-material-it-counts.cha` | A repetition count cannot precede the material it counts | E207 line 6 |
| `legacy-repetition-counts-remain-unsupported-after-a-word.cha` | Legacy repetition counts remain unsupported after a word | E207 line 6 |
| `retired-count-and-omitted-terminator.cha` | A retired count and an omitted terminator | E207 line 6 |
| `retired-count-without-spoken-material-or-a-terminator.cha` | A retired count without spoken material or a terminator | E207 line 6 |
