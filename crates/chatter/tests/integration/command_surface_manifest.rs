// Test code: the panic-family clippy lints are relaxed by policy
// (assertions and fixture unwraps are the testing idiom); the
// workspace [lints] table holds production code to deny.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::todo,
    clippy::unimplemented
)]

//! Release-facing manifest for the published `chatter` command surface.
//!
//! This keeps the current top-level subcommand vocabulary explicit so deeper
//! refactors can tighten internals without accidentally drifting the CLI.

use std::collections::BTreeSet;

use crate::common::{
    CliHarness,
    command_surface::{SURFACE_GROUPS, SurfaceScope, UNPUBLISHED_TOP_LEVEL},
    json_output::SuccessfulJson,
};

fn listed_commands(help: &str) -> BTreeSet<String> {
    let mut commands = BTreeSet::new();
    let mut in_commands = false;

    for line in help.lines() {
        let trimmed = line.trim();
        if trimmed == "Commands:"
            || trimmed.ends_with("Commands:")
            || trimmed.ends_with("Converters:")
            || trimmed.ends_with("Aliases:")
            || trimmed.starts_with("Not Available")
        {
            in_commands = true;
            continue;
        }

        if !in_commands {
            continue;
        }

        if trimmed == "Options:" {
            break;
        }

        // A command entry begins at EXACTLY two spaces of indent. Wrapped
        // continuation lines of a long description are indented far further, and
        // taking the first word of any indented line swept them in: a
        // description mentioning ASR yielded a phantom command `ASR`. That went
        // unnoticed because the only assertion was manifest ⊆ live, where extra
        // junk in `live` is harmless. It becomes fatal the moment the other
        // direction is checked, which is the direction that catches real drift.
        if line.starts_with("  ")
            && !line.starts_with("   ")
            && !trimmed.is_empty()
            && let Some(command) = trimmed.split_whitespace().next()
        {
            commands.insert(command.to_string());
        }
    }

    commands
}

fn top_level_help() -> &'static str {
    static TOP_LEVEL: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    TOP_LEVEL.get_or_init(|| {
        let harness = CliHarness::new().expect("isolated help harness");
        let output = harness.run_output(&["--help"]).expect("native help output");
        crate::common::assert_success(&output, "native command help");
        String::from_utf8(output.stdout).expect("UTF-8 help output")
    })
}

fn manifest_commands(scope: SurfaceScope) -> BTreeSet<&'static str> {
    SURFACE_GROUPS
        .iter()
        .filter(|group| group.scope == scope)
        .flat_map(|group| group.commands.iter().copied())
        .collect()
}

// Test concurrency chatter-command-surface-manifest-isolation: onceLock serializes the single
// immutable top-level help observation. Each remaining subprocess uses a test-owned harness,
// without parent environment mutations or report publication.

// Test state chatter-command-surface-manifest-state: immutable compile-time manifest and one read-
// only process-wide help snapshot. Real isolated child commands qualify clap help and discovery
// bytes. Only the documentation contract reads the actual book file.

/// Guards: Published commands all appear in the actual top-level help
/// Kind: contract
/// Not a type: SurfaceManifest privately admits the immutable literal inventory during const
///   evaluation, so duplicate raw commands, empty groups, absent coverage and missing rationale
///   fail compilation. This replaces the vacuous set-projected uniqueness test and the runtime
///   metadata test. One actual completed top-level help observation is borrowed by three consumers.
///   SuccessfulJson binds discovery bytes to successful native process completion. Actual clap help
///   text must expose every admitted manifest name and continue to omit the removed analyze
///   spelling. Const inventory validity cannot prove executable help rendering.
/// State: [chatter-command-surface-manifest-state]
/// Concurrency: [chatter-command-surface-manifest-isolation]
#[test]
fn top_level_help_lists_all_manifested_commands() {
    let commands = listed_commands(top_level_help());
    for command in manifest_commands(SurfaceScope::TopLevel) {
        assert!(
            commands.contains(command),
            "top-level help is missing manifested command `{command}`"
        );
    }
    assert!(
        !commands.contains("analyze"),
        "stale removed command `analyze` reappeared in top-level help"
    );
}

