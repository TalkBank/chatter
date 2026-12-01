//! In-place commands must preserve originals on real publication failures.

use crate::common::chatter_cmd;
use std::fs;

const FIX_SOURCE: &str =
    include_str!("../../../../spec/rules/E241/xx-before-an-utterance-with-a-broken-mor-tier.cha");
#[cfg(unix)]
const TRANSFORM_SOURCE: &str = include_str!("../../../../corpus/reference/annotation/retrace.cha");

/// Guards: Refused linked repair retains both names while a later safe repair completes
/// Kind: journey
/// Not a type: SourceSnapshot alone constructs PreparedNormalization through its actual
///   normalization operation. SourceFix privately retains the exact planning snapshot and
///   PostCheckedFix produced by fixed diagnosis and post-checking. Publication consumes those
///   associated owners. The former independently supplied snapshot/fix pairing and WrongSource
///   runtime comparison are removed. Destination and completed staging remain private consuming
///   capabilities.  Actual CLI completion must retain refusal status one zero applied summary and
///   both hardlinked file bytes. Supported native metadata platforms additionally run a later safe
///   file in the same batch and preserve its exact authored repair.
/// State: One owned directory holds the authored E241 source its hardlink and a later independent
///   input. Real selected CLI children qualify single-file refusal and on supported metadata
///   platforms mixed-batch continuation plus exact repaired bytes.
/// Concurrency: Both command phases reuse the same owned hardlink fixture. The existing selected
///   CLI helper supplies isolated cache configuration. Parent environment and other files are
///   untouched.
#[test]
fn refused_repair_does_not_stop_a_later_admitted_file() {
    let directory = tempfile::tempdir().unwrap();
    let refused = directory.path().join("refused.cha");
    #[cfg(any(target_os = "macos", target_os = "linux", windows))]
    let accepted = directory.path().join("accepted.cha");
    fs::write(&refused, FIX_SOURCE).unwrap();
    fs::hard_link(&refused, directory.path().join("alias.cha")).unwrap();
    let first = chatter_cmd()
        .arg("fix")
        .arg(&refused)
        .arg("--apply")
        .output()
        .unwrap();
    assert_eq!(first.status.code(), Some(1), "{first:?}");
    assert_eq!(fs::read_to_string(&refused).unwrap(), FIX_SOURCE);
    assert_eq!(
        fs::read_to_string(directory.path().join("alias.cha")).unwrap(),
        FIX_SOURCE
    );
    assert!(String::from_utf8_lossy(&first.stdout).contains("0 fix(es) applied"));
    #[cfg(any(target_os = "macos", target_os = "linux", windows))]
    {
        fs::write(&accepted, FIX_SOURCE).unwrap();
        let result = chatter_cmd()
            .arg("fix")
            .arg(&refused)
            .arg(&accepted)
            .arg("--apply")
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(1), "{result:?}");
        assert_eq!(fs::read_to_string(&refused).unwrap(), FIX_SOURCE);
        let expected = FIX_SOURCE.replace("I said xx today", "I said xxx today");
        assert_ne!(expected, FIX_SOURCE);
        assert_eq!(fs::read_to_string(&accepted).unwrap(), expected);
    }
}

#[cfg(unix)]
/// Guards: Kernel enforced file size termination preserves repair and transform sources
/// Kind: contract
/// Not a type: SourceSnapshot alone constructs PreparedNormalization through its actual
///   normalization operation. SourceFix privately retains the exact planning snapshot and
///   PostCheckedFix produced by fixed diagnosis and post-checking. Publication consumes those
///   associated owners. The former independently supplied snapshot/fix pairing and WrongSource
///   runtime comparison are removed. Destination and completed staging remain private consuming
///   capabilities.  The actual child kernel limit sends SIGXFSZ during a staged write. Both fix and
///   retag normal command entry points must leave source bytes intact even when process termination
///   prevents Rust cleanup.
/// State: Each operation owns an authored source and a real shell-launched CLI child. The shell
///   sets a local file-size limit, and native SIGXFSZ status plus source readback qualify
///   preservation during forced termination before Rust cleanup.
/// Concurrency: Each child receives the selected CLI environment and its own kernel limit. Source
///   paths are unique per operation. Parent limits signal disposition and environment are
///   unchanged.
#[test]
fn kernel_write_failure_keeps_repair_and_transform_sources() {
    use std::os::unix::process::ExitStatusExt;
    use std::process::Command;

    enum Operation {
        Repair,
        Retag,
    }
    for operation in [Operation::Repair, Operation::Retag] {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("input.cha");
        let (source, args): (&str, &[&str]) = match operation {
            Operation::Repair => (FIX_SOURCE, &["fix", "--apply"]),
            Operation::Retag => (
                TRANSFORM_SOURCE,
                &[
                    "experimental",
                    "transform",
                    "retag-language",
                    "--from",
                    "eng",
                    "--to",
                    "spa",
                    "--apply",
                ],
            ),
        };
        fs::write(&path, source).unwrap();
        let selected = chatter_cmd();
        let mut child = Command::new("/bin/sh");
        child
            .args(["-c", "ulimit -f 0; exec \"$@\"", "replacement-write-test"])
            .arg(selected.get_program())
            .args(args)
            .arg(&path);
        for (key, value) in selected.get_envs() {
            match value {
                Some(value) => {
                    child.env(key, value);
                }
                None => {
                    child.env_remove(key);
                }
            }
        }
        let result = child.output().unwrap();
        assert_eq!(result.status.signal(), Some(libc::SIGXFSZ), "{result:?}");
        assert_eq!(fs::read_to_string(&path).unwrap(), source);
    }
}
