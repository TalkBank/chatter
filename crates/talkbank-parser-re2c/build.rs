// Build scripts run at build time, not runtime. Panics here fail
// `cargo build`, which is the intended behaviour for missing files
// or invalid embedded data.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

/// The lexer's source digest, set by Cargo for this direct dependent from the
/// `source_fingerprint` metadata of the `talkbank_lexer_re2c` links key.
const LEXER_FINGERPRINT: &str = "DEP_TALKBANK_LEXER_RE2C_SOURCE_FINGERPRINT";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-env-changed={LEXER_FINGERPRINT}");
    let root = std::path::PathBuf::from(
        std::env::var_os("CARGO_MANIFEST_DIR").ok_or("missing CARGO_MANIFEST_DIR")?,
    );
    let parser = talkbank_build::SourceFingerprint::read_tree(&root.join("src"))?;
    let lexer = std::env::var(LEXER_FINGERPRINT)
        .map_err(|error| format!("{LEXER_FINGERPRINT} not set by Cargo: {error}"))?;
    // Both digests are fixed-width hexadecimal, so their concatenation is
    // unambiguous: the parser's own tree, then the lexer's.
    println!("cargo:rustc-env=TALKBANK_PARSER_SOURCE_FINGERPRINT={parser}{lexer}");
    Ok(())
}
