# E391: Replacement holding untranscribed material

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E391/README.md)

A replacement `[: text]` gives the standard form of what was said. Chatter reports E391 when the replacing text is or holds `xxx`, `yyy` or `www`.

## The rule

- The replacing text holds no untranscribed marker.

## Why

A replacement exists to give MOR an analysable form, and untranscribed material is by definition not analysable. CLAN CHECK rejects the same files (its error 158) and accepts the controls.

CHAT manual:
[Untranscribed Material](https://talkbank.org/0info/manuals/CHAT.html#UntranscribedMaterial_Code), [Replacement](https://talkbank.org/0info/manuals/CHAT.html#Replacement_Scope).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `a-replacement-holding-untranscribed-material.cha` | A replacement holding untranscribed material | E391 line 6 |
| `untranscribed-material-on-its-own.cha` | Untranscribed material on its own | nothing |
| `a-replacement-of-xxx.cha` | `helo [: xxx]`: a replacement that is untranscribed | E391 line 6 |
