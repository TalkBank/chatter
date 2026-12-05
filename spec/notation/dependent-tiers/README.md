# Dependent tiers of text and codes

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/notation/dependent-tiers/README.md)

A dependent tier is a line starting with `%` under an utterance. It says
something about that utterance: what was going on, who was addressed, how
it was meant, what it means in another language, or a project's own codes.
Most tiers on this page hold whole-utterance text or codes. Model
pronunciations and sign tiers are structured. Their alignment positions
depend on the notation used in the utterance.

## How to write them

| Tier | Holds |
| --- | --- |
| `%act`, `%sit`, `%exp` | the action, the situation, an explanation |
| `%par`, `%fac`, `%int`, `%gpx` | paralinguistic behaviour, facial gesture, intonation, gesture and position |
| `%cod`, `%err`, `%spa`, `%coh`, `%def` | general codes, error codes, speech acts, cohesion, definitions |
| `%alt`, `%flo`, `%ort`, `%mod` | an alternative transcription, the flowing version, the orthography, the model pronunciation |
| `%eng`, `%gls` | an English translation, a gloss |
| `%add` | the addressee: a speaker code `@Participants` declares |
| `%sin` | the signs that go with the speech, `0` for none; a sign is any letters, digits and colons, so one may itself begin with `0` (`0GRAB`) |
| `%tim` | a time or range |
| `%x` and a label | a project's own tier, such as `%xgco`; it may hold a bullet |

A tier the CHAT manual does not define, and that does not start with
`%x`, is an error (E605). A tier's text may carry on onto continuation
lines that start with a tab; the model keeps each line break as one LF
whatever the file's line endings.

CHAT manual:
[Standard Dependent Tiers](https://talkbank.org/0info/manuals/CHAT.html#Standard_Dependent_Tiers),
[Action](https://talkbank.org/0info/manuals/CHAT.html#Action_Tier),
[Addressee](https://talkbank.org/0info/manuals/CHAT.html#Addressee_Tier),
[Sign](https://talkbank.org/0info/manuals/CHAT.html#Sign_Tier),
[Timing](https://talkbank.org/0info/manuals/CHAT.html#Timing_Tier),
[User-defined](https://talkbank.org/0info/manuals/CHAT.html#User_Tier).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `situation-tiers.cha` | `%act`, `%sit`, `%par`, `%fac`, `%exp` and `%int` | nothing |
| `coding-tiers.cha` | `%cod`, `%err`, `%spa`, `%coh`, `%gpx` and `%def` | nothing |
| `cohesion-arrow.cha` | `%coh: ref1->ref2`, a cohesion code holding an arrow (CLAN CHECK rejects it; see `spec/check-divergences.toml`) | nothing |
| `language-tiers.cha` | `%alt`, `%flo`, `%ort`, `%mod`, `%eng` and `%gls` | nothing |
| `addressee.cha` | `%add: MOT` | nothing |
| `one-utterance-with-distinct-alignment-populations.cha` | One utterance pairs a spoken pause in both IPA tiers, excludes it from sign and MOR positions, and expands a MOR clitic into an extra GRA chunk. The next utterance aligns an action marker to a sign slot. | nothing |
| `sign-groups-mix-zero-with-gesture-codes.cha` | A sign group contributes one position whether it contains a gesture or a no-gesture marker. Standalone no-gesture markers are individual positions. | nothing |
| `sign-tier.cha` | `%sin` with a sign, and with `0` | nothing |
| `sign-group.cha` | `〔this one〕` on the main tier and a group of two gestures, `〔g:toy:dpoint g:ball:dpoint〕`, on `%sin` | nothing |
| `sign-groups-around-a-zero.cha` | Two gesture groups with a separate no-gesture position between them | nothing |
| `time-tier.cha` | `%tim` holding a range | nothing |
| `user-defined-tier.cha` | `%xgco`, `%xpho` and `%xmor` as user-defined tiers | nothing |
| `x-tier-with-bullet.cha` | `%xs1` holding a bullet, under an utterance with no words (`0`) | nothing |
| `sign-beginning-with-zero.cha` | A `%sin` sign `0GRAB` beside `0` for no sign: the CHAT manual lets a `%sin` word be any alphanumeric characters and colons, and CLAN CHECK accepts it | nothing |
| `text-tiers-continued-on-further-lines.cha` | Each plain-text tier and a `%x` tier carried on by a continuation line | nothing |
| `angle-and-sign-groups.cha` | An annotated angle group contributes words to both domains. A following sign group contributes words to morphology and one position to sign. | nothing |
| `excluded-and-phonological-groups.cha` | An excluded angle group contributes sign positions only. A phonological group contributes morphology positions only. | nothing |
| `retrace-with-sign-group.cha` | Signs retain the retraced words and the action. Morphology follows the repair and the words inside the sign group. | nothing |
| `excluded-replacement-counts-in-spoken-tiers.cha` | The excluded replacement contributes neither original nor correction to morphology. Pronunciation and signs keep the produced slot. | nothing |
