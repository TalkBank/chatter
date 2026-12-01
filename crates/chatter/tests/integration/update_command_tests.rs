//! Native receipt decoding and command help contracts for the in-process updater.

use crate::common::{CliHarness, combined_output};
use std::process::Output;

enum ReceiptCase {
    Missing,
    Malformed,
    OtherPackage,
    OtherInstallation,
    OtherSource,
}

/// Own the actual receipt bytes and isolated child environment together. Valid
/// authored receipts always point at a foreign install root, so these contracts
/// finish at admission without downloads or executable replacement.
struct ReceiptFixture {
    harness: CliHarness,
    root: tempfile::TempDir,
}

impl ReceiptFixture {
    fn new(case: ReceiptCase) -> Self {
        let fixture = Self {
            harness: CliHarness::new().expect("isolated command harness"),
            root: tempfile::tempdir().expect("receipt root"),
        };
        match case {
            ReceiptCase::Missing => {}
            ReceiptCase::Malformed => std::fs::write(
                fixture
                    .root
                    .path()
                    .join(concat!(env!("CARGO_PKG_NAME"), "-receipt.json")),
                b"not a receipt",
            )
            .expect("write malformed receipt"),
            ReceiptCase::OtherPackage => fixture.write_receipt("unrelated-package", "TalkBank"),
            ReceiptCase::OtherInstallation => {
                fixture.write_receipt(env!("CARGO_PKG_NAME"), "TalkBank")
            }
            ReceiptCase::OtherSource => {
                fixture.write_receipt(env!("CARGO_PKG_NAME"), "unrelated-owner")
            }
        }
        fixture
    }

    fn write_receipt(&self, package: &str, owner: &str) {
        let receipt = serde_json::json!({
            "install_prefix": self.root.path().join("other-installation"),
            "binaries": ["chatter"],
            "source": {
                "release_type": "github", "owner": owner,
                "name": "chatter", "app_name": package,
            },
            "version": "0.29.0",
            "provider": { "source": "cargo-dist", "version": "0.33.0" },
            "modify_path": false,
        });
        std::fs::write(
            self.root.path().join(format!("{package}-receipt.json")),
            serde_json::to_vec(&receipt).expect("receipt JSON"),
        )
        .expect("write isolated receipt");
    }

    fn observe(self) -> Output {
        self.harness
            .streaming_command()
            .args(["experimental", "update"])
            .env_remove("AXOUPDATER_CONFIG_WORKING_DIR")
            .env("AXOUPDATER_CONFIG_PATH", self.root.path())
            .env_remove("CHATTER_GITHUB_TOKEN")
            .output()
            .expect("observe native receipt admission")
    }
}

// Test concurrency chatter-update-command-tests-isolation: each receipt owner retains its unique
// roots through child completion. Only child environment variables change, with both axoupdater
// configuration overrides explicitly controlled and no parent mutations.

// Test state chatter-update-command-tests-state: unique temporary receipt roots and CliHarness
// child environments exercise actual file decoding or help output. Every valid receipt targets a
// foreign installation, so these native observations finish before network or replacement effects.
// Scripted updater tests separately cover update outcomes.

/// Guards: Native current receipt bytes select exact admission failures
/// Kind: contract
/// Not a type: InstalledUpdater consumes the exact loaded backend after source and installation
///   admission. The shared typed effect double pins raw policy and execution outcomes.
///   ReceiptFixture owns its native receipt bytes and isolated CliHarness until its consuming
///   observation completes.  Actual axoupdater decoding and child completion must distinguish
///   missing malformed unrelated-package foreign-installation and foreign-source bytes and preserve
///   exit two plus the reinstall URL.
/// State: [chatter-update-command-tests-state]
/// Concurrency: [chatter-update-command-tests-isolation]
#[test]
fn only_current_receipts_reach_executable_admission() {
    for (case, expected) in [
        (ReceiptCase::Missing, "Unable to load receipt"),
        (
            ReceiptCase::Malformed,
            "Unable to read installation information",
        ),
        (ReceiptCase::OtherPackage, "Unable to load receipt"),
        (
            ReceiptCase::OtherInstallation,
            "another executable installation",
        ),
        (
            ReceiptCase::OtherSource,
            "official TalkBank/chatter release source",
        ),
    ] {
        let output = ReceiptFixture::new(case).observe();
        assert_eq!(output.status.code(), Some(1));
        let message = combined_output(&output);
        assert!(message.contains(expected), "{message}");
        assert!(
            message.contains("https://github.com/TalkBank/chatter/releases/latest"),
            "{message}"
        );
    }
}

/// Guards: Experimental help exposes current in process update guidance
/// Kind: journey
/// Not a type: InstalledUpdater consumes the exact loaded backend after source and installation
///   admission. The shared typed effect double pins raw policy and execution outcomes.
///   ReceiptFixture owns its native receipt bytes and isolated CliHarness until its consuming
///   observation completes.  Actual clap group and leaf help bytes must complete successfully
///   expose update and describe experimental in-process official-installer behavior.
/// State: [chatter-update-command-tests-state]
/// Concurrency: [chatter-update-command-tests-isolation]
#[test]
fn update_help_describes_in_process_self_update() {
    let harness = CliHarness::new().expect("isolated help harness");
    let group = harness
        .streaming_command()
        .args(["experimental", "--help"])
        .output()
        .expect("group help");
    assert!(group.status.success());
    let group = String::from_utf8(group.stdout).expect("UTF-8 help");
    assert!(group.contains("Usage: chatter experimental"), "{group}");
    assert!(
        group
            .lines()
            .any(|line| line.trim_start().starts_with("update")),
        "{group}"
    );
    let leaf = harness
        .streaming_command()
        .args(["experimental", "update", "--help"])
        .output()
        .expect("update help");
    assert!(leaf.status.success());
    let leaf = String::from_utf8(leaf.stdout).expect("UTF-8 help");
    for expected in ["experimental", "in-process", "official chatter installer"] {
        assert!(leaf.contains(expected), "{expected}: {leaf}");
    }
}
