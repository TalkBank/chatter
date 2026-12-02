# E242: Unbalanced quotation marks

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E242/README.md)

A short quotation inside an utterance opens with `“` and closes with `”`. Chatter reports E242 for an opening mark with no closing partner, or a closing mark with no opening one, in the same utterance. Postcode labels such as `[+ "/]` are opaque text, not quotation marks.

## The rule

- Each `“` is closed by a later `”` in the same utterance, and each `”` closes an earlier `“`.
- Quotations may nest: a quotation inside a quotation is reported speech inside reported speech.

## Why

An unpaired quotation mark leaves the quoted stretch without an edge. CLAN CHECK rejects the same files (its errors 136 and 137) and accepts the controls. The directional marks pair unambiguously when quotations nest, and the manual states no nesting rule, so a nested quotation is legal, as CHECK accepts it (maintainer ruling of 2026-12-02, which retired E372).

CHAT manual:
[Quoted Utterance](https://talkbank.org/0info/manuals/CHAT.html#QuotedUtterance_Linker).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `an-opening-quotation-mark-never-closed.cha` | An opening quotation mark never closed | E242 line 6 |
| `a-closing-quotation-delimiter-without-an-opening-delimiter-i.cha` | A closing quotation mark without an opening one | E242 line 6 |
| `retracing-quoted-material-is-legal.cha` | Retracing quoted material | nothing |
| `a-quotation-nested-in-a-quotation.cha` | A quotation inside a quotation, beside two quotations side by side | nothing |
| `a-nested-quotation-below-a-retrace.cha` | A quotation nested below a retrace inside a quotation | nothing |
| `a-nested-quotation-below-a-phonological-group.cha` | A quotation nested below a phonological group inside a quotation | nothing |
| `a-nested-quotation-whose-outer-quotation-is-retraced.cha` | A nested quotation whose outer quotation is retraced | nothing |
| `a-nested-quotation-with-its-own-annotation.cha` | A nested quotation carrying its own annotation | nothing |
| `opening-like-postcode-is-not-a-quotation-delimiter.cha` | An opening-like postcode is not a quotation mark | nothing |
| `closing-like-postcode-is-not-a-quotation-terminator.cha` | A closing-like postcode is not a quotation terminator | nothing |
| `postcode-labels-do-not-establish-quotation-nesting.cha` | Postcode labels do not establish quotation nesting | nothing |
| `near-matching-postcode-text-is-still-an-opaque-label.cha` | Near-matching postcode text is still an opaque label | nothing |
