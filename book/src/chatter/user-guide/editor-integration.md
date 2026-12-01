# Edit CHAT with Live Diagnostics

**Status:** Current
**Last modified:** {{git-dates:page}}

`talkbank-lsp` connects an LSP-capable editor to Chatter's parser and validator.
The editor owns the buffer and saves; the language server reads its document
updates and returns diagnostics and supported editing actions. Installing the
desktop app alone does not install or configure this connection.

## 1. Select the language server

[Install the standalone language server](../../install/index.md#talkbank-lsp-language-server-editor-integration).
Locate the executable with `command -v talkbank-lsp` on macOS/Linux or
`Get-Command talkbank-lsp` in PowerShell. Use that exact path in the editor when
several installations exist. The editor's environment may differ from your shell.

Every client needs these settings, though their configuration syntax differs:

| Setting | Value |
| --- | --- |
| Server command | The selected `talkbank-lsp` executable; no extra arguments |
| Transport | Standard input/output (stdio), not a TCP port |
| Files | `*.cha` |
| Language identifier | `chat` |

The server is not an interactive terminal program. Running it by itself can
appear silent because it is waiting for LSP messages. Let your editor start
and stop it. Do not redirect logging or shell banners into its protocol stdout.
The server reports its name and version during LSP initialization; inspect
your client's connection information when checking which version attached.

## 2. Try a minimal Neovim connection

This example uses Neovim's built-in `vim.lsp.config` / `vim.lsp.enable` API
(Neovim 0.11 or later); no additional LSP plugin is needed. See
[Neovim's LSP documentation](https://neovim.io/doc/user/lsp/) for that API and
[filetype configuration](https://neovim.io/doc/user/filetype/) for file associations.

Use the `practice.cha` from the [CLI tutorial](quick-start.md), or download a
copy of the [minimal reference transcript](https://raw.githubusercontent.com/TalkBank/chatter/v0.30.0/corpus/reference/edge-cases/empty-and-minimal.cha)
into a practice folder. Keep the original transcript unchanged.

Save the following as `chatter-lsp.lua` in that folder. Replace the executable
placeholder with the absolute path you selected above (forward slashes also
work in a Windows Lua path):

```lua
vim.filetype.add({ extension = { cha = "chat" } })
vim.lsp.config("talkbank", {
  cmd = { "/absolute/path/to/talkbank-lsp" },
  filetypes = { "chat" },
  root_markers = { ".git" },
  workspace_required = false,
})
vim.lsp.enable("talkbank")
```

Open the practice file with this configuration instead of replacing your normal
editor configuration:

```sh
nvim -u chatter-lsp.lua practice.cha
```

Use your downloaded file's name if different. In Neovim, run `:set filetype?`
and expect `chat`. Run `:checkhealth vim.lsp` and check that `talkbank` is
attached to this buffer. `workspace_required = false` permits a standalone
practice file outside a Git repository.

Once this works, you can merge the snippet into your normal configuration.
Avoid enabling a second CHAT language-server client over the same buffer.
Other editors need the same command, transport and language association; use
their own LSP client's configuration rather than pasting Lua into their settings.

## 3. Verify an edit, not just a connection

1. Open the valid practice transcript and wait for initial diagnostics.
2. Remove only the final period from its `*CHI:` utterance. In this ordinary,
   non-CA transcript, expect E305 for the missing terminator.
3. Read the diagnostic before changing anything else. In Neovim,
   `:lua vim.diagnostic.open_float()` opens the diagnostic at the cursor.
4. Restore the period. E305 should clear after the editor sends the change.
5. Save the restored file. If you also have the CLI, validate the saved copy
   with `chatter --tui-mode disable validate practice.cha`.

The language server sees the editor's current buffer; the CLI sees saved bytes.
Incremental edit endpoints must fall between complete UTF-16 characters on
existing lines. Columns past an existing line clamp to its end. A malformed
edit batch is discarded and the server asks the client for full text or a
reopen; it withholds document-dependent results until synchronization returns.
That difference explains many apparent disagreements. Errors, warnings and
available features also depend on the selected validation policy and client
capabilities. A quiet editor is not proof that a language server is attached.

## 4. Use editing actions deliberately

Hover, completion, navigation, formatting, highlighting and code actions depend
on what the client supports. CHAT-specific extension commands require a client
that implements those commands; installing a generic LSP client does not create
every specialized UI.

Formatting produces canonical CHAT, not a byte-identical copy, and only for a
document whose parse reports no error: with parse errors, the server refuses
(`Document has parse errors and must be fixed first`) rather than rewrite
from what it could recover. The speaker filter command refuses the same way.
Keep a checkpoint,
review its diff, and save only the intended changes. Review quick-fix edits too:
the server cannot infer missing participant identities, roles or languages from
an invalid header. E308, E504 and E507 do not offer guessed values. Enter the
intended facts yourself, then revalidate.

Quick fixes and speaker rename require a client that advertises versioned workspace edits
(`workspace.workspaceEdit.documentChanges`). Other clients still receive
diagnostics, but the server withholds quick fixes and rename rather than returning an
unversioned edit. If the buffer changes before you apply a suggested fix, request
it again; the client must honor the document version attached to the edit.
Quick fixes use current server findings at the requested selection or cursor,
including when the client sends no diagnostic hints. Refactor-only and
source-action-only requests do not return quick fixes. Invalid editor ranges
produce no fixes; diagnostic hints cannot select findings outside the range.
Rename edits cover the current open document only. The replacement must be a valid,
unused speaker code. Renaming to an existing speaker is refused rather than
merging identities; renaming to the same code makes no edits. Repair syntax
errors before renaming, because recovery can hide speaker references. Unrelated
validation findings do not prevent rename. Review the edits before saving.

When your client enables inlay hints, alignment mismatch labels appear beside
the affected main or GRA tier. A GRA hint remains available when only that tier
is visible. Repairing the mismatch in the current buffer removes its hint;
the label reports the shared alignment result, not a separate word count.

## Troubleshooting

| Symptom | Check |
| --- | --- |
| No server attached | Executable path, execute permission, `chat` filetype and client startup log |
| Process waits silently in a terminal | It is a stdio protocol server; launch it through the editor |
| Old server version | The executable selected by the editor, not just the shell's PATH |
| Diagnostics differ from CLI | Save the buffer; compare versions, file names and selected policies |
| Duplicate diagnostics | Check whether two CHAT clients or extensions are active |
| Formatting changes too much | Undo in the editor, retain the original, and review a minimal example |

For a report, include the editor/client and server versions, operating system,
observed code and a minimal synthetic reproduction. Client protocol logs may
contain complete transcript text and paths: inspect them before sharing and
never publish restricted participant data. Maintainers can continue with
[LSP testing and diagnosis](../../contributing/lsp-testing.md).


### Formatting and incomplete input

On-type formatting can insert a tab after a newly typed `:` at the end of an
unfinished `*speaker:` or `%tier:` prefix. The cursor must be exactly after
that colon in the current buffer. It does not insert after content colons or
when a separator is already present; this typing aid does not validate a tier.

Whole-document formatting refuses to return an edit if serialization would drop
or reorder source-line content. Correct the reported syntax issue and retry.
Some malformed input can still be formatted when its content is retained;
formatting does not certify validity or clear unrelated diagnostics.

## Composing an editor server

Rust integrations can link `talkbank-lsp` and register typed custom JSON-RPC
methods through `run_stdio_server_with`. The consuming builder uses the core
server's initialization, request cancellation, shutdown and process teardown.
The downstream application owns its feature contracts and libraries.

`DocumentSnapshot::capture` retains the selected open session, document version,
source and shared parsed model. It computes pending analysis through the core
producer, shares the revision’s completed analysis with concurrent navigation
requests and pull diagnostics, and refuses parse or validation errors.
An unopened URI is represented explicitly so an integration can select disk
input. After computation, consume each snapshot with `finish` before admitting
its response. An edit, lost synchronization or close/reopen invalidates that
completion, including when the reopened text and version happen to match.

```mermaid
flowchart LR
    E[Editor revision] --> A[Shared parse and validation]
    A --> S[Owned validated snapshot]
    S --> W[Downstream computation]
    W --> F[Consume snapshot at response admission]
    F --> R[Revision-bound result]
```

Keep blocking feature work under downstream scheduling and cancellation
ownership. Release document-map guards before computation and awaits. Preserve
source identity through the client response and its final presentation step.

### Shared validation admission

The shared analysis producer consumes the parsed model through model validation.
Its closed outcome retains either `SharedValidChatFile`, an invalid model, or a
recovered model. Only the accepted variant can create an analysis snapshot.
The proof retains the model, validation policy, transcript name and warning
diagnostics together. Clones share those completed artifacts. The snapshot
carries shared immutable model admission into a downstream library
without reparsing, copying the AST, or counting diagnostics again. Core editor
features can still inspect the rejected model and its diagnostics for repairs.

```mermaid
flowchart TD
    source[Editor revision] --> lower[Incremental CST and AST]
    lower --> validation[Consuming model validation]
    validation --> accepted[SharedValidChatFile]
    validation --> rejected[Invalid or recovered model]
    accepted --> snapshot[DocumentSnapshot]
    snapshot --> analysis[Read-only downstream analysis]
    analysis --> finish[Consume revision completion]
    rejected --> repair[Diagnostics and editor repair]
```

### Cursor selection and quick fixes

Hover and document highlights reuse one source-tier selection. A cursor first
looks for a half-open span containing its exact byte. A cursor at the end of a
tier can still address that tier when no span contains the byte directly.

A diagnostic retains its repair route alongside its protocol representation.
A quick-fix request selects candidates from the current revision and consults
the shared fix catalog for the selected source findings. The server checks the
chosen edit's UTF-16 coordinates while preparing it and attaches the exact
document version after checking that revision is still current. A comma at the
start of a tier is deleted together with its following separator. An interior
comma leaves neighboring separators alone.

```mermaid
flowchart LR
    syntax[Current native syntax] --> cursor[One selection of utterance and tier]
    cursor --> hover[Hover]
    cursor --> highlights[Highlights]
    finding[Typed diagnostic] --> projected[Protocol finding and catalog route]
    projected --> scoped[Select findings in the requested range]
    scoped --> catalog[Shared fix catalog for this source]
    catalog --> admitted[Admit single edit and source coordinates]
    admitted --> versioned[Check revision and return versioned edit]
```
