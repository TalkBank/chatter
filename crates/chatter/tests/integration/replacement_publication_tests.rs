//! In-place commands must preserve originals on real publication failures.

use crate::common::chatter_cmd;
use std::fs;

const FIX_SOURCE: &str =
    include_str!("../../../../spec/rules/E241/xx-before-an-utterance-with-a-broken-mor-tier.cha");
#[cfg(unix)]
const TRANSFORM_SOURCE: &str = include_str!("../../../../corpus/reference/annotation/retrace.cha");

/// Guards: A refused repair (read-only file) leaves its bytes, does not stop a later admitted
///   file in the same batch, and the later file gets its exact authored repair
/// Kind: journey
/// Not a type: SourceFix privately retains the exact planning snapshot and PostCheckedFix, and
///   publication consumes those owners. The read-only bit is the filesystem's, observed at
///   admission; batch continuation after one refusal is the command's exit policy.
/// State: One owned directory holds the authored E241 source twice, one copy read-only. Real
///   selected CLI children qualify single-file refusal, mixed-batch continuation and exact
///   repaired bytes. The read-only bit is cleared before the directory is removed.
/// Concurrency: The existing selected CLI helper supplies isolated cache configuration. Parent
///   environment and other files are untouched.
#[test]
fn refused_repair_does_not_stop_a_later_admitted_file() {
    let directory = tempfile::tempdir().unwrap();
    let refused = directory.path().join("refused.cha");
    let accepted = directory.path().join("accepted.cha");
    fs::write(&refused, FIX_SOURCE).unwrap();
    let writable = fs::metadata(&refused).unwrap().permissions();
    let mut readonly = writable.clone();
    readonly.set_readonly(true);
    fs::set_permissions(&refused, readonly).unwrap();
    let first = chatter_cmd()
        .arg("fix")
        .arg(&refused)
        .arg("--apply")
        .output()
        .unwrap();
    fs::write(&accepted, FIX_SOURCE).unwrap();
    let batch = chatter_cmd()
        .arg("fix")
        .arg(&refused)
        .arg(&accepted)
        .arg("--apply")
        .output()
        .unwrap();
    let names = {
        let mut names: Vec<String> = fs::read_dir(directory.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    };
    fs::set_permissions(&refused, writable).unwrap();
    assert_eq!(first.status.code(), Some(1), "{first:?}");
    assert!(String::from_utf8_lossy(&first.stdout).contains("0 fix(es) applied"));
    assert_eq!(batch.status.code(), Some(1), "{batch:?}");
    assert_eq!(fs::read_to_string(&refused).unwrap(), FIX_SOURCE);
    let expected = FIX_SOURCE.replace("I said xx today", "I said xxx today");
    assert_ne!(expected, FIX_SOURCE);
    assert_eq!(fs::read_to_string(&accepted).unwrap(), expected);
    assert_eq!(names, ["accepted.cha", "refused.cha"]);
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
