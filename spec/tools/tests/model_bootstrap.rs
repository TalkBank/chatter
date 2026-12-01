//! Exercise the source-only executable on absent, changed and rejected inputs.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use anyhow::Result;

fn generate(root: &Path) -> std::io::Result<Output> {
    Command::new(env!("CARGO_BIN_EXE_model_sources_gen"))
        .arg("--repo-root")
        .arg(root)
        .output()
}

#[cfg(unix)]
fn generate_with_write_limit(root: &Path) -> std::io::Result<Output> {
    // Let the kernel return EFBIG to the generator so its failure cleanup runs.
    Command::new("sh")
        .args([
            "-c",
            "trap '' XFSZ; ulimit -f 1 || exit 90; exec \"$@\"",
            "model-bootstrap-write-limit",
            env!("CARGO_BIN_EXE_model_sources_gen"),
            "--repo-root",
        ])
        .arg(root)
        .output()
}

fn registry(summary: &str) -> String {
    format!(
        "[[code]]\ncode = 'E999'\nvariant = 'BootstrapExample'\n\
         summary = '{summary}'\nkind = 'Invalidity'\nstatus = 'implemented'\n"
    )
}

/// Guards: Source bootstrap creates absent outputs, retains unchanged mtimes and preserves the
///   prior model source on invalid input or an actual partial write.
/// Kind: journey
/// Not a type: Only a fully written and synchronized stage can install a file. A one-block file
///   limit on Unix must produce a real EFBIG and discard the partial stage with the destination
///   and its mtime intact. The executable must also leave byte-identical and unrelated files alone.
/// State: One private temporary checkout holds the raw registry named generated outputs and
///   unrelated authored control. Real generator children and filesystem timestamps are required
///   for persistence, failure cleanup and no-rewrite effects.
/// Concurrency: All source mutations and child runs are sequential within one owned checkout. No
///   global environment or shared output path is modified. Only the limited child receives a
///   file-size limit and signal disposition.
#[test]
fn absent_model_sources_bootstrap_then_follow_changed_input_without_rewriting_unchanged_files()
-> Result<()> {
    let fixture = tempfile::tempdir()?;
    let root = fixture.path();
    fs::create_dir_all(root.join("spec/rules"))?;
    fs::create_dir_all(root.join("spec/codes"))?;
    let errors = root.join("crates/talkbank-model/src/errors");
    fs::create_dir_all(&errors)?;
    fs::write(root.join("Cargo.toml"), "# isolated artifact fixture\n")?;
    fs::write(errors.join("handwritten.rs"), "preserve this owner\n")?;
    let input = root.join("spec/codes/error-codes.toml");
    fs::write(&input, registry("Initial bootstrap description."))?;
    let first = generate(root)?;
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    let codes = errors.join("codes/generated_error_code.rs");
    let kinds = errors.join("generated_diagnostic_kind.rs");
    assert!(fs::read_to_string(&codes)?.contains("Initial bootstrap description."));
    assert!(fs::read_to_string(&kinds)?.contains("ErrorCode::BootstrapExample"));

    let bytes = fs::read(&codes)?;
    let stamp = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000);
    fs::File::options()
        .write(true)
        .open(&codes)?
        .set_times(fs::FileTimes::new().set_modified(stamp))?;
    let second = generate(root)?;
    assert!(second.status.success());
    assert_eq!(fs::read(&codes)?, bytes);
    assert_eq!(fs::metadata(&codes)?.modified()?, stamp);

    let changed_summary = "Changed bootstrap description. ".repeat(120);
    fs::write(&input, registry(changed_summary.trim_end()))?;
    #[cfg(unix)]
    {
        let refused = generate_with_write_limit(root)?;
        let stderr = String::from_utf8_lossy(&refused.stderr);
        assert_eq!(refused.status.code(), Some(1), "{stderr}");
        assert!(stderr.contains("generated_error_code.rs"), "{stderr}");
        assert!(stderr.contains("File too large"), "{stderr}");
        let preserved = fs::read(&codes)?;
        assert!(
            preserved == bytes,
            "partial write changed the old file ({} bytes became {})",
            bytes.len(),
            preserved.len()
        );
        assert_eq!(fs::metadata(&codes)?.modified()?, stamp);
        assert_eq!(fs::read_dir(errors.join("codes"))?.count(), 1);
    }

    let changed = generate(root)?;
    assert!(changed.status.success());
    let new_bytes = fs::read(&codes)?;
    assert_ne!(new_bytes, bytes);
    assert!(String::from_utf8_lossy(&new_bytes).contains("Changed bootstrap description."));
    assert_eq!(
        fs::read_to_string(errors.join("handwritten.rs"))?,
        "preserve this owner\n"
    );

    fs::write(&input, "invalid registry")?;
    assert!(!generate(root)?.status.success());
    assert_eq!(
        fs::read(&codes)?,
        new_bytes,
        "rejected inputs must not replace admitted output"
    );
    Ok(())
}
