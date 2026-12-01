# Code-switching spans

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/notation/code-switching/README.md)

When a speaker switches language for a stretch of several words, CHAT
marks the stretch once instead of every word: the words go in angle
brackets, followed by `[@s:` and the language code, as in
`<how to do> [@s:eng]`. Each word in the span is in that language, as if it
carried `@s:eng` itself.

## How to write them

- `<...> [@s:code]` names the language of the span. The code must name a
  real language, but need not appear in `@Languages`: an embedded insertion
  does not make it a substantial language of the transcript.
- `<...> [@s]`, with no code, means the other language of a two-language
  transcript.
- A single word may take the annotation without angle brackets, as in
  `bonjour [@s:fra]` or `hola [@s]`.
- A word inside the span may name its own language, as `how@s:fra` does
  inside `<how@s:fra to do> [@s:eng]`; its own marker wins.

Each word in a span is a word: it gets an item on `%mor`. A precode naming
the language of a whole utterance, `[- spa]`, is repeated at the start of
its `%wor`.

A word can carry three or more codes. The plus sign marks a mixture and the
ampersand marks alternatives. Chatter preserves the codes in the order
written.

CHAT manual:
[Language Switching](https://talkbank.org/0info/manuals/CHAT.html#Language_Switching),
[Second-language Forms](https://talkbank.org/0info/manuals/CHAT.html#SecondLanguage_Marker_Multiple).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `span-with-language.cha` | `ik weet <how to do> [@s:eng]`: Dutch with an English span | nothing |
| `span-shortcut.cha` | `<how to do it> [@s]`: the span in the other declared language | nothing |
| `word-inside-span.cha` | `<how@s:fra to do> [@s:eng]`: one French word inside an English span | nothing |
| `undeclared-span-language.cha` | A French span in an English transcript, without French in `@Languages` | nothing |
| `single-item-scope.cha` | A single word with an explicit span code and another with the bare shortcut | nothing |
| `word-tier-precode.cha` | `[- spa]` before a Spanish utterance, repeated at the start of its `%wor` | nothing |
| `three-mixed-word-languages.cha` | Three language codes joined by plus signs on one word | nothing |
| `three-possible-word-languages.cha` | Three possible languages joined by ampersands on one word | nothing |
| `word-shortcut-inside-explicit-span.cha` | A word's bare suffix uses the utterance precode and takes precedence over its enclosing named span | nothing |
