# talkbank-language-audit

**Status:** Experimental
**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/crates/talkbank-language-audit/README.md)

The language audit behind [`chatter-languages`](../chatter-languages/): are a
CHAT transcript's language labels what its words are?

`audit_transcript(&ErrorFreeSourceChat, &dyn DetectorFamily)` groups each
utterance's words into runs with one resolved language, maps the file's
`@Languages` declaration onto the detector once, and runs three checks (the
unmarked lines against the primary language, against every language the
detector knows, and each marked run against its mark). Every check ends in a
typed finding or a typed abstention. The detector is a trait object, so the
verdict policy is tested against an authored double; `LinguaDetectors` is the
real implementation over the [`lingua`](https://crates.io/crates/lingua) crate.

Linking this crate links lingua's compiled-in language models (about 210 MB),
which is why it is a crate of its own: nothing else in the workspace depends
on it except the `chatter-languages` binary. Not published.

Design, thresholds and their measurements:
[Language Audit architecture](../../book/src/architecture/language-audit.md).
