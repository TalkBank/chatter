# Design: a diagnostic holds a location, never source text

**Status:** Approved 2026-12-10 and implemented; results below
**Last modified:** {{git-dates:page}}

A `ParseError` can carry an `ErrorContext` whose `source_text` is any
string. Most reporting sites pass the whole document, so a file with N such
findings holds N copies of itself. This page records why, what the existing
diagnostic crates offer, which parts of Chatter's hand-written diagnostic
layer they can replace and which they cannot, and what will show that the
change works.

## What failed, measured

Peak memory of `chatter validate` on files of one line repeated. If each
finding copies the file, memory grows with the square of the length, so
doubling the file roughly quadruples it:

| Line repeated | 2,500 lines | 5,000 | 10,000 | Growth |
|---|---|---|---|---|
| `hello there .` (valid), 0.39.0 | 35 MB | 57 MB | 91 MB | linear |
| `<hello there> .` (E342), 0.39.0 | 199 MB | 617 MB | 2,314 MB | quadratic |
| `[/] hello there .` (E759), development | 197 MB | 682 MB | 2,436 MB | quadratic |
| `[/] hello there .`, 0.39.0 (E316, a fragment) | 39 MB | 60 MB | 105 MB | linear |

The defect is in the type. `ErrorContext::new` takes `impl Into<String>`, so
nothing tells a quote from the whole document. A census on 2026-12-10 found
155 production sites building a context: 80 pass the whole parse input once
per finding, 4 once per parse, 1 a whole rendered CHAT text per finding, 46 a
fragment, 24 an empty string or a fixed label.

The copies are not read. Every production renderer goes through
`SourceDiagnostic`, which `enhance::project` cuts from the diagnostic's
location and labels and the one full source; it never reads `ErrorContext`.
The LSP, the JSON records and BA3 use only code, message and location. `found`
has no production reader. The only production readers are the fragment sink,
which rewrites the context after relocating, and the desktop's IPC event,
which serializes each diagnostic whole to a frontend that never reads the
copy.

## Defects found in the hand-written display layer

The census of consumers (2026-12-10) found these, beyond the copies:

- **Tabs misalign on every line after the first of a snippet (measured).**
  `chat_formatting.rs:107` places tab stops by a running count that never
  resets at a newline. The E705 example renders `*CHI:` followed by three
  spaces and the next line's `%mor:` followed by four, so the tiers no longer
  line up.
- Every snippet is labelled `input`, never the file's name.
- The TUI places its caret by bytes, not display width, applies underline
  styling one marker late, runs the display mapping a second time (so the
  codes meant to show raw control characters never do), and ignores secondary
  labels. Read in the code, not run.
- Three routes compute a line number: the indexed `SourceIndex` and two that
  scan the text each time; the LSP splits lines with its own copy of the rule.
- `RebasedErrorSink` has no production user.

No document records why this layer was written by hand. The one evaluation,
`miette vs ariadne` (2026-04), compared two renderers and kept miette.

## Prior work, read 2026-12-10

| Crate | Version | What it provides | Fit |
|---|---|---|---|
| miette | 7.6.0, in use | `Diagnostic` trait with labels; source attached per report (`Report::with_source_code`, `NamedSource`); `SourceCode` trait | The trait docs invite "indexes into centralized `SourceMap`-like types". Its built-in `SourceCode` for `str` scans from byte 0 to the span on every read (`source_impls.rs`, `context_info`), so N findings rendered from a whole file cost N × file time unless the source is indexed. |
| codespan-reporting | 0.13.1 | `Diagnostic` of labels with a file id and byte range; `Files` trait; `SimpleFile` stores the source and its line starts once | The model is the target model. Its `line_starts` splits on `\n` only (`files.rs:274`). |
| ariadne | 0.6.0 | Report builder; sources cached by id | Same model as codespan; already compared in the 2026-04 evaluation. |
| annotate-snippets | 0.12.18 | rustc's renderer; takes an already cut snippet with its first line number | The caller cuts the window, as Chatter does now. |
| line-index | 0.1.2 | rust-analyzer's offset to line and column index, UTF-8 and UTF-16 | Splits on `\n` only (`lib.rs:301`). |

