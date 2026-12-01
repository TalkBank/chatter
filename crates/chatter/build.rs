//! Stamp the CLI's build identity into `BUILD_HASH` for `chatter --version`.
//!
//! The stamp reads `<version>-source-<16 hex digits>`. The digest covers every
//! build input of this binary: the package source of every workspace crate it
//! links (this crate, the model, parsers, grammar including its generated
//! `src/parser.c`, transforms, cache, LLM and CLAN-bridge crates, minus their
//! test, bench and example targets), the workspace manifest, `Cargo.lock`, the
//! compiler release, target, profile and enabled features. It changes when and
//! only when one of those changes: there is no clock component, and Cargo
//! reruns this script whenever any listed input changes. See
//! `talkbank_build::BinaryIdentity` for the exact rules and what is not covered.
//!
//! It is not an executable checksum (installation may re-sign the binary) or a
//! Git revision: it needs no repository, and a build from a published package
//! covers that package and its lockfile.

fn main() -> Result<(), Box<dyn std::error::Error>> {
    talkbank_build::BinaryIdentity::for_build_script()?.emit("BUILD_HASH");
    Ok(())
}
