# E605: Unsupported dependent tier

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E605/README.md)

A dependent tier is a standard one (`%mor`, `%gra`, `%com` and the rest)
or a user-defined one, whose name begins with `x` (`%xtrial2`). Chatter
reports E605 for any other name, including retired standard tiers
(`%trn`, `%grt`, `%tra`, `%umor`). A user-defined tier's content is not
checked, and its name may be of any length.

## The rule

- A dependent tier's name is a standard tier's, or begins with `x`.
- Retired tier names are not standard any more.

## Why

Tools act on a standard tier's content and leave a user tier alone. A
tier that is neither would be guessed at, or silently ignored. By an existing maintainer ruling on retired and nonstandard tier names. CLAN CHECK rejects the unknown names (its error 17,
and a hard stop for a name over eight letters) and accepts `%grt`,
`%tra` and the retired `%trn` holding morphology; Chatter is stricter
there.

CHAT manual:
[Dependent Tiers](https://talkbank.org/0info/manuals/CHAT.html#DependentTiers),
[User-Defined Tiers](https://talkbank.org/0info/manuals/CHAT.html#User_Defined_Tiers).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `unknown-tier.cha` | `%foo` | E605 line 7 |
| `long-unknown-tier.cha` | `%zabcdefgh` | E605 line 7 |
| `retired-trn-morphology.cha` | `%trn` holding morphology | E605 line 7 |
| `retired-trn-free-text.cha` | `%trn` holding free text | E605 line 7 |
| `retired-grt.cha` | `%grt` | E605 line 7 |
| `retired-tra.cha` | `%tra` | E605 line 7 |
| `retired-umor.cha` | `%umor` | E605 line 7 |
| `mor-tier.cha` | `%mor` | nothing |
| `x-prefixed-tier.cha` | `%xfoo` | nothing |
| `x-trn-tier.cha` | `%xtrn` holding morphology | nothing |
| `x-tier-with-digit.cha` | `%xtrial2` | nothing |
| `x-tier-eight-letters.cha` | `%xabcdefg` | nothing |
| `x-tier-nine-letters.cha` | `%xabcdefgh` | nothing |
