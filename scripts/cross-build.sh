#!/usr/bin/env bash
# Compile and lint the root workspace for Linux and Windows from any host.
#
# The local gate otherwise builds for the host only, so code under
# `cfg(target_os = "linux")` or `cfg(windows)` was first compiled by CI after a
# push: the 0.32.0 and 0.35.0 release commits went red that way, both on a
# compile or lint error in code only that platform compiles. cargo-zigbuild
# uses zig as the C compiler for the target, which is what lets a macOS host
# run the build scripts that compile the C parts (the generated parser, the
# CLAN bridge) for another platform.
#
# For each target this runs ONE `cargo-zigbuild clippy --workspace
# --all-targets` with the lint flags `just clippy` uses, passed in as arguments
# so the two recipes cannot disagree. Clippy type-checks every crate and every
# target kind (tests, examples, benches) under the target's cfg, so it reports
# every platform-only compile error and every platform-only lint in one pass.
# It does not generate code or link. Until 2026-12-01 a full `cargo zigbuild
# --all-targets` also ran for each target, a second compilation that shared
# nothing with Clippy's, for link errors; the failures that motivated this
# script were compile and lint errors, which this one pass reports. Linking,
# and Windows and Linux behaviour, are verified by CI on the candidate branch.
#
# `x86_64-pc-windows-gnu` is not the `msvc` target CI and releases use; it is
# the Windows target zig can compile C for. Differences specific to MSVC
# remain CI's to find.
#
# The desktop app is excluded on Linux only: its Linux build scripts probe GTK
# and WebKit system libraries that a cross toolchain does not provide. On
# Windows it builds against the platform's own APIs and is included.
#
# Usage: scripts/cross-build.sh [CLIPPY LINT FLAGS...]
# Fails, never skips, when a tool or a Rust target is missing.
set -euo pipefail

cd "$(git rev-parse --show-toplevel)"

linux=x86_64-unknown-linux-gnu
windows=x86_64-pc-windows-gnu

missing=0
if ! command -v cargo-zigbuild >/dev/null 2>&1; then
    echo "error: cargo-zigbuild is not installed; install it with:" >&2
    echo "         cargo install --locked cargo-zigbuild" >&2
    missing=1
fi
if ! command -v zig >/dev/null 2>&1; then
    echo "error: zig is not installed; install it from https://ziglang.org/download/" >&2
    echo "       or a package manager (for example: brew install zig)" >&2
    missing=1
fi
if ! command -v rustc >/dev/null 2>&1; then
    echo "error: rustc is not on PATH; install Rust with rustup (see the book's Setup page)" >&2
    exit 1
fi
sysroot=$(rustc --print sysroot)
for target in "$linux" "$windows"; do
    if [ ! -d "$sysroot/lib/rustlib/$target" ]; then
        echo "error: the Rust standard library for $target is not installed; run:" >&2
        echo "         rustup target add $target" >&2
        missing=1
    fi
done
if [ "$missing" -ne 0 ]; then
    exit 1
fi

clippy_flags=("$@")

# One target: type-check and lint every target kind under that target's cfg.
cross() {
    local target=$1
    shift
    echo "cross-build: $target: clippy"
    cargo-zigbuild clippy --locked --target "$target" --workspace --all-targets "$@" \
        -- ${clippy_flags[@]+"${clippy_flags[@]}"}
}

cross "$linux" --exclude chatter-desktop
cross "$windows"
echo "cross-build: Linux and Windows compile and Clippy clean"
