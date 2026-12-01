# E370: Structural order on the main tier

**Last modified:** 2026-12-01 14:16 EST

Chatter reports E370 for three structural mistakes on a main tier. A retracing marker (`[/]`, `[//]`, `[///]`) that is not followed by the repeated or corrected material, because only the terminator follows it or because the turn ends there and the material was split into the next turn. A tab inside main-tier speech, where an ordinary space belongs. And a group that holds freecodes and nothing else.

## The rule

- A retracing marker is followed, in the same turn, by the material it repeats or corrects. A turn split after the marker is not joined to the next: a header between the two turns, or a successor that does not begin with the retraced words, makes no difference.
- Inside main-tier speech, words are separated by spaces. The tab after the speaker label and the tab that begins a continuation line are legal; a tab at the end of a line is not.
- A freecode `[^ ...]` may open a group (angle brackets, a retraced group, a quotation, a phonological or a sign group) and stays where it is written; that is not a structural mistake. Its examples are on the freecodes notation page, `spec/notation/freecodes/`.
- A group holds something besides freecodes. `<[^ pw1]> [!]`, `“[^ pw1]”`, `‹[^ pw1]›` and `〔[^ pw1]〕` are reported, once per group, at the first freecode. An event or a pause is material: `<&=laughs> [!]` is legal. A retraced group with no words in it is E378's.

## Why

The CHAT manual says the material after a retracing marker is the repeated or corrected text; a marker followed by nothing retraces into nothing, and the reader cannot tell what the speaker went on to say. A tab inside speech is structural whitespace in the wrong place: CHAT uses tabs only to begin a tier's content. CLAN CHECK rejects the same files (its errors 119 and 132) and accepts the same controls. A freecode is a local event at the point where it occurs, and a transcript may place one first in a group to attach it to the material that follows there; moving it outside the group could attach it to the preceding word. CLAN CHECK rejects that placement (its error 161), a divergence recorded with the freecode examples. A freecode is a note, not material: a group that holds only notes marks, quotes or codes nothing, and the freecode has nothing in the group to attach to. CLAN CHECK rejects each of these files too, by the same spacing check (161) that it applies to any freecode opening a group, and for the angle group by its error 73 (`[!]` must be preceded by text) and for the quotation by its error 19; it has no rule of its own for an otherwise empty group, so this rule is Chatter's.

CHAT manual:
[Retracing](https://talkbank.org/0info/manuals/CHAT.html#Retracing_Scope), [Repetition](https://talkbank.org/0info/manuals/CHAT.html#Repetition_Scope).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-repetition-followed-only-by-the-terminator.cha` | A repetition followed only by the terminator | E370 line 6 |
| `a-correction-followed-only-by-the-terminator.cha` | A correction followed only by the terminator | E370 line 6 |
| `a-tab-inside-main-tier-speech-is-a-structural-error.cha` | A tab inside main-tier speech | E370 line 6 |
| `a-tab-at-the-end-of-a-main-tier.cha` | A tab after the terminator, at the end of the line (re2c accepted it and now reports E370) | E316 line 6 |
| `a-continuation-line-tab-is-legal.cha` | A continuation-line tab | nothing |
| `a-space-between-the-same-words-is-legal.cha` | A space between the same words | nothing |
| `ca-repetition-has-following-speech-without-a-terminator.cha` | CA repetition has following speech without a terminator | nothing |
| `deleting-the-following-ca-speech-leaves-an-incomplete-repeti.cha` | Deleting the following CA speech leaves an incomplete repetition | E370 line 7 |
| `unsplit-repetition-control.cha` | Unsplit repetition control | nothing |
| `split-repetition-with-an-exact-successor-prefix.cha` | Split repetition with an exact successor prefix | E370 line 6 |
| `split-repetition-with-a-different-successor-word.cha` | Split repetition with a different successor word | E370 line 6 |
| `split-repetition-with-an-incomplete-successor-prefix.cha` | Split repetition with an incomplete successor prefix | E370 line 6 |
| `replacement-target-does-not-prove-a-plain-word-repetition.cha` | Replacement target does not prove a plain-word repetition | E370 line 6 |
| `unsplit-correction-control.cha` | Unsplit correction control | nothing |
| `split-correction-need-not-repeat-the-abandoned-words.cha` | Split correction need not repeat the abandoned words | E370 line 6 |
| `an-intervening-header-prevents-automatic-joining.cha` | An intervening header prevents automatic joining | E370 line 6 |
| `unsplit-repetition-chain-control.cha` | Unsplit repetition chain control | nothing |
| `both-boundaries-in-a-repetition-chain-are-split.cha` | Both boundaries in a repetition chain are split | E370 line 6; E370 line 7 |
| `unsplit-repetition-containing-a-pause.cha` | Unsplit repetition containing a pause | nothing |
| `split-repetition-with-non-lexical-material-needs-broad-repai.cha` | Split repetition with non-lexical material needs broad repair opt-in | E370 line 6 |
| `adjacent-ordinary-turns-are-not-dangling-retraces.cha` | Adjacent ordinary turns are not dangling retraces | nothing |
| `an-unclosed-language-precode.cha` | `[- spa hola .`: a language precode never closed | E342 line 6; E370 line 6 |
| `a-quotation-precode-after-linkers.cha` | `[" zho]`: a quotation mark in place of the precode's dash, after linkers | E370 line 7 |
| `a-header-spelling-glued-to-a-word.cha` | `Santa_Claus's@Comment:`: a header spelling glued to a word as its form marker | E203 line 6; E370 line 6 |
| `an-angle-group-holding-only-a-freecode.cha` | `<[^ pw1]> [!]`: an annotated angle group holding only a freecode | E370 line 6 |
| `fixed/an-angle-group-holding-only-a-freecode.cha` | The group holds the word the freecode is about | nothing |
| `an-overlap-group-holding-only-a-freecode.cha` | `<[^ pw1]> [>]`: an overlap group holding only a freecode | E370 line 6 |
| `fixed/an-overlap-group-holding-only-a-freecode.cha` | The group holds a word before the freecode | nothing |
| `a-quotation-holding-only-a-freecode.cha` | `“[^ pw1]”`: a quotation holding only a freecode | E370 line 6 |
| `fixed/a-quotation-holding-only-a-freecode.cha` | The quotation holds words around the freecode | nothing |
| `a-phonological-group-holding-only-a-freecode.cha` | `‹[^ pw1]›`: a phonological group holding only a freecode | E370 line 6 |
| `fixed/a-phonological-group-holding-only-a-freecode.cha` | The group holds a word before the freecode | nothing |
| `a-sign-group-holding-only-a-freecode.cha` | `〔[^ pw1]〕`: a sign group holding only a freecode | E370 line 6 |
| `fixed/a-sign-group-holding-only-a-freecode.cha` | The group holds a word before the freecode | nothing |
| `a-sign-group-opener-on-the-main-tier.cha` | The `%sin` group opener `〔` on the main tier, under a `%sin` group | E342 line 8; E370 line 8 |
