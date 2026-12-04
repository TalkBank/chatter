# E255: Whole-utterance language switch written word by word

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E255/README.md)

Chatter reports E255 at an utterance whose every word carries an `@s` marker resolving to the same single other language. CHAT writes that switch once, with the utterance precode `[- code]`. Words that resolve to different languages, or a span that governs a word's own marker, are not a whole-utterance switch.

## The rule

- When every word of an utterance is in one other language, the utterance carries the precode `[- code]` instead of a marker on each word.

## Why

The precode states the utterance's language once, where every program looks for it; marking each word hides that the whole utterance switched. A precode with an invalid language code cannot be the rewrite (E519). CLAN CHECK accepts the word-by-word form; Chatter is stricter.

W257 warns about a word marker that repeats a governing language. Its correction
is to remove the marker and keep the governing declaration, precode, or span.

When every word switches back to the file's primary language under a precode
naming another language, the correction is to remove the precode and the
markers: a precode naming the primary language is itself redundant (W780).

CHAT manual:
[Language Precode](https://talkbank.org/0info/manuals/CHAT.html#Language_Precode).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-governing-span-forbids-clearing-the-words-own-language-mar.cha` | A governing span forbids clearing the words own language markers | nothing |
| `an-invalid-language-code-cannot-authorize-a-precode-rewrite.cha` | An invalid language code cannot authorize a precode rewrite | E519 line 6 |
| `explicit-markers-resolve-to-different-languages.cha` | Explicit markers resolve to different languages | nothing |
| `grouped-replaced-and-filler-words-share-the-whole-utterance.cha` | Grouped, replaced and filler words share the whole-utterance switch | E255 line 6 |
| `reversing-mixed-explicit-languages-still-forbids-a-whole-utt.cha` | Reversing mixed explicit languages still forbids a whole-utterance precode | nothing |
| `single-word-switch-expressed-by-the-utterance-precode.cha` | Single-word switch expressed by the utterance precode | nothing |
| `single-word-switch.cha` | Single-word switch | E255 line 6 |
| `the-precode-covers-grouped-replaced-and-filler-words.cha` | The precode covers grouped, replaced and filler words | nothing |
| `two-word-switch-expressed-by-the-utterance-precode.cha` | Two-word switch expressed by the utterance precode | nothing |
| `two-word-whole-utterance-switch.cha` | Two-word whole-utterance switch | E255 line 6 |
| `uniform-explicit-language-rewritten-as-a-precode.cha` | Uniform explicit language rewritten as a precode | nothing |
| `uniform-explicit-markers-require-the-same-rewrite-as-shortcu.cha` | Uniform explicit markers require the same rewrite as shortcuts | E255 line 6 |
| `mixed-explicit-and-shortcut.cha` | An explicit Spanish marker and the bare shortcut resolve to one target and use the same precode as the two-shortcut example | E255 line 6 |
| `every-word-switches-back-to-the-file-language.cha` | Under `[- spa]`, every word is marked back to the primary language `eng` | E255 line 6 |
| `the-file-language-needs-no-precode.cha` | Its correction: neither the precode nor the markers remain | nothing |
