# Panic audit: talkbank-parser-re2c

**Status:** Reference
**Last updated:** [Git history](https://github.com/TalkBank/chatter/commits/main/docs/panic-audit/talkbank-parser-re2c.md)

See [shared policy](README.md) for enforcement and verification limits.
The package inherits workspace lints but also has module-level allowances.

## Generated lexer

The generated DFA lexer is the separate package
[talkbank-lexer-re2c](talkbank-lexer-re2c.md); its allowances are reviewed
there. This package only re-exports the lexer's modules.

## Other allowances

Conversion modules `headers.rs`, `items.rs`, `text_tiers.rs` and
`tiers.rs` allow `unreachable`, `unwrap_used` and `expect_used`;
`words.rs` allows `expect_used`. Inspect these broad permissions with
their actual calls. They do not establish that every permitted panic is
necessary or justified. Historical retrace/annotation examples are not a
current exception inventory.

Fixture loading lives only in the integration target's `fixture_utils` module.
Its nonempty fixture type refuses unavailable or empty files before exposing
entries, and the requesting test reports that refusal as a failure. The former
public `tests_support` module and its production panic allowance are removed.

Build-script allowances and test-only attributes are separate from runtime
parser guarantees. This guide supplies no new lint or panic-freedom receipt.
