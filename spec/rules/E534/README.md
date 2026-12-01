# E534: Unsupported @Options value

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E534/README.md)

`@Options` lists flags that change how a transcript is read. Chatter
supports two: `CA` and `NoAlign`, in either order. Chatter reports E534
for any other value, even beside a supported one.

## The rule

- Each `@Options` value is `CA` or `NoAlign`.

## Why

An option changes how every line is read, so an unknown one leaves the
transcript's reading unknown, and a misspelling would otherwise be
silently ignored. This is Chatter's decision, and CLAN CHECK rejects the
same headers (its errors 11 and 103).

CHAT manual:
[Options Header](https://talkbank.org/0info/manuals/CHAT.html#Options_Header).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `unknown-option.cha` | `@Options: badoption` | E534 line 5 |
| `unsupported-after-supported.cha` | `@Options: CA, IPA`, the second unsupported | E534 line 5 |
| `two-supported-options.cha` | `@Options: CA, NoAlign` | nothing |
| `two-supported-options-reversed.cha` | `@Options: NoAlign, CA` | nothing |
