//! A runtime writer cannot repair source files already compiled into itself.

use std::fs;
use std::process::Command;

/// Guards: Stale bootstrap inputs refuse before any runtime artifact write
/// Kind: journey
/// Not a type: The generator phase graph requires current bootstrap sources before a runtime
///   artifact plan can be created. Its checked output ownership cannot repair source code already
///   compiled into the running executable. One real spec_gen child receives a deliberately stale
///   private registry. Exact refusal stderr and absence of both the published error documentation
///   and the model-source output directories qualify the executable phase boundary.
/// State: A private temporary checkout contains the source-only registry and required root markers.
///   The actual built generator child provides exit stderr and noncreation observations. Child cwd
///   and --repo-root are explicit.
/// Concurrency: The temporary checkout and child are invocation-owned. The committed checkout is
///   never a write destination and no shared environment is mutated.
#[test]
fn stale_bootstrap_sources_refuse_before_any_artifact_write() -> std::io::Result<()> {
    let fixture = tempfile::tempdir()?;
    let root = fixture.path();
    fs::create_dir_all(root.join("spec/rules"))?;
    fs::create_dir_all(root.join("spec/codes"))?;
    fs::create_dir_all(root.join("crates"))?;
    fs::write(root.join("Cargo.toml"), "# isolated artifact fixture\n")?;
    fs::write(
        root.join("spec/codes/error-codes.toml"),
        "[[code]]\ncode = 'E999'\nvariant = 'BootstrapExample'\nsummary = 'Bootstrap example.'\nkind = 'Invalidity'\nstatus = 'implemented'\n",
    )?;
    let result = Command::new(env!("CARGO_BIN_EXE_spec_gen"))
        .arg("--repo-root")
        .arg(root)
        .current_dir(root)
        .output()?;
    assert_eq!(result.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&result.stderr).contains("bootstrap sources are stale"));
    assert!(!root.join("docs/errors").try_exists()?);
    assert!(!root.join("crates/talkbank-model").try_exists()?);
    Ok(())
}