/// Every top-level command is accounted for: published, or excluded with a
/// reason. This is the direction the manifest could not check.
///
/// `top_level_help_lists_all_manifested_commands` asserts manifest ⊆ help,
/// which catches a command being REMOVED. Nothing asserted help ⊆ manifest, so
/// a command could be ADDED to the CLI and belong to no group, carry no
/// coverage expectation, and appear in no documentation, with every gate green.
/// Guards: Every native top-level command has current publication accounting
/// Kind: contract
/// Not a type: SurfaceManifest privately admits the immutable literal inventory during const
///   evaluation, so duplicate raw commands, empty groups, absent coverage and missing rationale
///   fail compilation. This replaces the vacuous set-projected uniqueness test and the runtime
///   metadata test. One actual completed top-level help observation is borrowed by three consumers.
///   SuccessfulJson binds discovery bytes to successful native process completion. Actual command
///   help must match the published manifest plus explicit exclusions in both directions, with no
///   stale or overlapping exclusion. The runtime CLI remains an independently authored external
///   surface.
/// State: [chatter-command-surface-manifest-state]
/// Concurrency: [chatter-command-surface-manifest-isolation]
#[test]
fn every_top_level_command_is_published_or_declared_unpublished() {
    let live = listed_commands(top_level_help());
    let published = manifest_commands(SurfaceScope::TopLevel);
    let unpublished: BTreeSet<&str> = UNPUBLISHED_TOP_LEVEL
        .iter()
        .map(|(name, _)| *name)
        .collect();

    for command in &live {
        // `help` is clap's own built-in, not part of chatter's surface.
        if command == "help" {
            continue;
        }
        assert!(
            published.contains(command.as_str()) || unpublished.contains(command.as_str()),
            "top-level command `{command}` is in `chatter --help` but is neither in the \
             release-facing manifest nor declared unpublished. Add it to SURFACE_GROUPS with \
             coverage expectations, or to UNPUBLISHED_TOP_LEVEL with the reason it is excluded."
        );
    }

    // The exclusion list must not rot either: a name here that no longer
    // exists is a stale exclusion silently covering nothing.
    for (command, reason) in UNPUBLISHED_TOP_LEVEL {
        assert!(
            live.contains(*command),
            "`{command}` is declared unpublished ({reason}) but no longer appears in \
             `chatter --help`; remove the stale exclusion"
        );
        assert!(
            !published.contains(command),
            "`{command}` is both manifested as published and declared unpublished"
        );
    }
}

/// Every PUBLISHED command appears in the CLI reference page.
///
/// A command a user cannot find is, for that user, a command that does not
/// exist. `update` shipped in the binary and in the manifest while the CLI
/// reference never named it once, which no gate could see, because the only
/// documentation check in this repo is a blocklist of strings known to be dead:
/// it detects a doc mentioning something REMOVED and is structurally blind to a
/// doc omitting something ADDED.
///
/// Deliberately scoped to published commands. The experimental ones are listed
/// on the page as a group, and holding them to per-command documentation would
/// be asserting a policy nobody has adopted.
/// Guards: Every published command is named in the maintained book
/// Kind: contract
/// Not a type: SurfaceManifest privately admits the immutable literal inventory during const
///   evaluation, so duplicate raw commands, empty groups, absent coverage and missing rationale
///   fail compilation. This replaces the vacuous set-projected uniqueness test and the runtime
///   metadata test. One actual completed top-level help observation is borrowed by three consumers.
///   SuccessfulJson binds discovery bytes to successful native process completion. Actual Markdown
///   bytes must contain each chatter command spelling. Compile-time manifest admission cannot
///   establish external documentation coverage.
/// State: [chatter-command-surface-manifest-state]
/// Concurrency: [chatter-command-surface-manifest-isolation]
#[test]
fn published_commands_appear_in_the_cli_reference() {
    let page_path = talkbank_repo::root()
        .expect("runtime chatter checkout")
        .join("book/src/chatter/user-guide/cli-reference.md");
    let page = std::fs::read_to_string(&page_path)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", page_path.display()));

    let missing: Vec<&str> = manifest_commands(SurfaceScope::TopLevel)
        .into_iter()
        .filter(|command| !page.contains(&format!("chatter {command}")))
        .collect();

    assert!(
        missing.is_empty(),
        "published commands missing from book/src/chatter/user-guide/cli-reference.md: {missing:?}"
    );
}

