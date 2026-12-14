# E556: A bracket in a free-text header

**Last modified:** 2026-12-14 05:51 EST

`@Situation`, `@Location`, `@Activities`, `@Bck`, `@Room Layout`,
`@Tape Location` and `@Transcriber` hold free description. A square or
curly bracket (`[`, `]`, `{`, `}`) anywhere in them is E556: in CHAT a
bracket begins a code, and the headers that take arbitrary bracketed
text are `@Comment` and `@Warning`. Move the note into an `@Comment`,
which keeps it exactly as written. Parentheses and angle brackets are
prose there and are not flagged.

CLAN CHECK rejects the same headers (its error 11, "Symbol is not
declared in the depfile", with 22, 23, 26 or 27 for an unmatched
bracket): each header's template in its depfile admits plain words, and
a bracketed token is a code it does not declare. CHECK's `@Situation`
template declares two codes, `["]` and `[?]`, and accepts them; Chatter
refuses them too, by the maintainer's ruling of 2026-12-09 to reject
brackets in these headers like CHECK, so that example is recorded as
stricter in `spec/check-divergences.toml`.

One diagnostic per header, at its first bracket.

| File | What it shows | Must report |
| --- | --- | --- |
| `a-bracket-in-each-free-text-header.cha` | Each of the seven headers with a bracket: glued, paired, curly, and each unmatched bracket alone | E556 line 6; E556 line 7; E556 line 8; E556 line 9; E556 line 10; E556 line 11; E556 line 12 |
| `situation-codes-check-declares.cha` | The two codes CHECK declares for `@Situation` | E556 line 6 |
| `notes-in-comment-and-warning.cha` | Bracketed notes in `@Comment` and `@Warning`; parentheses and angle brackets in `@Location` and `@Situation` | nothing |
