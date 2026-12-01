# W111: Standard tier commented out with x

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/W111/README.md)

An `x`-prefixed tier label is user-defined, so its content goes unchecked. Chatter warns with W111 when removing the leading `x` characters from a label, ignoring letter case, gives a standard tier name, as in `%xmor`, `%xxgra` or `%xphosyl`: the tier was probably commented out. The tier stays user-defined and is not parsed, renamed or repaired. Names that only resemble a standard one, such as `%xmor2`, are not reported.

## The rule

- A tier meant to be a standard tier uses its standard label.

## Why

A commented-out standard tier escapes the checks its content would get, and often is a tier someone forgot to restore. W111 is a warning: it does not make the file invalid. CLAN CHECK accepts these files.

CHAT manual:
[User Defined Tiers](https://talkbank.org/0info/manuals/CHAT.html#User_Defined_Tiers), [Dependent Tiers](https://talkbank.org/0info/manuals/CHAT.html#DependentTiers).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `standard-annotation-labels-commented-out-with-x.cha` | Standard annotation labels commented out with x | W111 line 7; W111 line 8; W111 line 9 |
| `canonical-phon-labels-commented-out-with-x.cha` | Canonical Phon labels commented out with x | W111 line 7; W111 line 8; W111 line 9; W111 line 10 |
| `letter-case-and-repeated-x-prefixes-do-not-conceal-the-stand.cha` | Letter case and repeated x prefixes do not conceal the standard label | W111 line 7; W111 line 8; W111 line 9 |
| `distinct-custom-names-do-not-resemble-standard-labels.cha` | Distinct custom names do not resemble standard labels | nothing |
| `canonical-descriptive-annotation-is-not-commented-out.cha` | A canonical descriptive annotation is not commented out | nothing |
| `an-empty-commented-out-tier-retains-both-independent-finding.cha` | An empty commented-out tier keeps both independent findings | W111 line 7; E756 line 7 |
