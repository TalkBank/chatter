# E258: Consecutive commas

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E258/README.md)

Chatter reports E258 at a comma that directly follows another comma with no content between them, on the main tier or inside a group. Comments, user-defined tiers and other dependent tiers are opaque to this rule.

## The rule

- A comma is never directly followed by another comma.

## Why

CHAT uses one comma for a syntactic break; two in a row are not a stronger break. CLAN CHECK rejects the same files (its errors 107 and 156) and accepts the controls.

CHAT manual:
[Comma](https://talkbank.org/0info/manuals/CHAT.html#Comma), [Separators](https://talkbank.org/0info/manuals/CHAT.html#Separators).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-second-comma-is-still-invalid-but-its-recovered-carrier-ca.cha` | A second comma is still invalid but its recovered carrier cannot be repaired | E316 line 6; E258 line 6 |
| `a-single-comma-does-not-become-duplicate-punctuation-during.cha` | A single comma does not become duplicate punctuation during recovery | E316 line 6 |
| `a-single-syntactic-break-comma-is-legal.cha` | A single syntactic-break comma is legal | nothing |
| `consecutive-commas-beside-independent-punctuation-and-spacin.cha` | Consecutive commas beside independent punctuation and spacing findings | E258 line 6; E769 line 6; E259 line 6; E259 line 6; E749 line 6; E751 line 6; E757 line 6; E764 line 6; E765 line 6; E776 line 6 |
| `malformed-grammar-tier-content-is-not-a-main-tier-comma-sequ.cha` | Malformed grammar-tier content is not a main-tier comma sequence | E316 line 8; E316 line 8 |
| `opaque-comment-text-does-not-contain-main-tier-separators.cha` | Opaque comment text does not contain main-tier separators | nothing |
| `single-comma-within-the-same-annotated-group.cha` | Single comma within the same annotated group | nothing |
| `three-commas-require-two-distinct-deletions.cha` | Three commas require two distinct deletions | E258 line 6; E258 line 6 |
| `three-commas-within-an-annotated-group.cha` | Three commas within an annotated group | E258 line 6; E258 line 6 |
| `two-adjacent-commas.cha` | Two adjacent commas | E258 line 6 |
| `user-defined-tier-punctuation-remains-opaque.cha` | User-defined tier punctuation remains opaque | nothing |
