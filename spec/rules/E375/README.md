# E375: Scoped annotation that cannot be read

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E375/README.md)

A scoped annotation is a code in square brackets after the material it scopes over. Chatter reports E375 for an explicit code-switch annotation whose brackets close only over unreadable text: a marker with no language code, a doubled colon, or a split code. Bracket text that never forms an annotation at all, such as stray or unmatched brackets, a replacement or retrace glued to its word, a pause before a retracing marker, or the retired repetition count `[x N]`, is unparsable content (E316) instead; it is kept here beside its controls.

## The rule

- An explicit code-switch annotation names a language code, and its bracket closes over that code.
- A scoped annotation is separated from the word before it by a space, and the brackets it opens are the brackets it closes.
- Repetition is written out with `[/]`, not counted with `[x N]`; a pause follows a retracing marker, not precedes it.

## Why

An annotation that cannot be read says nothing reliable about the material it would scope over, and recovering one from a prefix would invent a code. The retired count was replaced by explicit repetition in the CHAT manual. CLAN CHECK rejects the same files (its errors 11, 23, 120, 159 and 161, among others) and accepts every control.

CHAT manual:
[Language Switching](https://talkbank.org/0info/manuals/CHAT.html#Language_Switching), [Disfluency Transcription](https://talkbank.org/0info/manuals/CHAT.html#Disfluency_Transcription), [Retracing](https://talkbank.org/0info/manuals/CHAT.html#Retracing_Scope), [Comment](https://talkbank.org/0info/manuals/CHAT.html#Comment_Scope).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `stray-brackets-around-a-word.cha` | Stray brackets around a word | E316 line 6 |
| `a-replacement-glued-to-its-word.cha` | A replacement glued to its word, with no space before the bracket | E316 line 6; E316 line 6 |
| `a-replacement-separated-from-its-word.cha` | A replacement separated from its word | nothing |
| `a-scoped-annotation-may-follow-a-quotation.cha` | A scoped annotation may follow a quotation | nothing |
| `plain-words-before-unmatched-closing-bracket-mutation.cha` | Plain words before the unmatched-closing-bracket mutation | nothing |
| `four-unmatched-closing-brackets-on-the-main-tier.cha` | Four unmatched closing brackets on the main tier | E316 line 6 |
| `grouped-words-before-unmatched-closing-bracket-mutation.cha` | Grouped words before the unmatched-closing-bracket mutation | nothing |
| `four-unmatched-closing-brackets-inside-a-scoped-group.cha` | Four unmatched closing brackets inside a scoped group | E316 line 6 |
| `a-repetition-count-cannot-precede-the-material-it-counts.cha` | A repetition count cannot precede the material it counts | E316 line 6 |
| `legacy-repetition-counts-remain-unsupported-after-a-word.cha` | Legacy repetition counts remain unsupported after a word | E316 line 6; E316 line 6; E220 line 6 |
| `a-space-admits-the-word-retrace.cha` | Explicit repeated speech with the retrace marker, separated by a space: the control for the glued retrace and the retired counts | nothing |
| `a-retrace-cannot-be-glued-to-its-preceding-word.cha` | A retrace cannot be glued to its preceding word | E316 line 6 |
| `an-error-marker-cannot-be-glued-to-its-preceding-word.cha` | An error marker cannot be glued to its preceding word | E316 line 6 |
| `a-space-admits-the-word-error-marker.cha` | A space admits the word error marker | nothing |
| `a-paralinguistic-annotation-cannot-stand-without-its-host.cha` | A paralinguistic annotation cannot stand without its host | E316 line 6; E342 line 6 |
| `a-paralinguistic-annotation-attached-to-speech.cha` | A paralinguistic annotation attached to speech | nothing |
| `legacy-per-line-font-instructions-are-not-scoped-comments.cha` | Legacy per-line font instructions are not scoped comments | E316 line 6 |
| `an-ordinary-scoped-comment-has-a-separated-payload.cha` | An ordinary scoped comment has a separated payload | nothing |
| `pause-before-the-repetition-marker.cha` | Pause before the repetition marker | E316 line 6 |
| `pause-after-the-repetition-marker.cha` | Pause after the repetition marker | nothing |
| `pause-before-the-correction-marker.cha` | Pause before the correction marker | E316 line 6 |
| `pause-after-the-correction-marker.cha` | Pause after the correction marker | nothing |
| `pause-before-the-reformulation-marker.cha` | Pause before the reformulation marker | E316 line 6 |
| `pause-after-the-reformulation-marker.cha` | Pause after the reformulation marker | nothing |
| `explicit-code-switch-annotation-with-a-preceding-comment.cha` | Explicit code-switch annotation with a preceding comment | nothing |
| `an-explicit-word-code-switch-marker-with-no-language-code.cha` | An explicit word code-switch marker with no language code | E375 line 6 |
| `an-explicit-group-code-switch-marker-with-no-language-code.cha` | An explicit group code-switch marker with no language code | E375 line 6 |
| `a-doubled-colon-in-an-explicit-code-switch-annotation.cha` | A doubled colon in an explicit code-switch annotation | E375 line 6 |
| `a-malformed-explicit-code-switch-annotation-after-a-quotatio.cha` | A malformed explicit code-switch annotation after a quotation | E375 line 6 |
| `a-malformed-explicit-code-switch-annotation-after-an-event.cha` | A malformed explicit code-switch annotation after an event | E375 line 6 |
| `a-malformed-explicit-code-switch-annotation-after-an-action.cha` | A malformed explicit code-switch annotation after an action | E375 line 6 |
| `a-split-language-code-in-a-code-switch-annotation.cha` | A split language code in a code-switch annotation | E375 line 6 |
| `a-code-switch-annotation-missing-its-closing-bracket.cha` | A code-switch annotation missing its closing bracket | E316 line 6 |
| `bare-code-switch-annotation-has-genuine-optional-absence.cha` | A bare code-switch annotation has genuine optional absence | nothing |
| `admitted-body-and-ending-control.cha` | An admitted body and ending | nothing |
| `alder-unmatched-closing-annotation-delimiters.cha` | Unmatched closing annotation delimiters at one body position | E316 line 10 |
| `maple-unmatched-closing-annotation-delimiters.cha` | Unmatched closing annotation delimiters at a second position | E316 line 12 |
| `pine-unmatched-closing-annotation-delimiters.cha` | Unmatched closing annotation delimiters at a third position | E316 line 14 |
| `larch-unmatched-closing-annotation-delimiters.cha` | Unmatched closing annotation delimiters inside a nested group | E316 line 16 |
| `retired-count-and-omitted-terminator.cha` | A retired count and an omitted terminator | E316 line 6; E316 line 6; E220 line 6 |
| `retired-count-without-spoken-material-or-a-terminator.cha` | A retired count without spoken material or a terminator | E316 line 6; E316 line 6; E220 line 6 |
| `an-unclosed-explanation-bracket.cha` | An explanation `[= ...]` that is never closed | E375 line 6; E342 line 6 |
| `a-language-scope-on-a-group-holding-a-comma.cha` | `<ma1 , ma2@s:zho> [@s#:eng]`: a malformed language scope on a group holding a comma | E220 line 6; E316 line 6; E342 line 6; E375 line 6; E762 line 6 |
