# chatter-languages

**Status:** Experimental
**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/crates/chatter-languages/README.md)

`chatter-languages` audits CHAT transcripts' language labels: it compares the
language each word is labelled with (its `@s` mark, an enclosing span, a
`[- code]` precode, or the primary `@Languages` language) against what a
language detector says the words are, and reports transcripts where they
disagree, such as a reversed `@Languages` order. It reads only.

```bash
chatter-languages corpus/
chatter-languages corpus/ --format json --jobs 8 > languages.jsonl
```

It is its own program, released beside `chatter`, because the detector (the
[`lingua`](https://crates.io/crates/lingua) crate) compiles a model for each
language into the binary: about 216 MB, where `chatter` is about 33 MB.

- User guide: [Language Audit](../../book/src/chatter/user-guide/language-audit.md)
- Design: [Language Audit architecture](../../book/src/architecture/language-audit.md)
- The audit itself is the [`talkbank-language-audit`](../talkbank-language-audit/) library.

Exit status: 0 when every file was audited, whatever it found; 1 when a file
could not be audited or output could not be written; 2 for invalid
arguments; 3 for a tool fault.
