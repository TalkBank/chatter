//! Stamp the binary's build identity into `BUILD_HASH` for
//! `chatter-languages --version`.
//!
//! Same scheme as `chatter`'s build script: the stamp reads
//! `<version>-source-<16 hex digits>` and covers every build input of this
//! binary (the package source of every workspace crate it links, the workspace
//! manifest, `Cargo.lock`, the compiler, target, profile and features). The
//! fleet deploy verifies each shipped binary by this stamp, so a binary
//! without one cannot be told apart from an older build. See
//! `talkbank_build::BinaryIdentity` for the exact rules.

fn main() -> Result<(), Box<dyn std::error::Error>> {
    talkbank_build::BinaryIdentity::for_build_script()?.emit("BUILD_HASH");
    Ok(())
}
