# Chatter Desktop

**Status:** Current
**Last modified:** {{git-dates:page}}

Chatter Desktop is a native graphical validation app for CHAT files, released
alongside the `chatter` CLI. Prefer the `chatter` CLI for scripted or batch
validation; use the desktop app when you want a standalone graphical validation
experience without a terminal.

## When to use Chatter Desktop

Chatter Desktop (`apps/chatter-desktop/`) is the right tool when you want to:

- Validate CHAT files through a graphical interface, no terminal required
- Drag and drop a file or folder and read errors with source snippets
- Work on the desktop without setting up a terminal workflow

**Related surfaces:**
- **Validate CHAT from the command line:** use `chatter validate`

This page documents the desktop surface:

- **Chatter Desktop** (`apps/chatter-desktop/`), the CHAT validation GUI

## Current status

- **Release contract:** released alongside the CLI in the public chatter release
- **Distribution:** ships in the coordinated chatter release alongside the CLI; also buildable from source (below)
- **Platforms:** macOS, Windows, and Linux

## Staying up to date

Chatter Desktop keeps itself current. When you launch it, it quietly checks
for a newer release; if one is available it asks whether to update, and on
your confirmation it downloads, installs, and restarts into the new version.
The app also checks every six hours while running. Use **Check for Updates…**
in the application menu to check immediately; a manual check reports when you
are current or when the check fails. Overlapping checks share one operation,
so repeated menu clicks do not start duplicate prompts or installations.

If a background check cannot reach the network, the app keeps working on the
installed version. A failed check is not evidence that the installed version
is current. Retry the menu command later or download an installer from the
release page. Export any results you want to retain before accepting an update:
installation relaunches the app, and the current results are not a saved session.
**About Chatter** shows the installed version and links to the project.

## Getting Started

### Install the released application

