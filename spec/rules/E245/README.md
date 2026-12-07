# E245: Stress mark or word with no spoken material

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E245/README.md)

Chatter reports E245 at a word made of stress marks alone, primary or secondary, with no spoken material for them to mark, and at a word whose spoken material holds no letter, number or mark, such as a lone `-`. The rest of the file, its neighboring tiers and its terminator, is kept as written.

## The rule

- A stress mark is followed by spoken material in the same word.
- A word's spoken text, after the markers above are stripped, contains at least one character whose Unicode general category is a Letter (L), Number (N) or Mark (M). Punctuation and symbols inside a word (`ice-cream`, `'Cause`) are fine; a word of punctuation or symbols alone is not. Marks count so that scripts with standalone combining characters, such as Thai vowel and tone signs, are spoken material.
- Three punctuation characters standing as a whole word are not flagged by this rule: `、` (ideographic comma), `，` (fullwidth comma) and `·` (middle dot). CLAN CHECK accepts them as words and they occur in Japanese, Cantonese and Mandarin transcripts; whether they should be words is an open question, so they are a closed, named set in the validator that can be removed entry by entry.

## Why

A stress mark marks a syllable, and a word with no syllables gives it nothing to mark. CLAN CHECK accepts the stress-mark files; Chatter is stricter.

A lone `-` is not a word: it has nothing to pronounce and nothing a later analysis can look up. CLAN CHECK rejects it too (error 11, a symbol not declared in the depfile, and error 70 when it is the only content). An unintelligible word is written `xxx`, and a trailed-off utterance ends with `+...`.

CHAT manual:
[Primary Stress](https://talkbank.org/0info/manuals/CHAT.html#PrimaryStress_Element), [Secondary Stress](https://talkbank.org/0info/manuals/CHAT.html#SecondaryStress_Element).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-stress-mark-alone-as-a-word.cha` | A stress mark alone as a word | E245 line 6 |
| `admitted-whole-file-control.cha` | Admitted whole-file control | nothing |
| `both-stress-levels-without-spoken-material.cha` | Both stress levels without spoken material | E245 line 13 |
| `primary-and-secondary-stress-alone.cha` | Primary and secondary stress with no spoken material | E245 line 7 |
| `primary-stress-alone.cha` | Primary stress alone | E245 line 13 |
| `stress-marks-with-spoken-material.cha` | Both stress levels with spoken material | nothing |
| `a-group-close-opening-a-soft-replacement.cha` | `[: °›quiet°]`: a replacement whose word opens with a group close inside soft speech | E245 line 6; E342 line 6 |
| `a-hyphen-alone-as-the-whole-utterance.cha` | `- .`: a lone hyphen as the only word | E245 line 6 |
| `fixed/a-hyphen-alone-as-the-whole-utterance.cha` | The hyphen written as `xxx` | nothing |
| `a-hyphen-alone-marked-as-unclear.cha` | `- [?]`: a lone hyphen with an uncertainty mark | E245 line 6 |
| `fixed/a-hyphen-alone-marked-as-unclear.cha` | The hyphen written as `xxx` | nothing |
| `a-hyphen-alone-after-a-pause.cha` | `this is - .`: a lone hyphen ending an utterance | E245 line 6 |
| `fixed/a-hyphen-alone-after-a-pause.cha` | The utterance trailing off with `+...` | nothing |
| `a-hyphen-inside-a-word-control.cha` | `ice-cream`: a hyphen inside a word with letters | nothing |
| `a-thai-word-control.cha` | Thai words with combining vowel and tone marks | nothing |
| `an-apostrophe-alone-as-a-word.cha` | `I ' m`: a lone apostrophe as a word | E245 line 6 |
| `fixed/an-apostrophe-alone-as-a-word.cha` | The contraction written `I'm` | nothing |
| `an-ideographic-comma-as-a-word-control.cha` | `、` standing as a word, an admitted punctuation word | nothing |
| `a-fullwidth-comma-as-a-word-control.cha` | `，` standing as a word, an admitted punctuation word | nothing |
| `a-middle-dot-as-a-word-control.cha` | `·` standing as a word, an admitted punctuation word | nothing |
| `an-apostrophe-alone-as-the-whole-utterance.cha` | `' .`: a lone apostrophe as the only word | E245 line 6 |
| `fixed/an-apostrophe-alone-as-the-whole-utterance.cha` | The apostrophe written as `xxx` | nothing |
| `a-backtick-alone-as-the-whole-utterance.cha` | A lone backtick as the only word | E245 line 6 |
| `fixed/a-backtick-alone-as-the-whole-utterance.cha` | The backtick written as `xxx` | nothing |
| `a-backtick-alone-between-words.cha` | A lone backtick between two words | E245 line 6 |
| `fixed/a-backtick-alone-between-words.cha` | The backtick removed | nothing |
