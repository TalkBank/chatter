# Writing Error Specs, Quick Reference

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/docs/WRITING_ERROR_SPECS.md)

Use [Spec Workflow](../../book/src/contributing/spec-workflow.md#adding-an-error-example)
for the complete authoring and new-code bootstrap procedure, and
[Error Spec Format](ERROR_SPEC_FORMAT.md) for the format.

## Authoring sequence

1. Identify the rule and its existing code in `spec/codes/error-codes.toml`.
   For a new code, add its registry entry and follow the bootstrap sequence
   before writing Rust that references its generated variant.
2. Open the rule's directory, `spec/rules/E{NNN}/`. Its `README.md` begins
   `# E{NNN}: <title>`, explains the rule and why, and ends with the claim
   table `File | What it shows | Must report`.
3. Write each example as a complete standalone CHAT file in that directory,
   named for what it shows, and add its row to the table. Keep a valid
   control beside a focused failing example; a mistake's repair sits beside
   it, or in `fixed/` under the same name.
4. Justify every claim from the rule or a reviewed ruling, not merely from
   what the current implementation emits. Explain interactions with other
   codes in the page's prose.
5. Run `just examples` (both parsers) and `just examples-check` (the newest
   CLAN CHECK against every example the page calls valid). Adding or editing
   an example recompiles nothing.

`kind`, `status` and the rule profile belong to the code registry, never to
the page. A rule directory named for an unregistered code is refused, and so
is a row without a file or a `.cha` file without a row.

## Claims and diagnosis

- `nothing`: Chatter reports no diagnostic of any severity for the file.
- `E### line N; E### end of file`: each listed code must be reported at its
  place. Further diagnostics at a claimed place are tolerated; a diagnostic
  anywhere else fails the example.

If what Chatter reports contradicts the claim, investigate the rule, the file
and the implementation. Do not rewrite the claim or mark the code
unimplemented to make a test pass. An example a parser does not yet satisfy
goes in `spec/known-failures.toml`, with the reason and an owner.

A file is validated under its own stem, which filename-sensitive checks
(E531) compare against. Where the name under test cannot be a tracked file
name, `transcript-names.toml` in the directory gives it.

## Commands and acceptance

From the repository root, `just examples` checks every claim, and the
error-code gates in `just test` check that every code has a rule page and
that every implemented code is named by a held claim. Neither proves complete
CHAT coverage. Use the root guidance and
[Spec Workflow](../../book/src/contributing/spec-workflow.md) for
proportional verification. Do not create an unrelated temporary CHAT file as
a substitute for a committed example.
