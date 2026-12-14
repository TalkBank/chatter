# Word timing sidecars

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/notation/word-timing/README.md)

A `%wor` tier records word timings, one for each of the main tier's timed
words. A tier whose word count differs from the main tier's, for example
after editing, remains readable and valid but cannot supply positional timing.
Timing reuse also checks the words and their intervals.

The main-tier slot walk counts a spoken filler inside a retrace. It takes
the original word at a replacement and skips a standalone nonverbal event.

A main-tier `xxx`, `yyy` or `www` has an optional slot on the sidecar: the
tier may write the same marker at that position, with or without a bullet,
or leave it out. A written marker is the slot of an untranscribed stretch,
never a word. Its interval is the time of that stretch and is used only if
the placement is unique. It is in no word count, and the words bind the
same way whether the slot is written or not. A written marker binds only
the main-tier marker of its own kind: `xxx` written where the main tier
has `yyy` has no placement. Between two successive ordinary words, a
nonempty partial run of markers cannot identify which main-tier marker
was timed. A written marker with no main-tier marker at its position has
no placement. The timing consumer refuses these tiers. A form
or language marker or a part-of-speech tag written on the marker does not
change what it is: the marked word is the same slot on either tier, and
is written back as it was.

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `main-source-slots-without-word-timing.cha` | Four lexical slots without a `%wor` tier. The identical retraced words share a root, `wanna` supplies the replacement's original, `ice+cream` occupies one slot and `xxx` occupies none. | nothing |
| `word-timing-through-retrace-and-replacement.cha` | Six timing slots, including a filler inside a retrace and the original word of a replacement | nothing |
| `event-without-a-timed-word.cha` | A present timing tier with zero word slots alongside an event-only utterance | nothing |
| `supplied-unintelligible-interval.cha` | One supplied interval for the unique corresponding `xxx`, bound as the time of that stretch | nothing |
| `omitted-unintelligible-slot.cha` | The control every earlier file has: surrounding words bind when the supplied tier omits `xxx` | nothing |
| `repeated-stretches-in-separate-gaps.cha` | Omit the first `xxx` and write the second in a later lexical gap. The written interval belongs to main-tier stretch position 1. | nothing |
| `untimed-unintelligible-slot.cha` | A supplied `xxx` without a bullet has a slot and no interval, and the two timed words are still complete word timing | nothing |
| `unintelligible-only-utterance.cha` | A timed `xxx` slot on a tier with no word: one stretch, zero words | nothing |
| `language-marked-unintelligible-slot.cha` | `xxx@s:spa` on both tiers is the same stretch slot, not a third word, and keeps its marker | nothing |
| `form-marked-unintelligible-slot.cha` | `xxx@b` on both tiers is the stretch slot and keeps its marker | nothing |
| `tagged-unintelligible-slot.cha` | `xxx$n` on both tiers is the stretch slot and keeps its tag | nothing |
| `unintelligible-slot-marked-only-on-the-sidecar.cha` | A sidecar `xxx@s:spa` binds the bare main-tier `xxx` at its position | nothing |
| `timed-phonetic-slot.cha` | A timed `yyy` slot binds the main-tier `yyy` as a stretch, not a word | nothing |
| `timed-untranscribed-slot.cha` | A timed `www` slot binds the main-tier `www` as a stretch, not a word | nothing |
| `untimed-phonetic-slot.cha` | A written `yyy` without a bullet has a slot and no interval | nothing |
| `untimed-untranscribed-slot.cha` | A written `www` without a bullet has a slot and no interval | nothing |
| `omitted-phonetic-slot.cha` | The words bind when the tier omits the `yyy` slot | nothing |
| `omitted-untranscribed-slot.cha` | The words bind when the tier omits the `www` slot | nothing |
| `language-marked-phonetic-slot.cha` | `yyy@s:spa` on both tiers is the stretch slot and keeps its marker | nothing |
| `form-marked-untranscribed-slot.cha` | `www@b` on both tiers is the stretch slot and keeps its marker | nothing |
| `three-kinds-of-untranscribed-slot.cha` | A complete run of `xxx yyy www` binds in source order, each to its own kind | nothing |
| `two-supplied-unintelligible-intervals.cha` | A complete run binds in source order | nothing |
| `word-timing-sidecar-with-fewer-words.cha` | `%wor` records two words where the main tier has three | nothing |
| `word-timing-sidecar-with-extra-words.cha` | `%wor` records two words where the main tier has one | nothing |
| `wor-times-a-fragment-the-main-tier-does-not.cha` | `%wor` times a fragment, which is not a timed word | nothing |
| `wor-times-a-fragment-before-a-marker.cha` | `%wor` times a fragment, as older aligners did, which shifts its `xxx` onto a word | nothing |
| `untranscribed-slot-of-another-kind.cha` | `%wor` writes `xxx` where the main tier has `yyy` | nothing |
| `ambiguous-unintelligible-slot.cha` | `%wor` writes one `xxx` of a run of two | nothing |
| `unmatched-unintelligible-slot.cha` | `%wor` writes an `xxx` between two words where the main tier has none | nothing |
| `unmatched-trailing-unintelligible-slot.cha` | `%wor` writes an `xxx` after the last word where the main tier has none | nothing |
| `wor-fits-the-main-tier-word-for-word.cha` | `%wor` records each timed word | nothing |
| `wor-leaves-out-fragments-nonwords-and-omissions.cha` | Fragments, nonwords and omissions are not timed | nothing |
