# E372: Nested quotation

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E372/README.md)

A quotation “...” is a container of quoted material. Chatter reports E372 once for each quotation inside another, at any depth and through any container: a retrace group, a phonological group, a sign group or an annotated quotation. Two quotations side by side are legal.

## The rule

- A quotation contains no other quotation, however deeply enclosed.

## Why

A quotation is a container, and the same container inside it has no CHAT meaning. The CHAT manual introduces the quotation marks and states no nesting rule; this is Chatter's structural rule. CLAN CHECK accepts these files; Chatter is stricter.

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `nested-quotation.cha` | A quotation inside a quotation, beside two legal quotations side by side | E372 line 7 |
| `nesting-below-a-retrace.cha` | Nesting below a retrace | E372 line 6 |
| `nesting-below-a-phonological-group.cha` | Nesting below a phonological group | E372 line 6 |
| `the-outer-quotation-is-itself-inside-a-container.cha` | The outer quotation is itself inside a container | E372 line 6 |
| `the-inner-quotation-carries-its-own-annotation.cha` | The inner quotation carries its own annotation | E372 line 6 |