The model every one of them shares is the decision: a diagnostic is a
location and labels, and the source is attached once when it is shown.
Chatter's own `SourceDiagnostic` already follows it.

What none of them provides, and so stays Chatter's own, with the reason:

- **The line index.** CHAT files arrive with LF, CRLF and bare CR line ends,
  and Chatter must point at the right line in a file it flags for its line
  ends. `SourceIndex` counts all three, as miette's renderer does;
  codespan's `line_starts` and `line-index` count only LF and would number a
  CR file's lines wrongly. One index stays, and it becomes the only one.
- **The CHAT display mapping.** Media bullets (`\u{0015}`) show as `•` and
  underline control pairs are removed before display, with every label
  projected into the mapped text. No general renderer knows these
  characters. It stays as one projection, run once, shared by the CLI, the
  desktop and the TUI.

Renderer: miette stays. It is already adopted, every candidate shares its
model, and switching would change every rendered output for no measured
gain.

## The design

1. **A diagnostic holds no source.** `ParseError` loses `context`, and
   `ErrorContext` is deleted, with `ParseError::from_source_span`, the
   builder's context methods (no production callers), `ParseError`'s own
   miette `source_code` (no production caller) and the fragment sink's
   context rewrite. No `ParseError` then has a field for source text, so the
   route by which 80 sites copied the document is gone by type. A message,
   suggestion or label is still any string; nothing but review stops a
   producer from quoting a whole document there.
2. **One source per file, attached at presentation, named.** The source
   index and the file's name travel together into rendering, so snippets
   say which file they come from.
3. **One line index.** `SourceIndex` is the only route from a byte offset to
   a line and column: the two scanning routes and the LSP's separate line
   split go through it. The LSP's UTF-16 column comes from the same index.
4. **One display projection.** The CHAT display mapping runs once per
   diagnostic and feeds miette, the desktop and the TUI. Tab stops restart
   at each line. The TUI draws from the projection instead of mapping the
   text again, which removes its double mapping and its byte-based caret.
5. **Dead parts go.** `RebasedErrorSink`, `found`, and the tests that assert
   the deleted context exists.

## Who is affected

| Role | Gains | Loses |
|---|---|---|
| End users of the CLI | memory proportional to the file; snippets name the file; aligned tiers | nothing |
| TUI users | the same snippet the CLI shows, raw control characters where a code needs them, a caret at the right column | its separate drawing code |
| LSP and VS Code | memory; one line rule shared with the CLI | nothing; it never read the context |
| Desktop app | smaller IPC events and exports; aligned tiers | an undeclared field its frontend never reads |
| BA3 | its retained refusals stop carrying copies | nothing |
| Rust API users (Rustling, `talkbank-tools`) | | `ErrorContext`, `ParseError.context`, the `context` argument of `ParseError::new`, `from_source_span`, the builder's context methods, `RebasedErrorSink`: breaking, in the CHANGELOG |
| Model JSON | | `ParseError.context` and `$defs/ErrorContext` leave the schema. A document written by an earlier version that still carries `context` is read and the field ignored, as a stored `severity` already is (this page first said such a document would be refused; reading showed `ParseError` has never refused unknown fields, and ignoring keeps older exports readable) |

Two findings have no document behind them: a control character found in a
model imported from JSON, and a diagnostic whose span could not be
translated. Both keep their message, which names the problem; that is
already all any renderer shows for an unlocated finding.

## Evidence that it works

1. **Memory.** The probe files above at 2,500, 5,000 and 10,000 lines on the
   new build: every kind must grow linearly with the file, close to the valid
   file at the same length. The probe script is kept in `scripts/`.
2. **Unchanged findings.** The authored examples and their harnesses, the
   CHECK parity campaign and the presentation corpus report the same codes
   and places.
3. **The display defects.** A rendered E705 snippet keeps its tiers aligned
   on every line; a snippet names its file. These are failures that
   happened, so each gets a rendering check.
4. **What was removed** (types, sites, routes, tests) is counted and
   reported with the change.