/// An independent public-surface oracle catches missing leaves and mismatched
/// semantics while argument details are derived exclusively from clap.
/// Guards: Native discovery enumerates exact leaves arguments semantics and exit codes
/// Kind: journey
/// Not a type: SurfaceManifest privately admits the immutable literal inventory during const
///   evaluation, so duplicate raw commands, empty groups, absent coverage and missing rationale
///   fail compilation. This replaces the vacuous set-projected uniqueness test and the runtime
///   metadata test. One actual completed top-level help observation is borrowed by three consumers.
///   SuccessfulJson binds discovery bytes to successful native process completion. Actual
///   commands-list JSON must expose the authored leaf population and exact statuses, agree with
///   every real leaf help flag, and preserve maturity and effect policies. Typed discovery
///   admission cannot prove this external JSON and executable wiring.
/// State: [chatter-command-surface-manifest-state]
/// Concurrency: [chatter-command-surface-manifest-isolation]
#[test]
fn machine_discovery_covers_executable_leaves_and_their_help() {
    let harness = CliHarness::new().expect("isolated harness");
    let output = harness
        .run_output(&["commands", "list", "--format", "json"])
        .expect("discovery");
    let observed = SuccessfulJson::admit(output).expect("completed command discovery");
    let catalog = observed.value();
    assert_eq!(catalog["schema"], "chatter.commands.v1");
    let statuses = catalog["exit_codes"]
        .as_array()
        .expect("process exit contract");
    let observed: Vec<_> = statuses
        .iter()
        .map(|status| {
            (
                status["code"].as_u64().expect("numeric code"),
                status["status"].as_str().expect("status name"),
            )
        })
        .collect();
    assert_eq!(
        observed,
        vec![
            (0, "success"),
            (1, "failed"),
            (2, "usage"),
            (3, "internal"),
            (4, "needs_review"),
            (130, "interrupted")
        ]
    );
    let help = top_level_help();
    for status in statuses {
        let code = status["code"].as_u64().expect("numeric status");
        let meaning = status["meaning"].as_str().expect("meaning");
        assert!(
            help.lines().any(|line| {
                line.trim()
                    .strip_prefix(&format!("{code} "))
                    .is_some_and(|tail| tail.trim() == meaning)
            }),
            "help must publish exit {code}: {meaning}"
        );
    }
    let entries = catalog["commands"].as_array().expect("command array");
    let expected: BTreeSet<&str> = [
        "validate",
        "fix",
        "format",
        "new",
        "watch",
        "schema",
        "cache stats",
        "cache clear",
        "convert to-json",
        "convert from-json",
        "inspect alignment",
        "inspect words",
        "inspect overlaps",
        "inspect linkers",
        "checks list",
        "checks explain",
        "commands list",
        "commands show",
        "experimental update",
        "experimental speakers map",
        "experimental speakers match",
        "experimental speakers replay",
        "experimental speakers suggest",
        "experimental speakers rediarize",
        "experimental speakers scan",
        "experimental review scripted",
        "experimental review interactive",
        "experimental transform language-runs",
        "experimental transform retag-language",
        "experimental transform primary-language",
        "experimental transform drop-redundant-precodes",
        "experimental transform tag-languages",
        "experimental transform tag-word-languages",
        "experimental transform reorder-languages",
        "experimental transform join-retrace",
        "experimental transform redact",
    ]
    .into_iter()
    .collect();
    let actual: BTreeSet<String> = entries
        .iter()
        .map(|entry| {
            entry["path"]
                .as_array()
                .expect("path")
                .iter()
                .map(|word| word.as_str().expect("path word"))
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect();
    assert_eq!(actual, expected.into_iter().map(str::to_owned).collect());
    assert_eq!(actual.len(), entries.len(), "no duplicate paths");
    for entry in entries {
        let path: Vec<&str> = entry["path"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        if path.starts_with(&["experimental", "review"]) {
            assert_eq!(entry["semantics"]["stdout"], "no_result");
        }
        let mut command = harness.chatter_cmd();
        let output = command
            .args(&path)
            .arg("--help")
            .output()
            .expect("leaf help");
        assert!(output.status.success(), "{path:?}");
        assert_eq!(
            entry["semantics"]["maturity"],
            if path[0] == "experimental" {
                "experimental"
            } else {
                "general"
            }
        );
        assert!(
            !entry["arguments"].as_array().unwrap().is_empty(),
            "help is always an argument"
        );
        for argument in entry["arguments"].as_array().unwrap() {
            if let Some(long) = argument["long"].as_str() {
                assert!(
                    String::from_utf8_lossy(&output.stdout).contains(&format!("--{long}")),
                    "{path:?}: {long}"
                );
            }
        }
    }
    let validate = entries
        .iter()
        .find(|entry| entry["path"] == serde_json::json!(["validate"]))
        .unwrap();
    assert_eq!(validate["semantics"]["effects"], "validation_cache");
    let clear = entries
        .iter()
        .find(|entry| entry["path"] == serde_json::json!(["cache", "clear"]))
        .unwrap();
    assert_eq!(clear["semantics"]["effects"], "preview_or_apply");
}

/// Guards: Native namespace help and raw argument refusals preserve usage policy
/// Kind: boundary
/// Not a type: SurfaceManifest privately admits the immutable literal inventory during const
///   evaluation, so duplicate raw commands, empty groups, absent coverage and missing rationale
///   fail compilation. This replaces the vacuous set-projected uniqueness test and the runtime
///   metadata test. One actual completed top-level help observation is borrowed by three consumers.
///   SuccessfulJson binds discovery bytes to successful native process completion. Ten namespace
///   invocations must print successful help, six concrete missing/unexpected argument specimens
///   must name their exact reason with exit two, and twelve retired spellings must issue migration
///   guidance. Closed admitted CLI arguments cannot model malformed external argv.
/// State: [chatter-command-surface-manifest-state]
/// Concurrency: [chatter-command-surface-manifest-isolation]
#[test]
fn namespaces_are_successful_help_and_invalid_modes_are_usage_errors() {
    let harness = CliHarness::new().expect("isolated harness");
    for path in [
        vec![],
        vec!["convert"],
        vec!["inspect"],
        vec!["checks"],
        vec!["cache"],
        vec!["commands"],
        vec!["experimental"],
        vec!["experimental", "speakers"],
        vec!["experimental", "review"],
        vec!["experimental", "transform"],
    ] {
        let output = harness.run_output(&path).expect("namespace help");
        assert!(
            output.status.success(),
            "{path:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(String::from_utf8_lossy(&output.stdout).contains("Usage:"));
    }
    // Each refusal carries its reason so another usage error cannot satisfy it.
    enum UsageRefusal {
        Missing(&'static str),
        Unexpected(&'static str),
    }
    for (args, refusal) in [
        (vec!["validate"], UsageRefusal::Missing("<PATH>")),
        (
            vec!["validate", "missing.cha", "--list-checks"],
            UsageRefusal::Unexpected("--list-checks"),
        ),
        (
            vec!["schema", "--tui-mode", "disable"],
            UsageRefusal::Unexpected("--tui-mode"),
        ),
        (
            vec![
                "experimental",
                "speakers",
                "map",
                "missing.cha",
                "--mapping",
                "PAR=CHI:Target_Child",
                "--reference",
                "missing.cha",
            ],
            UsageRefusal::Unexpected("--reference"),
        ),
        (
            vec![
                "experimental",
                "speakers",
                "replay",
                "missing.cha",
                "--override-file",
                "missing.toml",
            ],
            UsageRefusal::Missing("--session-id"),
        ),
        (
            vec![
                "experimental",
                "review",
                "scripted",
                "missing.toml",
                "--override-file",
                "out.toml",
                "--operator",
                "fixture",
            ],
            UsageRefusal::Missing("--script"),
        ),
    ] {
        let output = harness.run_output(&args).expect("usage refusal");
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        let stderr = String::from_utf8(output.stderr).expect("UTF-8 diagnostic");
        let expected = match refusal {
            UsageRefusal::Missing(argument) => {
                assert!(stderr.contains("required arguments"), "{args:?}: {stderr}");
                argument.to_owned()
            }
            UsageRefusal::Unexpected(argument) => format!("unexpected argument '{argument}'"),
        };
        assert!(stderr.contains(&expected), "{args:?}: {stderr}");
    }
    for old in [
        "normalize",
        "to-json",
        "from-json",
        "show-alignment",
        "clean",
        "new-file",
        "debug",
        "speaker-id",
        "rediarize",
        "adjudicate",
        "sanity-scan",
        "update",
    ] {
        let output = harness
            .run_output(&[old, "--help"])
            .expect("removed spelling");
        assert_eq!(output.status.code(), Some(2), "{old}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("Migration: Use chatter"),
            "{old}"
        );
    }
}
