# Panic audit: talkbank-lexer-re2c

**Status:** Reference
**Last updated:** [Git history](https://github.com/TalkBank/chatter/commits/main/docs/panic-audit/talkbank-lexer-re2c.md)

See [shared policy](README.md) for enforcement and verification limits.
The package inherits workspace lints but also has module-level allowances.
It was split out of [talkbank-parser-re2c](talkbank-parser-re2c.md) so the
generated DFA compiles apart from the parser; the allowances moved with it
unchanged.

## Generated lexer

The [lexer module](../../crates/talkbank-lexer-re2c/src/lib.rs) allows
a scoped `panic` around the included DFA, for the generator's hard fault on
a corrupt numeric state, and the generator's style lints.
That fault is described as unreachable by construction; that rationale is
not by itself proof over all lexer inputs.

Ordinary builds compile the committed vendored lexer from
`src/generated/lexer.rs`, included by path; they do not regenerate it.
[build.rs](../../crates/talkbank-lexer-re2c/build.rs) documents explicit
pinned-tool regeneration. Review the
generator and generated artifact together when changing this boundary.

Build-script allowances and test-only attributes are separate from runtime
lexer guarantees. This guide supplies no new lint or panic-freedom receipt.