## Breaking changes, in full

Removed from the Rust API:

- `ErrorContext`, `SourceExcerptError`, the `ParseError.context` field,
  `ParseError::from_source_span`, and the builder's `context` and
  `context_from_source`.
- `RebasedErrorSink`.
- `LineColumn::of_offset`, `DiagnosticLocation::from_offset_in_source`,
  `DiagnosticLocation::from_offsets_in_source` and `SourceLocationError`:
  build a `SourceIndex` and use `position_of`.
- `ClanLocationError::Unlocated`; the CLI's unused `TerminalErrorSink`.
- `enhance_errors_with_index`: use `enhance_errors_with_source`, or a
  source owner's `display()`.
- `SourceDiagnostic::named` is no longer public: only a source owner names
  a diagnostic.
- The miette `Diagnostic` implementations of `ParseError` and
  `SourceDiagnostic`.

Changed:

- `ParseError::new(code, location, message)` takes three arguments.
- `render_text_diagnostics` and `render_text_and_ansi_diagnostics` take
  only the findings, an iterator of `NamedDiagnostic`; the name comes with
  each finding. `render_error_with_miette` takes a `&NamedDiagnostic`.
- `enhance_errors_with_source(errors, source, name)` takes the file's
  `SourceName`, and every display iterator (`DisplayDiagnostics`,
  `OwnedDisplayDiagnostics`) yields `NamedDiagnostic`.
- `SourceDiagnostics::new`, `OwnedDisplayDiagnostics::from_attempt` and the
  transform's `FailedAttempt::Validation { source }` take or hold a
  `NamedSource` instead of a `String`.
- `LineMap` keeps each line's start and content end (terminator excluded),
  so `SourceIndex::line(row)`, `line_containing(offset)` and
  `lines_through(first, offset)` return the splitter's `PhysicalLine`s.
- `resolve_clan_location(position: LineColumn, source)` takes an admitted
  position instead of a `DiagnosticLocation`.

Added: `SourceName`, `NamedSource` (a text and its name, paired where the
text is read), `NamedDiagnostic`, `IndexedSource` (an owned source and its
line map, built once on first use), `DiagnosticContext::lines` and
`ContextLine`, and the public `PhysicalLines` and `PhysicalLine`.

JSON: the schema drops `ParseError.context` and `$defs/ErrorContext`;
reading a document that still has `context` ignores the field.

## Results, 2026-12-10

1. **Memory.** `scripts/diagnostic_memory_probe.py` on the new (debug)
   build, peak resident memory:

   | Line repeated | 2,500 lines | 5,000 | 10,000 | Growth for 4x lines |
   |---|---|---|---|---|
   | `hello there .` (valid) | 41 MB | 54 MB | 82 MB | x2.0 |
   | `<hello there> .` (E342) | 44 MB | 63 MB | 101 MB | x2.3 |
   | `[/] hello there .` (E759) | 42 MB | 57 MB | 88 MB | x2.1 |

   The same probe on the installed 0.39.0 gave 2,419 MB for 10,000 E342
   lines (x11.5 for 4x lines). Every kind now grows linearly and stays
   within 25% of the valid file.
2. **Unchanged findings.** The test suites of the model, both parsers, the
   parser tests (authored examples, CHECK parity manifest, presentation
   corpus), transform, LSP and CLI pass. Fourteen snapshot files of whole
   `ParseError` values changed, and in each the only difference is the
   removed `context` block: no code, location or message moved.
3. **The display defects.** `alignment_snippet_keeps_tiers_aligned_and_names_its_file`
   renders the authored E705 example and checks that `*CHI:` and `%mor:`
   content start at the same column and that the header names the file;
   `tab_stops_restart_at_every_line_terminator` and
   `context_lines_carry_each_lines_part_of_the_span` check the projection
   the TUI now draws from, with LF, CRLF and CR. The presentation corpus's
   own oracle had restated the old tab rule and now counts from the line.
