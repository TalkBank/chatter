# W600: Alignment not checked

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/W600/README.md)

Chatter checks that an utterance's dependent tiers line up with its words (`%mor` with the words, `%gra` with `%mor`). When a tier that check needs cannot be parsed, the check cannot run, and Chatter reports W600 at the utterance to say so, beside the error on the tier itself.

## The rule

- When an alignment check cannot run, the utterance says so (W600), as a warning.

## Why

An alignment check that silently did not run would look like one that passed. W600 is unmodeled, not an invalidity: it records that Chatter did not check, and the unparsable tier's own error is what makes the file invalid. Until 2026-11-25 this note was E600, registered as an invalidity but emitted as a warning; the split gives each meaning its own code (ruling of 2026-11-25). CLAN CHECK rejects the doubled `%` (its error 17).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `doubled-percent-on-tier.cha` | `%%mor:`, an unparsable tier line, under its utterance | E324 line 7; W600 line 6 |
