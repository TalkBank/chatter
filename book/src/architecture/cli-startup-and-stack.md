# CLI Startup and the Program Stack

**Status:** Current
**Last modified:** {{git-dates:page}}

The CLI runs argument construction, parsing and command execution on an
explicitly sized thread. This keeps that work off the operating system's
main-thread stack, whose available budget depends on the target and executable.
The historical failure recorded in the startup regression was command-tree
construction overflowing on Windows before argument parsing began.

## Startup ownership

`crates/chatter/src/main.rs` owns the transition:

1. `main()` requests a thread named `chatter-program` with
   `PROGRAM_STACK_BYTES`.
2. That thread runs `program_main()`: collect arguments, construct the clap
   command tree, parse arguments and call `cli::run`.
3. The main thread joins it. If the program thread unwinds, `resume_unwind`
   propagates its panic payload. If thread creation fails, startup prints an
   error and returns the internal-failure status 3.

Every ordinary handler returns `CommandResult<T>` through the dispatcher.
`ExitStatus` owns the numeric process codes. The boundary returns that typed
status, and both top-level help and JSON command discovery describe the same
closed set. Help can no longer omit classified statuses by maintaining a
separate hand-written table; machine discovery exposes the process contract
without implying that every command can produce every status.
Discovery derives the completion description from the same stdout product
that identifies streaming validation. Finite commands have one completion
description, including commands that write no result to stdout.
`CommandStop` distinguishes already-rendered domain failures, usage diagnostics
and human or machine output failures. The main thread consumes that result and
returns `ExitCode`; handlers and signal callbacks do not terminate the process.
Help and version are successful writes, and OS-native arguments avoid a Unicode
conversion panic before clap can report usage.

The experimental transform and inspection modules give their parent
dispatcher one named handler each. Keeping the re-exports scoped to the
command module makes that route a compiler-checked boundary and keeps an
implementation helper private when a command gains one.

Text macros and JSON record writers propagate a failed write immediately. No
later command mutation follows it. A failed validation renderer requests worker
cancellation and releases its receiver; an unfinished audit writer is joined
and its unpublished regular-file stage is discarded. The second Ctrl-C sends a
forced-stop event to the validation loop, which returns status 130. The TUI owns
terminal restoration through setup, rendering and input failures as well as
normal and forced completion.

An abort, an external kill or an uncaught panic is not a recoverable command
result. Files already published before a later failure remain published; this
boundary does not turn a multi-file command into a transaction.

`PROGRAM_STACK_BYTES` aliases
`talkbank_transform::worker_pool::CHAT_THREAD_STACK_BYTES`, currently 16 MiB.
There are not two independent budgets to keep synchronized. This is an
explicit requested stack size, not a proof that arbitrary nesting fits or a
promise about physical-memory use or startup latency. Build profile, generated
code and platform affect stack needs; evaluate a budget change deliberately.

## Regression evidence and its limits

The test lives at
`crates/chatter/tests/integration/stack_limit_tests.rs` and is included by
the CLI's integration test target. Its
`help_runs_within_windows_sized_main_stack` test runs the actual test-built
binary as `chatter --help`, through a shell that first sets `ulimit -s 1024`.
The shell failure also fails the test because execution is chained with `&&`.

This Unix-only control checks startup and clap construction under that shell
limit. It does not run every command, measure recursive parser depth, reproduce
all Windows stack behavior, or qualify a released executable. The configured
Windows job in `.github/workflows/cross-platform.yml` runs `just test-workspace`
on Windows; an actual successful job is separate evidence, not implied by the
configuration or a local Unix result.

## Worker threads and contributor guidance

Keep command-tree construction and application work in `program_main()`, not
before the spawn. For bounded file-processing fan-out, use
`talkbank_transform::worker_pool::fan_out`; its scoped workers request the
same `CHAT_THREAD_STACK_BYTES` budget.

Worker failure semantics differ from startup. `fan_out` joins its workers and
returns `PoolRun`, whose `PoolOutcome` distinguishes normal returns, unwinding
workers and inability to start a worker. Callers must consume that outcome;
the presence of some worker results does not prove all work succeeded. If
worker creation fails, no input is fed to the workers already started.

The pool's `workers_run_on_the_large_stack` regression exercises recursive
work. Neither that finite control nor the startup test establishes an unlimited
recursion guarantee. New thread-owning components must account for their own
stack and failure contract rather than assuming the CLI's program-thread
setting applies to them.

## Source-bound file publication

