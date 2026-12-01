//! Exercise the real Node symbol generator against an isolated checkout.

use std::fs;
use std::process::Command;

use anyhow::Result;

/// Guards: Phon symbol generation checks both destinations before writing, preserves a prior
///   file on a failed stage and reports drift without publishing.
/// Kind: journey
/// Not a type: A complete rendered set can withhold publication until destination admission.
///   The real filesystem determines whether a destination is a directory, whether a kernel
///   write fails and whether the original bytes and aliases survive without a leaked stage.
/// State: A temporary checkout holds the actual generator, its source labels and two destinations.
///   Node and rustfmt run as subprocesses. Unix also uses a child-local file-size limit.
/// Concurrency: Each test owns its checkout. The limit and signal disposition affect only one child.
#[test]
fn phon_symbol_outputs_survive_obstruction_and_failed_stage() -> Result<()> {
    let checkout = tempfile::tempdir()?;
    let root = checkout.path();
    let scripts = root.join("spec/symbols");
    fs::create_dir_all(&scripts)?;
    let sources = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../symbols");
    for name in [
        "registry.js",
        "generated_output.js",
        "generate_phon_tier_labels.js",
        "phon_tier_labels.json",
    ] {
        fs::copy(sources.join(name), scripts.join(name))?;
    }
    let command = scripts.join("generate_phon_tier_labels.js");
    let grammar_output = root.join("grammar/src");
    let model_output = root.join("crates/talkbank-model/src/generated");
    let grammar = grammar_output.join("generated_phon_tier_labels.js");
    let model = model_output.join("phon_tier_labels.rs");
    fs::create_dir_all(grammar_output)?;
    fs::write(&grammar, "prior grammar\n")?;
    fs::create_dir_all(&model)?;
    let linked = root.join("prior-grammar.js");
    fs::hard_link(&grammar, &linked)?;

    let refused = Command::new("node").arg(&command).output()?;
    assert!(!refused.status.success());
    assert_eq!(fs::read(&grammar)?, b"prior grammar\n");
    let error = String::from_utf8_lossy(&refused.stderr);
    assert!(error.contains("phon_tier_labels.rs"), "{error}");

    fs::remove_dir(&model)?;
    let current = Command::new("node").arg(&command).output()?;
    assert!(
        current.status.success(),
        "{}",
        String::from_utf8_lossy(&current.stderr)
    );
    assert!(fs::read_to_string(&grammar)?.contains("PHON_TIER_PREFIXES"));
    assert_eq!(fs::read(linked)?, b"prior grammar\n");

    let correct = fs::read(&model)?;
    let prior = b"previous complete Rust file\n";
    fs::write(&model, prior)?;
    let drift = Command::new("node").arg(&command).arg("--check").output()?;
    assert_eq!(drift.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&drift.stderr).contains("STALE:"));
    assert_eq!(fs::read(&model)?, prior);

    #[cfg(unix)]
    {
        let limited = Command::new("sh")
            .args([
                "-c",
                "trap '' XFSZ; ulimit -f 1 || exit 90; exec node \"$@\"",
                "symbol-write-limit",
            ])
            .arg(&command)
            .output()?;
        let error = String::from_utf8_lossy(&limited.stderr);
        assert_eq!(limited.status.code(), Some(1), "{error}");
        assert!(error.contains("EFBIG"), "{error}");
        assert_eq!(fs::read(&model)?, prior);
        let names = fs::read_dir(&model_output)?
            .map(|entry| entry.map(|entry| entry.file_name()))
            .collect::<Result<Vec<_>, _>>()?;
        assert_eq!(names, ["phon_tier_labels.rs"]);
    }

    let repaired = Command::new("node").arg(&command).output()?;
    assert!(
        repaired.status.success(),
        "{}",
        String::from_utf8_lossy(&repaired.stderr)
    );
    assert_eq!(fs::read(&model)?, correct);
    Ok(())
}
