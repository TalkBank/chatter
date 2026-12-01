# E241: Misspelled untranscribed marker

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E241/README.md)

The untranscribed markers are `xxx` (unintelligible speech), `yyy` (unintelligible speech transcribed phonologically) and `www` (untranscribed material). Chatter reports E241 at a word spelled like one of them but shortened or miscased, such as `xx`, in ordinary or CA mode. Writing omission or shortening notation onto such a word does not repair it. Sound material that merely looks similar is not a marker spelling.

## The rule

- An untranscribed marker is spelled exactly `xxx`, `yyy` or `www`.

## Why

A misspelled marker is neither a word nor a marker, so programs that skip untranscribed material count it as speech. CLAN CHECK rejects the same files (its error 135) and accepts the controls.

CHAT manual:
[Untranscribed Material](https://talkbank.org/0info/manuals/CHAT.html#Untranscribed_Material).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `xx-for-untranscribed-speech.cha` | `xx` for untranscribed speech | E241 line 6 |
| `xx-in-ca-mode.cha` | `xx` in CA mode | E241 line 7 |
| `xx-before-an-utterance-with-a-broken-mor-tier.cha` | `xx` in a clean utterance before one whose `%mor` tier is broken: each is reported on its own | E241 line 6; E316 line 8 |
| `canonical-markers-with-unchanged-comment-text.cha` | Canonical markers with unchanged comment text | nothing |
| `shortened-and-miscased-markers-across-all-three-categories.cha` | Shortened and miscased markers across all three categories | E241 line 6; E241 line 6; E241 line 6; E241 line 6; E241 line 6; E241 line 6 |
| `omission-and-shortening-retain-their-structural-notation.cha` | Omission and shortening notation does not repair a misspelled marker | E241 line 6; E209 line 6; E241 line 6 |
| `sound-material-is-not-marker-spelling.cha` | Sound material is not marker spelling | nothing |
