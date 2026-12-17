# How to measure and shorten a release

**Last updated:** {{git-dates:page}}

A maintainer waiting for a signed Apple Silicon CLI and a user waiting for
the complete GitHub Release have different finish lines. Measure both from
the first candidate run. The time spent preparing the candidate locally
precedes that clock.

```mermaid
flowchart TD
    A[Reviewed candidate] --> B[CI on Linux]
    A --> C[macOS tests and Clippy]
    A --> D[Windows tests and Clippy]
    A --> E[Local-only status]
    B & C & D & E --> F[Promote identical SHA and tag]
    F --> G[Release plan]
    G --> H[Signed Apple Silicon CLI pair]
    G --> I[Other CLI targets]
    G --> J[Desktop builds and draft uploads]
    H --> K[Mac artifacts available to verified consumers]
    H & I & J --> L[Global installers and checksums]
    L --> M[Verify draft, updater and CLI inputs]
    M --> N[Announce GitHub Release]
```

## Read a release from GitHub

Find the successful candidate push runs for **CI** and **Cross-platform**
and the tag's **Release** dispatch. Use `run-id/attempt` for a rerun.
This example measures 0.40.0 without downloading artifacts or starting CI.

```sh
just ci-timings --release 49295054099 49295053807 49301252592
```

The command checks the commit, version, events, conclusions and run attempts.
It uses the latest finishing gate job, the Apple Silicon artifact job and
the end of the announcement job. A draft, an installer upload and the
later app-banner edit are different events. For comparable runs of a single
workflow, omit `--release` and pass that workflow's run IDs.

| 0.40.0 milestone | Elapsed | What determined it |
| --- | ---: | --- |
| Both candidate workflows finished | 31m48s | Windows tests finished last |
| Apple Silicon CLI pair available | 44m11s | Tag dispatch and 11m19s Mac build |
| Release announced | 86m35s | Intel Mac CLI took 38m03s, then desktop jobs ran |

Parallel job durations overlap. Adding the rows double counts work.
Installation and verification on downstream machines need their own clock.

## What changed after 0.40.0

- Build desktop installers alongside the CLI matrix. The global job still
  joins both groups. An incomplete draft cannot pass the updater and CLI
  checks. See [CI and Release](ci-and-release.md) for the publication contract.
- Cross-compile the Intel CLI on Apple Silicon. Keep both target triples,
  check the executable architecture and exercise the Intel binaries under
  Rosetta when changing that build. Desktop signing is a separate job.
- Keep candidate tests and Clippy on both operating systems. Skip incremental
  state and debug information in the disposable cross-platform builds.
  Test assertions and overflow checks stay enabled. Save desktop Rust
  caches only on main to avoid uploading large caches scoped to one tag.
- Review branch tips reported by `just release` before promotion. A squash can
  leave a tip outside the ancestry even when its changes shipped. Compare the
  actual changes before retiring a branch. A branch name alone proves nothing.

## Diagnose the next slow run

First compare the three elapsed times above. For a slow gate, inspect the last
job's cache restore, first executed test and final doctest. A cache hit can
still be a partial match. If the Mac artifact is late, check runner queue time,
compilation and signing separately. If only announcement is late, inspect the
slowest CLI or desktop job and the draft checks. Preserve the candidate gate
and the identity of the bytes being measured. Report actual hosted results
before claiming a speedup.