Open the [Chatter release page](https://github.com/TalkBank/chatter/releases/latest)
and choose the desktop installer for your platform, rather than a CLI archive:

| Platform | Desktop download | Installation |
| --- | --- | --- |
| macOS, Apple silicon | `Chatter-macos-apple-silicon.dmg` | Open the disk image and copy Chatter to Applications. |
| macOS, Intel | `Chatter-macos-intel.dmg` | Open the disk image and copy Chatter to Applications. |
| Windows | `Chatter-windows-setup.exe` | Run the installer. |
| Linux | `Chatter-linux-x86_64.deb` or `.AppImage` | Use the Debian package manager, or make the AppImage executable and launch it. |

The macOS application and disk image are signed and notarized by the release
pipeline. Windows installers currently lack Authenticode signing and may show
a SmartScreen warning. Verify that you downloaded the intended project release;
do not disable operating-system security globally to install it. Updater
signatures are separate from operating-system signing.

No Rust toolchain, Node.js, terminal, or separate CLI installation is needed to
use a released desktop app. CLAN is optional and needed only for **Open in CLAN**.

### A first validation session

1. Choose one `.cha` file or a folder. Folder validation includes subfolders.
2. Leave **Tree-sitter** selected. Keep optional roundtrip and strict-linker
   checks off unless you need them for this session.
3. Wait for completion; a blank problem list during discovery or processing
   does not certify the files.
4. Select a file with a diagnostic or processing failure, read its message,
   and use **Copy**, **Reveal**, or **Open in CLAN** as appropriate.
5. Edit the original transcript in your editor, save it, and **Re-validate**.
   Export results if you need a record before starting another target.

Validation does not edit or rename your transcripts. The desktop app is not a
CHAT editor or an automatic repair interface.

### Practice without touching research data

Download a copy of the [minimal reference transcript](https://raw.githubusercontent.com/TalkBank/chatter/v0.30.0/corpus/reference/edge-cases/empty-and-minimal.cha)
into a practice folder, or use `practice.cha` from the
[CLI tutorial](quick-start.md). The minimal example has no media dependency.

1. Choose that file in Chatter and wait for a completed valid result. A valid
   file without diagnostics need not appear in the problem tree.
2. In a separate plain-text editor, remove only the final period from the
   `*CHI:` utterance and save. Do not change the tab after the speaker label.
3. Return to Chatter and choose **Re-validate**. Expect an E305 diagnostic for
   the missing terminator; select the file to read it.
4. Restore the period in the editor, save and revalidate. The error should
   clear. Use **Export** if you want to retain a report before closing the app.

The app reads saved files, not unsaved editor buffers. If you want diagnostics
while typing, use the [editor integration](editor-integration.md) instead.
Passing this practice exercise demonstrates the format-check workflow, not the
accuracy of a real transcript's words, speakers or timing.

### Build from source

```bash
cd apps/chatter-desktop
npm ci
cargo tauri dev       # launches the app with hot reload
cargo tauri build     # produces a distributable app bundle
```

Use the repository's pinned Rust toolchain and the Node version used by its
desktop workflow. Linux also needs Tauri's native system dependencies. A
distributable updater-enabled build needs signing configuration; the two build
commands above are not a substitute for the coordinated release pipeline.
See [Desktop App Testing](../../contributing/desktop-testing.md) and
[CI and Release](../../contributing/ci-and-release.md).

## Using the App

### Opening files

Chatter validates **one target at a time**: a single `.cha` file or one folder.

Three ways to start validating:

1. **Choose File**: opens a file picker filtered to `.cha` files
2. **Choose Folder**: opens a folder picker; validates all `.cha` files recursively
3. **Drag and drop**: drag one `.cha` file or one folder onto the app window

Finish or cancel an open picker before selecting another target. If validation
starts while a picker is open, its later selection is ignored; it cannot replace
the running validation.

When idle, if you've previously validated a target, the drop zone shows
**"Last: corpus/reference/, Re-validate?"** as a clickable shortcut.

### Reading results

The main window has three areas:

```text
┌──────────────────────────────────────────────────────────────┐
│  [Choose File] [Choose Folder] or drag here  [System|Light|Dark] │
├──────────────────┬───────────────────────────────────────────┤
│ 3 FILES WITH     │  Filter by code… [All|Errors|Warnings]    │
│ ERRORS / 120     │                                           │
│                  │  ▾ [E302] Missing @End header              │
│  📁 corpus/      │  ┌───────────────────────┐                │
│    ✗ file1 (3)   │  │ 41 │ *CHI: hello .    │                │
│    ✗ file3 (1)   │  │ 42 │                   │                │
│                  │  │    │ ^                 │                │
│                  │  └───────────────────────┘                │
│                  │  💡 Add @End on the last line             │
│                  │  [Copy] [Open in CLAN]                    │
├──────────────────┴───────────────────────────────────────────┤
│  Progress: 45/120 │ 4 errors │ ~2m 30s remaining │ [Cancel]  │
└──────────────────────────────────────────────────────────────┘
```

- **File tree** (left), collapsible directory tree showing files with diagnostics
  (including warnings) or read, parse and roundtrip failures. Valid files without
  diagnostics are hidden to reduce clutter. A header shows "N files
  with errors / M total". Files are sorted alphabetically.

- **Error panel** (right), for the selected file, shows each error with its
  code in `[E001]` format, severity color, message, source snippet with caret
  underlines, and multi-span labels for complex errors (e.g., alignment
  mismatches across tiers). CHAT-specific formatting is handled: tabs expanded
  to 8-column boundaries, `\x15` bullets rendered as `•`, underline markers
  shown as styled underlined text. Suggestions prefixed with 💡.

- **Status bar** (bottom), streaming progress during validation, ETA after 5+
  files, total error count, and action buttons.

### Filtering errors

A compact filter bar appears above the error cards when a file has diagnostics:

- **Code filter**: a case-insensitive substring match on the code. For example,
  "E7" selects codes containing those characters; it is not an alignment-category
  filter. Use the severity toggle to select warnings.
- **Severity toggle**: switch between All / Errors / Warnings

The file header updates to show filtered vs. total count (e.g., "3 errors (7 total)").

### Collapsible error cards

Each error card has a clickable header that toggles between expanded and
collapsed view. Collapsed cards show only the error code and first line of the
message. When the current filter shows 5 or more diagnostics, an **Expand All / Collapse All**
button appears.

### Validation settings

A **⚙ Settings** popover next to the file picker exposes the same knobs the
CLI's flags do, since both surfaces build the same underlying validation
config:

| Setting | Equivalent CLI flag | Default |
|---------|---------------------|---------|
| Roundtrip check | `--roundtrip` | Off |
| Parser | `--parser tree-sitter\|re2c` | Tree-sitter |
| Strict cross-utterance linkers | `--strict-linkers` | Off |
| Parallel jobs (at least 1) | `--jobs N` | All CPUs |

Settings are disabled while a validation run is in progress and apply to the
next run (including Re-validate).

**Parallel jobs** takes a whole number of at least 1, or empty for all CPUs.
Anything else (`0`, `1.5`, a negative number) is not taken: the field says so,
and that the next run uses the last valid value. The backend refuses `0` as
well.

When a run finishes, its summary also says if the validation cache failed
(for example, a locked database), or would not open at all, with the reason:
those files were validated without the cache, so the results stand, but the
next run will not be faster for them.

**Re2c is experimental and incomplete.** It is not a second validity authority;
use Tree-sitter for ordinary work and report disagreements with a minimal CHAT
example. Strict-linker checks enforce additional quotation/completion conventions
that are not enabled for ordinary validation. Roundtrip checking compares the
parsed model with its serialized and reparsed form; it is not an audio check or
a guarantee that every byte keeps its original formatting.

The app shares the CLI's validation cache and rule-aware engine. Changed files
are revalidated; a cached validation result is not itself proof that an optional
roundtrip check ran. Selected settings apply to the next run, not the run already
in progress. Settings currently reset to their defaults when the app restarts.

### Failures, warnings and incomplete results

Read and parse failures may have no CHAT error card because the validator could
not obtain a usable transcript. They still appear in the file tree, and the
detail panel shows the reason. A roundtrip failure is likewise a failed check,
not “No errors.” Report unexpected roundtrip failures rather than editing the
data merely to silence an internal mismatch.

The title and status bar can say "All N files valid" for a completed, passing
run with warnings, adding the warning count. Warning-bearing files remain in
the problem tree; its separate all-valid empty-state message appears only when
there are no files with diagnostics or failures to display. Cancelling, losing
files during a run, or failing to read a file cannot earn a passing completion
summary. An empty folder means **No CHAT files found**, not a successful
validation population. The title, notification and status bar use the same
finished-run summary.

Warning-only files remain visible even though a warning is not a hard error.
For example, W109 identifies a nonstandard Unicode spelling in the `@Media`
name, the stored transcript filename, or both. Typing a different Unicode form
of the same filesystem path must not change that diagnosis. The optional CLI
repair `chatter fix --code W109 --apply <file>` normalizes only the media-name
token; it never renames the file. A file-only warning can remain afterward.
See [Headers](../../chat-format/headers.md) for normalization details.

### Dark mode

Chatter follows your system appearance by default. A **System / Light / Dark**
toggle in the drop zone area lets you override. Your preference is remembered
across sessions when local preference storage is available. If reading or saving
a preference fails, Chatter shows a message and keeps working with the current
session setting. This also applies to the recent target and welcome screen;
a failed save does not prevent validation from starting. An unreadable or
unrecognized saved value uses the initial setting with a visible notice.

The dark palette uses muted Apple-style colors, readable miette error
highlighting on dark backgrounds.

### Clickable file paths

Click the file name in the error panel heading to **reveal the file in Finder**
(macOS), Explorer (Windows), or the default file manager (Linux).

### Copy errors

Each error card has a **Copy** button that copies the full miette-rendered error
text (plain text, not HTML) to your clipboard for pasting into issue reports or
messages.

### Actions

| Action | Where | What it does |
|--------|-------|--------------|
| **Re-validate** | Status bar / last-target hint | Re-run validation on the same target (picks up edits) |
| **Cancel** | Status bar (startup, discovery or validation) | Request cancellation of the current run |
| **Export** | Status bar | Save results as JSON or plain text via a save dialog |
| **Open in CLAN** | Per-error button | Opens the file at the error location in the CLAN editor |
| **Copy** | Per-error button | Copies the plain-text error to clipboard |
| **Reveal in file manager** | File name heading | Opens the file's parent directory |

"Open in CLAN" requires both a detected CLAN application (macOS and Windows
only) and available checked source context for that diagnostic. An unavailable
source context does not prevent reading or copying the diagnostic, but the app
does not invent an editor location. It adjusts line numbers to account for headers
that CLAN hides (`@UTF8`, `@PID`, `@Font`, `@ColorWords`, `@Window`).

### Exporting results

After a run ends, **Export** opens a save dialog. JSON preserves per-file
diagnostics and status; plain text includes each file's status and its rendered
diagnostics. Read, parse and roundtrip failure reasons are included even when
there is no CHAT diagnostic card. Copying one card exports only that diagnostic,
not the outcome of the whole file or folder.

The selected filename determines the format: `.json` is recognized regardless
of letter case (`.JSON` and `.JsOn` also produce JSON). Other filenames produce
plain text; use `.txt` to make that choice clear. The selected path is preserved
as entered. Cancelling the dialog writes nothing.

Choose a separate report destination. Export refuses a destination that is any
reported source file, including valid files hidden from the tree and aliases
through symbolic or hard links. If a source file has disappeared or its identity
cannot be checked, export fails without replacing an existing report. An existing
report distinct from the sources can still be replaced.

A cancelled run contains only the results obtained before cancellation. An
export is a record of those results, not proof that every requested file was
checked. Retain the run's completion/cancellation context with the report;
the current per-file export does not include a full session manifest with
settings, application version and run coverage. Revalidate to obtain a complete
population before making a whole-folder validity claim.

### Keyboard shortcuts

| Shortcut | Action |
|----------|--------|
| Ctrl+R / Cmd+R | Re-validate |
| Escape | Request cancellation during startup, discovery or validation |

All other navigation is mouse-driven (click files, scroll errors).

### Window title

The desktop summary includes advisory findings. For the same level of
detail on the command line, run `chatter validate --warnings PATH`.

The window title updates to reflect the current state:

- **Idle:** "Chatter"
- **Starting:** "Chatter, Starting…"
- **Discovering:** "Chatter, Discovering files…"
- **Running:** "Chatter, Validating (45/120)"
- **Finished:** a diagnostic/failure summary, or "Chatter, All 74 files
  valid" (with "; 3 warnings" when some files have warnings only)
- **Cancelled:** "Chatter, Cancelled (3 files not checked)"
- **Empty:** "Chatter, No CHAT files found"
- **Incomplete:** "Chatter, Incomplete (2 files not checked)"
- **Stopped:** "Chatter, Run stopped unexpectedly"

A cancelled run says how many files it never reached, and its status bar
leads with that number. It is its own state, never a finished run with a
flag, so it cannot show "All N files valid".

The last two are failures, and they never claim anything about your whole
folder. **Incomplete** means the validator finished but some files were
never opened, so the counts it shows describe only the rest; you will see
how many were missed, and re-validating is the right response.
**Stopped** ("Run stopped unexpectedly") means no normal completion was
obtained, for example because the backend event stream ended unexpectedly.
Results received before the interruption may remain visible; they do not prove
that the whole target was checked. Neither state can show "All N files valid".

"Starting" and "Discovering" are different states, and the difference is worth
knowing if you ever need to report a problem. **Starting** means the app has
asked the validator to begin and has not received a backend phase event. That
silence alone cannot tell whether the backend has begun scanning or whether
communication failed. **Discovering** means the backend has reported file
discovery, which can take time on a large folder. If the app sits on "Starting" for more
than a few seconds it says so in the status bar, and that message is worth
quoting in a bug report.

Cancel and Escape remain available during startup and discovery. Cancellation
can take time while startup is pending; wait for the final status before
treating the run as stopped.

### ETA

After 5 or more files have been processed, the status bar shows an estimated
time remaining (e.g., "~2m 30s remaining"). The estimate updates every second.

### Notifications

When validation finishes while the app is not focused, it attempts a system
notification with the finished-run summary. This requires notification support
and permission; when permission has not yet been decided, the app requests it.
No notification is not evidence that validation failed or never finished.

### First launch

On first launch, an onboarding overlay explains the four main interactions: drag
files, error panel, keyboard shortcuts, and export. Dismiss with "Got it". When
that choice can be saved, the overlay will stay dismissed on later launches.
If saving fails, it stays dismissed for the current session and Chatter shows
a message.

## CLI Bundling

Install the CLI separately from the same release when you need scripted
validation or repairs. The current desktop bundle configuration does not ship a
CLI resource, an **Install CLI Command** menu item, or an installation command.
Bundling remains future work, not a prerequisite for using desktop validation.

## Troubleshooting and reporting a problem

| Symptom | What to check |
| --- | --- |
| Stuck on Starting | Quote the startup message; the frontend has not received a backend phase event. |
| Discovering takes time | Large or network folders can be slow. Try one local file to isolate the issue. |
| Read error | Confirm the file still exists and the app can read it; check volume availability and permissions. |
| No CHAT files found | Select the intended folder and check that transcripts have `.cha` extensions. |
| Open in CLAN unavailable | Confirm a supported CLAN installation; validation itself does not need CLAN. |
| Update failed | Keep using the installed app, retry later, or use the official installer. |
| Roundtrip failed | Retain the transcript and reported reason; this can indicate a parser/serializer defect. |

Include the installed version from **About Chatter**, operating system, selected
parser/settings, whether the target was one file or a folder, and copied
diagnostics. Share a minimal sanitized example when possible. Review exported
results before sharing: they can contain file paths and transcript snippets.
Do not put private participant data in a public issue.

### Current limitations

- One validation target per run; no in-app editing or automatic fix command.
- No persistent validation-result session; export results before closing or updating.
- Re2c remains experimental; Tree-sitter is the default.
- Desktop navigation is primarily mouse-driven; it is not the terminal UI's key map.
- CLAN integration is platform-dependent. Native end-to-end automation is available
  on Linux/Windows; macOS requires a real-app smoke review as well as seam tests.

## Architecture

The desktop app lives in `apps/chatter-desktop/`:

```text
apps/chatter-desktop/
  src-tauri/          Rust backend (Tauri v2)
    src/
      main.rs         Bin entry, calls chatter_desktop_lib::run()
      lib.rs          Tauri app setup (Builder + module wiring)
      protocol.rs     Shared command/event names + request types
      commands.rs     validate, cancel, open_in_clan, export, reveal
      events.rs       ValidationEvent → frontend event bridge
      validation.rs   Desktop validation orchestration for one target
  src/                React + TypeScript frontend
    components/       DropZone, FileTree, ErrorPanel, ProgressBar, OnboardingOverlay
    hooks/            useValidation, validationState, useTheme
    protocol/         Command/event names + TypeScript transport mirrors
    runtime/          Tauri transport + capability-focused runtime seam
```

The Rust backend calls `validate_directory_streaming()` and
`validate_files_streaming()` from `talkbank-transform` directly (folder vs.
single-file targets respectively), the same streaming validation pipeline and
on-disk cache used by the CLI and TUI. Events flow over crossbeam channels to
the Rust side, then are serialized to JSON and emitted to the frontend via
Tauri's event bridge.

During validation, file results appear in batches on animation frames or after
50 files complete. Completion and cancellation flush any remaining results
immediately. Every received file result and diagnostic is retained in order.

Each validation request has its own identity. Backend events and cancellation
requests carry that identity, so a previous run cannot update or cancel its
replacement. Startup owns a pending session before opening the cache; it must
retain ownership to install its canceller. Completion releases only that same
session. The session slot uses `ArcSwapOption`, without a mutex.

The frontend owns the run handle immediately, including while event subscription
or startup is pending. Reset and unmount dispose that handle; late subscription
completion removes its listener, and a request already issued is cancelled after
startup settles. Issued backend requests preserve their order; a disposed
subscription that never issued a command does not delay the replacement. Queued
callbacks and late failures from a replaced run cannot change the newer run's state.

The frontend keeps Tauri-specific code confined to `src/runtime/tauriTransport.ts`.
React components and hooks consume narrower capabilities (`validationRunner`,
`validationTarget`, `clan`, `exports`) instead of reaching for one broad
desktop service object.

## Comparison with TUI

| Feature | TUI (`chatter validate`) | Desktop app |
|---------|--------------------------|-------------|
| File selection | CLI arguments | Drag-and-drop, file picker |
| Navigation | Keyboard (Tab, arrows) | Mouse click |
| Error display | Two-pane terminal UI | Scrollable panels with source snippets |
| Error filtering | See the TUI's available controls | Code filter + severity toggle |
| Copy error | Terminal selection/copy | Copy button per error |
| Open in CLAN | `c` key | Button per error |
| Export | `--format json` or `--audit FILE` | Save dialog (JSON or text) |
| Streaming progress | Progress bar | Progress bar + ETA |
| Dark mode | Terminal theme | System/Light/Dark toggle |
| Caching | Same engine | Same engine |
| Who it's for | Power users, CI | Researchers, linguists |

Both share the validation engine. Compare results using the same release,
saved input and validation settings; sharing an engine alone does not establish
equivalence between different installed versions or configurations.

## When to Use Which Tool

The TalkBank toolchain offers validation through three interfaces. Each serves a
different workflow:

| Tool | Audience | Use when |
|------|----------|----------|
| **Chatter Desktop** | Researchers, linguists | You want a graphical, drag-and-drop CHAT validation app without using a terminal. |
| **`chatter validate` (TUI)** | Power users | You're comfortable in a terminal and want keyboard-driven navigation. |
| **`chatter validate` (CLI)** | CI, scripts | You need machine-readable output (`--format json`) or batch audits (`--audit`). |

Chatter Desktop focuses on **validation only**.
