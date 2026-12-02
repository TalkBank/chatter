#!/usr/bin/env bash
# Compile and lint the root workspace for Linux and Windows from any host.
#
# The local gate otherwise builds for the host only, so code under
# `cfg(target_os = "linux")` or `cfg(windows)` was first compiled by CI after a
# push: the 0.32.0 and 0.35.0 release commits went red that way. cargo-zigbuild
# uses zig as the C compiler and linker for the target, which is what lets a
# macOS host build the C parts (the generated parser, the CLAN bridge) and link
# the test binaries for another platform.
#
# For each target this runs `cargo zigbuild --workspace --all-targets` (compile
# and link) and then `cargo-zigbuild clippy` with the lint flags `just clippy`
# uses, passed in as arguments so the two recipes cannot disagree. The tests
# are built, never run: a cross-build catches compile, link and lint errors
# only. Windows and Linux behaviour is verified by CI on the candidate branch.
#
# `x86_64-pc-windows-gnu` is not the `msvc` target CI and releases use; it is
# the Windows target zig can link. Linking differences specific to MSVC (the
# static VC runtime, for one) remain CI's to find.
#
# The desktop app is excluded on Linux only: its Linux build links GTK and
# WebKit system libraries that a cross toolchain does not provide. On Windows
# it builds against the platform's own APIs and is included.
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

# One target: compile and link every target kind, then lint the same code.
cross() {
    local target=$1
    shift
    echo "cross-build: $target: build"
    cargo zigbuild --locked --target "$target" --workspace --all-targets "$@"
    echo "cross-build: $target: clippy"
    cargo-zigbuild clippy --locked --target "$target" --workspace --all-targets "$@" \
        -- ${clippy_flags[@]+"${clippy_flags[@]}"}
}

cross "$linux" --exclude chatter-desktop
cross "$windows"
echo "cross-build: Linux and Windows build and Clippy clean"
