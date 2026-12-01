# E365: Malformed tier content

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E365/README.md)

E365 named a tier whose content matched no known structure. No CHAT input reaches it: a `%pho` tier is free phonetic text, so asterisks there are content, and other tiers report their own faults.

## The rule

- No transcript reports E365.

## Why

Free-text tiers carry what the transcriber wrote. CLAN CHECK accepts the same file.

CHAT manual:
[Phonology Tier](https://talkbank.org/0info/manuals/CHAT.html#Phonology_Tier).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `asterisks-on-a-pho-tier.cha` | Asterisks on a `%pho` tier | nothing |