`SourceSnapshot` retains the actual file handle, path and bytes read for a
command. Its normalization operation creates `PreparedNormalization`, keeping
the completed `Rewrite` attached to that exact snapshot. Repair diagnosis
creates `SourceFix` with the producing snapshot and policy-checked repair.
The publication interfaces consume these owners, withholding any constructor
that independently pairs an arbitrary snapshot with completed text.

```mermaid
flowchart TD
    Read[Read file snapshot] --> Normalize[Actual normalization]
    Read --> Diagnose[Actual repair diagnosis]
    Normalize --> Normal[PreparedNormalization]
    Diagnose --> Postcheck[Reparse and verify the candidate]
    Postcheck --> Fix[SourceFix with post-check proof]
    Normal --> Stage[Consume into completed staging]
    Fix --> Stage
    Stage --> Observe[Observe current file identity]
    Observe --> Publish[Atomic publication]
    Observe --> Refuse[Preserve changed external file]
```

The former repair writer compared two independently supplied source strings.
The associated owner removes that source equality comparison and mismatch branch.
Source freshness remains external. Publication re-observes source identity and
bytes around staging, and replacement also checks that the destination name
still holds the admitted file. Portable contracts exercise writes, inode
replacement under an open reader, no-clobber collisions and the absence of any
leftover stage after a refusal. These remain local filesystem guarantees, the
same on every platform.

The repair post-check reads a normalized media header from the reparsed
candidate only if a targeted W109 edit needs it. Every W109 edit in that
candidate reuses the same observation. The diagnostic count check runs
before this exception, so an increase still refuses publication.

## Source-bound redaction publication

The readable-input adapter consumes its exact bytes and retained file handle
through sanitization. `PreparedRedaction` carries that source identity and the
completed `SanitizedDocument` together. Destination admission consumes this
owner to construct `DistinctOutput`, and writing accepts no separate byte
slice. Serialization happens after destination admission, avoiding a complete
output string for source-alias refusals.

```mermaid
%%{init: {'flowchart': {'nodeSpacing': 20}}}%%
flowchart TD
    File[FileOrigin from actual read] --> Sanitize[Shared consuming sanitization]
    Spec[SpecOrigin and authored bytes] --> Sanitize
    Sanitize --> Refusal[Source refusal]
    Sanitize -->|FileOrigin| Ready[Prepared file output]
    Sanitize -->|SpecOrigin| Memory[Completed in-memory model]
    Ready --> Stdout[Serialize to stdout]
    Ready --> Admit[Admit distinct destination]
    Admit --> Alias[Refuse source alias]
    Admit --> Output[DistinctOutput]
    Output --> Publish[Serialize stage and publish]
```


The original full input text buffer is released when sanitization completes.
The source handle stays alive through publication. Redaction reads UTF-8
through that retained handle. Format and repair replacement snapshots
additionally admit regular-file metadata.

Prepared writer inputs arise only from completed source sanitization. The
native adapter contract checks stdout, existing files and absent paths with a
representative refusal. Seven source choices use a typed in-memory spec origin
through the same real parser and sanitizer. Only the file-origin prepared state
can enter the publication adapter. Native alias identity, output serialization,
parser diagnostics, validity and idempotence have their own contract owners.

## Self-update admission and effect ownership

The experimental update command loads the current package's cargo-dist receipt
once. `InstalledUpdater<Backend>` privately retains that loaded backend after
admitting the official release source and the current executable installation.
The shared implementation consumes the admitted owner to invoke an install
adapter. The adapter's signature requires that owner, so a raw backend cannot
invoke the operation through this seam. The native adapter uses axoupdater in
process and maps its completed result to `Updated` or `Current`.

```mermaid
flowchart TD
    Bytes[Current receipt bytes] --> Loaded[Loaded backend]
    Loaded --> Admit[Source and installation admission]
    Admit --> Refused[Typed receipt refusal]
    Admit --> Ready[InstalledUpdater owns backend]
    Ready --> Run[Consume admitted owner]
    Run --> Native[Native library effect]
    Run --> Double[Owned scripted effect]
    Native --> Result[Updated current or failure]
    Double --> Result
```

The scripted adapter owns release fields, a fallible installation observation,
an execution result and an effect log. It pins policy and ordering with pure
values. Native contracts separately exercise receipt decoding, executable
identity refusal, child exit status, the reinstall pointer and help output.
Each receipt fixture owns its temporary bytes and isolated command environment
through child completion. The update configuration directory is explicit and
the working-directory override is cleared.

axoupdater observes installation identity again before its network decision.
The admitted source is retained, while the external installation may change
between observations. Download, replacement and platform-specific installation
behavior remain release-install qualification work.