4. **Removed.** The `ErrorContext` and `SourceExcerptError` types and their
   file; `RebasedErrorSink` and its file; `ParseError::from_source_span`,
   the builder's two context methods and `ParseError`'s `source_code`; the
   `context` argument at 192 `ParseError::new` sites; about 30 parameters
   and 35 locals that only fed contexts; three dead accessors;
   `LineColumn::of_offset`, the two `*_in_source` constructors and
   `SourceLocationError`; the LSP's own line splitter; the TUI's second
   mapping pass (`process_source_line_for_display`). Rust code: about 870
   lines added and 2,290 removed. Tests: six deleted (they asserted the
   context existed, or that two location constructors agreed) and three
   added (the display checks above).
5. **Review fixes.** The independent review found that `ParseError` was
   still a miette `Diagnostic`, an unnamed second route to rendering; the
   impl is deleted and `NamedDiagnostic` reads the four fields itself. The
   unused `TerminalErrorSink`, which built a whole-file index for every
   streamed error, is deleted. `resolve_clan_location` takes an admitted
   `LineColumn`, so its offset branch, its `Unlocated` refusal and three
   tests go; the desktop computes a missing position at its own edge.
6. **Design points 2 and 3, finished the same day.**
   - Point 2: a source and its name are paired once, as a `NamedSource`,
     where the file is read (the validation worker's `ReadTranscript`).
     `SourceDiagnostics` and `OwnedDisplayDiagnostics` own an
     `IndexedSource<NamedSource>` and read the name from it, every display
     iterator yields `NamedDiagnostic`, and `SourceDiagnostic::named` is
     private, so a renderer cannot attach a name: the two render functions
     and the desktop's `frontend_errors` lost their name or path argument.
   - Point 3: the LSP has no line table of its own. `LineIndex` wraps the
     model's `SourceIndex`, and `SourceCoordinates` is an
     `IndexedSource<Arc<str>>`. Hover, on-type formatting, the speaker
     filter and selection range read lines from the revision's index
     instead of splitting the document again per request (two
     whole-document scans per hover, one per typed `:`, one `Vec` of lines
     per filter and per selection request). The one scan left resolves an
     edit position inside a text being edited, which has no index; it uses
     the same splitter and allocates nothing. Hover and selection range
     convert columns on one line with `byte_in_line` and `utf16_width`, so
     the standalone `offset_to_position` and `position_to_offset` (which
     now build an index per call) have no production caller; tests use
     them. `enhance.rs` reads the
     content end from the index instead of stripping a terminator itself.
   - Removed: `enhance_errors_with_index`; the public `named`; the name
     parameters above; the LSP's `lines.rs`, `ProtocolLine`, `LineLayout`,
     `LineExtent` and its own line-start table; the model's
     `SourceGeometry` and `IndexedLine` (a second view of the same map);
     the hand-made lazy index in `DisplayDiagnostics` (now an
     `IndexedSource<&str>`); `OwnedSourceIndex` as a separate type; the
     name fields of two owners; four unused accessors; the manual
     terminator strip; and an LSP test that compared one conversion with
     itself. Rust lines are about even (645 added, 640 removed): the model
     gained `NamedSource`, `IndexedSource`, three `SourceIndex` methods and
     a test that checks them against the splitter.
   - The limit, stated plainly: `NamedSource::new(name, text)` and
     `enhance_errors_with_source(errors, text, name)` are public, so a
     caller can still pair a text with the wrong name at that one call. The
     pairing is now one line at each place a text is read (the worker, the
     CLI's pipeline-failure report, alignment show), and nothing after it
     can re-pair. Closing that line too would need a constructor that reads
     the file itself (`NamedSource::read(path)`) and every read site moved
     onto it.
7. **Not done, owed.**
   - `ChatTextProcessor` carries three `usize` counters in three units
     (source bytes, misnamed `char_pos`; display bytes; characters in the
     line): each is owed its own type.
   - The TUI's drawing is read from code, not run (it needs a terminal), and
     it draws only the primary span, not the secondary labels miette shows.
   - `LineMap` is still public with its own constructor, so `clean.rs` and
     one test build a map that nothing ties to the source they query it
     with; it is owed a move behind `SourceIndex`.
