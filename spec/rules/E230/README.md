# E230: Unbalanced CA delimiter

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E230/README.md)

CA delimiters (faster `∆`, slower `∇`, softer `°`, and the others) mark a stretch of speech and come in pairs written with the same glyph. Chatter reports E230 at a delimiter with no partner of the same type later in the utterance. Pairing runs across the whole utterance, not word by word, and each type pairs on its own. A replacement (`[: ...]`) is the intended form of a word, not speech in utterance order, so a delimiter inside it pairs only within that replacement.

## The rule

- Each CA delimiter is matched by another of the same type in the same utterance.
- A delimiter inside a replacement is matched inside the same replacement (a ruling of 2026-11-25, for review; CHECK also rejects a pair split across one, its error 117).

## Why

A delimiter without its partner leaves the stretch it marks without an end, so a reader cannot tell which speech was faster or softer. CLAN CHECK rejects these files (its error 117) except the unpaired close after a retraced replacement, which it accepts; Chatter is stricter there.

The yawn delimiter is `⍥` (U+2365) since 2026-12-02, replacing the Greek
capital `Ϋ`. CHECK still knows only the old character, so it reads `⍥` as
an ordinary character and accepts an unpaired one; Chatter holds it to the
same pairing as every other delimiter, and the divergence is recorded until
CHECK follows.

CHAT manual:
[CA Delimiters](https://talkbank.org/0info/manuals/CHAT.html#CA_Delimiters).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-ca-delimiter-with-no-closing-partner.cha` | A CA delimiter with no closing partner in the utterance | E230 line 6 |
| `delete-the-closing-marker-after-a-retraced-replacement.cha` | Delete the closing marker after a retraced replacement | E230 line 6 |
| `softer-pair-spans-two-words.cha` | Softer pair spans two words | nothing |
| `softer-delete-only-the-second-marker.cha` | Softer: delete only the second marker | E230 line 7 |
| `softer-delete-only-the-first-marker.cha` | Softer: delete only the first marker | E230 line 7 |
| `faster-pair-spans-two-words.cha` | Faster pair spans two words | nothing |
| `faster-delete-only-the-second-marker.cha` | Faster: delete only the second marker | E230 line 7 |
| `faster-delete-only-the-first-marker.cha` | Faster: delete only the first marker | E230 line 7 |
| `unsure-pair-spans-two-words.cha` | Unsure pair spans two words | nothing |
| `unsure-delete-only-the-second-marker.cha` | Unsure: delete only the second marker | E230 line 7 |
| `unsure-delete-only-the-first-marker.cha` | Unsure: delete only the first marker | E230 line 7 |
| `creaky-pair-spans-two-words.cha` | Creaky pair spans two words | nothing |
| `creaky-delete-only-the-second-marker.cha` | Creaky: delete only the second marker | E230 line 7 |
| `creaky-delete-only-the-first-marker.cha` | Creaky: delete only the first marker | E230 line 7 |
| `slower-pair-spans-two-words.cha` | Slower pair spans two words | nothing |
| `slower-delete-only-the-second-marker.cha` | Slower: delete only the second marker | E230 line 7 |
| `slower-delete-only-the-first-marker.cha` | Slower: delete only the first marker | E230 line 7 |
| `smilevoice-pair-spans-two-words.cha` | SmileVoice pair spans two words | nothing |
| `smilevoice-delete-only-the-second-marker.cha` | SmileVoice: delete only the second marker | E230 line 7 |
| `smilevoice-delete-only-the-first-marker.cha` | SmileVoice: delete only the first marker | E230 line 7 |
| `highpitch-pair-spans-two-words.cha` | HighPitch pair spans two words | nothing |
| `highpitch-delete-only-the-second-marker.cha` | HighPitch: delete only the second marker | E230 line 7 |
| `highpitch-delete-only-the-first-marker.cha` | HighPitch: delete only the first marker | E230 line 7 |
| `yawn-pair-spans-two-words.cha` | Yawn (`⍥`) pair spans two words | nothing |
| `yawn-delete-only-the-second-marker.cha` | Yawn: delete only the second marker | E230 line 7 |
| `yawn-delete-only-the-first-marker.cha` | Yawn: delete only the first marker | E230 line 7 |
| `different-delimiter-types-pair-independently.cha` | Different delimiter types pair independently | nothing |
| `delete-only-the-faster-close-from-overlapping-stretches.cha` | Delete only the Faster close from overlapping stretches | E230 line 7 |
| `delete-only-the-softer-close-from-overlapping-stretches.cha` | Delete only the Softer close from overlapping stretches | E230 line 7 |
| `a-ca-pair-split-across-a-replacement.cha` | A `°` pair split between a replacement and a word after the retrace | E230 line 6; E230 line 6 |
| `a-ca-pair-inside-a-replacement-control.cha` | A `°` pair inside one replacement | nothing |
| `a-compound-marker-before-a-ca-delimiter.cha` | `silver+ ∆rolling`: a compound marker followed by a space and a CA delimiter | E230 line 6; E233 line 6 |
