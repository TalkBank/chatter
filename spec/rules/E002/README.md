# E002: Test error

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E002/README.md)

E002 is a sentinel for Chatter's own tests of how diagnostics are reported. It is never a judgment of a transcript, and a run on CHAT input never reports it.

## The rule

- No CHAT input reports E002.

## Why

The reporting code needs a code that no rule owns, so a test can push one through output and audit records without depending on any real rule. Its tests are outside the example corpus: `crates/chatter/src/output.rs` and `crates/chatter/src/commands/validate/audit_reporter.rs` use it as the reporting sentinel.

## Examples

No CHAT input reaches this code, so the table is empty.

| File | What it shows | Must report |
| --- | --- | --- |
