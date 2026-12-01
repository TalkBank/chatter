# E768: @Media filename cannot be written and read back

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/rules/E768/README.md)

E768 reports a `@Media` filename that cannot survive a round trip through the header, such as one holding the comma that ends the filename. A `.cha` file cannot carry such a name, since its own `@Media` line would not parse; the rule fires for a model built from JSON, and `media_filename_from_json_is_reported` in `talkbank-transform`'s tests reaches it. A quoted remote URL may hold a comma.

## The rule

- A `@Media` filename is one that the header can write and read back unchanged.

## Why

A filename that changes on the way through the header names a different file. No transcript can carry one, so it is tested from JSON, not by a transcript example.

## Examples

No CHAT input reaches this code, so the table is empty.

| File | What it shows | Must report |
| --- | --- | --- |
