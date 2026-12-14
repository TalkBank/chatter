# E315: Control character

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E315/README.md)

CHAT uses a few control characters: the tab, the bullet delimiter and the underline pair. Chatter reports E315 for any other, on a main tier or a dependent tier, the legacy italic markers included; no tier is exempt.

## The rule

- The only control characters are the tab, the bullet delimiter and the underline pair.

## Why

Other control characters are invisible in most editors and mean nothing in CHAT. The maintainer ruled it illegal on 2026-12-02, and the CHAT manual is to be corrected to match. CLAN CHECK rejects most of these files (its errors 17, 48 and 102) and accepts the control character in a free-text tier; Chatter is stricter there.

CHAT manual:
[File Format](https://talkbank.org/0info/manuals/CHAT.html#File_Format).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-control-character-in-a-free-text-tier.cha` | A control character in a free-text tier | E315 line 7 |
| `a-c1-control-character-in-a-free-text-tier.cha` | A C1 control character (U+0085) in a free-text tier | E315 line 7 |
| `control-character-in-a-main-tier.cha` | A control character in a main-tier word | E315 line 6; E316 line 6 |
| `control-character-on-a-gra-like-tier.cha` | A gra-prefixed nonstandard tier cannot exempt a control character | E315 line 7; E605 line 7 |
| `control-character-on-a-mor-like-tier.cha` | A mor-prefixed nonstandard tier cannot exempt a control character | E315 line 7; E605 line 7 |
| `free-text-tiers-do-not-exempt-legacy-italic-markers.cha` | Free-text tiers do not exempt legacy italic markers | E315 line 7; E315 line 7; E315 line 7; E315 line 7 |
| `legacy-italic-markers-are-forbidden-in-main-tier-words.cha` | Legacy italic markers are forbidden in main-tier words | E315 line 6; E315 line 6; E315 line 6; E315 line 6; E316 line 6 |
| `underline-controls-across-transcript-payloads.cha` | Underlining in header text, the main tier and dependent text plus a timing bullet | nothing |
| `permitted-control-characters-control.cha` | Tabs, bullet delimiters and underline pairs are the control characters CHAT uses | nothing |
| `permitted-underline-pairs-remain-legal-in-free-text-tiers.cha` | Permitted underline pairs remain legal in free-text tiers | nothing |
| `underline-markers-remain-legal-in-main-tier-words.cha` | Underline markers remain legal in main-tier words | nothing |
