//! Explicit, standalone census of recoveries in an operator-selected directory.

use std::collections::{BTreeMap, BTreeSet, btree_map::Entry};
use std::io::{ErrorKind, Write};
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use serde::Serialize;
use tree_sitter::{Node, Parser};
use tree_sitter_talkbank::LANGUAGE;
use walkdir::WalkDir;

#[derive(Default)]
struct Survey {
    scanned: usize,
    recovered: usize,
    findings: BTreeMap<String, Finding>,
}

struct Finding {
    files: usize,
    samples: Vec<PathBuf>,
}

#[derive(Serialize)]
struct Summary<'scan> {
    total_files_scanned: usize,
    files_with_errors: usize,
    error_type_counts: BTreeMap<&'scan str, usize>,
    sample_files: BTreeMap<&'scan str, &'scan [PathBuf]>,
}

impl Survey {
    fn record(&mut self, observation: ObservedFile<'_>) {
        self.scanned += 1;
        let Recovery::Recovered(kinds) = observation.recovery else {
            return;
        };
        self.recovered += 1;
        for kind in kinds {
            match self.findings.entry(kind) {
                Entry::Vacant(slot) => {
                    slot.insert(Finding {
                        files: 1,
                        samples: vec![observation.path.to_owned()],
                    });
                }
                Entry::Occupied(mut slot) => {
                    let finding = slot.get_mut();
                    finding.files += 1;
                    if finding.samples.len() < 3 {
                        finding.samples.push(observation.path.to_owned());
                    }
                }
            }
        }
    }

    fn summary(&self) -> Summary<'_> {
        let (error_type_counts, sample_files) = self
            .findings
            .iter()
            .map(|(kind, finding)| {
                let kind = kind.as_str();
                ((kind, finding.files), (kind, finding.samples.as_slice()))
            })
            .unzip();
        Summary {
            total_files_scanned: self.scanned,
            files_with_errors: self.recovered,
            error_type_counts,
            sample_files,
        }
    }
}

enum Recovery {
    Complete,
    Recovered(BTreeSet<String>),
}

/// Only a file actually read and parsed supplies a census observation.
struct ObservedFile<'path> {
    path: &'path Path,
    recovery: Recovery,
}

impl<'path> ObservedFile<'path> {
    fn read(path: &'path Path, parser: &mut Parser) -> Result<Self> {
        let source =
            std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        let tree = parser
            .parse(&source, None)
            .with_context(|| format!("tree-sitter returned no tree for {}", path.display()))?;
        let root = tree.root_node();
        let recovery = if root.has_error() {
            let kinds = recovery_kinds(root, &source)
                .with_context(|| format!("observing recovery in {}", path.display()))?;
            Recovery::Recovered(kinds)
        } else {
            Recovery::Complete
        };
        Ok(Self { path, recovery })
    }
}

pub(super) enum SummaryFormat {
    Json,
    Text,
}

pub(super) fn inspect(
    root: &Path,
    output_dir: &Path,
    recovered_limit: NonZeroUsize,
    format: SummaryFormat,
) -> Result<()> {
    let mut parser = Parser::new();
    parser.set_language(&LANGUAGE.into())?;
    let mut survey = Survey::default();

    eprintln!("Mining errors from {root:?}...");
    for entry in WalkDir::new(root)
        .follow_root_links(false)
        .sort_by_file_name()
        .into_iter()
        .filter_entry(|entry| {
            if entry.depth() == 0 {
                return true;
            }
            let name = entry.file_name().to_string_lossy();
            !name.eq_ignore_ascii_case("password") && !name.ends_with("-xml")
        })
    {
        let entry = entry.with_context(|| format!("walking {}", root.display()))?;
        let path = entry.path();
        if entry.depth() == 0 {
            ensure!(
                entry.file_type().is_dir() || entry.file_type().is_file(),
                "expected a regular source file or directory at {}",
                path.display()
            );
        }
        if entry.file_type().is_dir() || path.extension().and_then(|e| e.to_str()) != Some("cha") {
            continue;
        }
        ensure!(
            entry.file_type().is_file(),
            "expected a regular CHAT file at {}",
            path.display()
        );
        survey.record(ObservedFile::read(path, &mut parser)?);
        if survey.recovered == recovered_limit.get() {
            break;
        }
    }

    let summary = survey.summary();
    let rendered = serde_json::to_string_pretty(&summary)?;
    let output = publish_summary(output_dir, rendered.as_bytes())?;

    match format {
        SummaryFormat::Json => println!("{rendered}"),
        SummaryFormat::Text => {
            eprintln!(
                "\nScanned {} files, {} with parse errors",
                summary.total_files_scanned, summary.files_with_errors,
            );
            println!("\nError type distribution:");
            for (kind, count) in summary.error_type_counts {
                println!("  {kind:<40} {count}");
            }
            println!("\nSummary written to {output:?}");
        }
    }
    Ok(())
}

fn publish_summary(directory: &Path, payload: &[u8]) -> Result<PathBuf> {
    let path = directory.join("mining_summary.json");
    let existing = match std::fs::symlink_metadata(&path) {
        Ok(metadata) => {
            ensure!(
                metadata.is_file(),
                "summary is not a regular file: {}",
                path.display()
            );
            let permissions = metadata.permissions();
            ensure!(
                !permissions.readonly(),
                "summary is read-only: {}",
                path.display()
            );
            Some(permissions)
        }
        Err(error) if error.kind() == ErrorKind::NotFound => None,
        Err(error) => return Err(error).with_context(|| format!("observing {}", path.display())),
    };
    // Created through std's own `OpenOptions`, so a new file gets ordinary
    // new-file permissions on every platform; a replacement copies the
    // existing file's permissions below.
    let mut stage = tempfile::Builder::new()
        .prefix(".mining-")
        .make_in(directory, |stage| {
            std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(stage)
        })
        .with_context(|| format!("staging {}", path.display()))?;
    stage
        .write_all(payload)
        .with_context(|| format!("writing {}", path.display()))?;
    if let Some(permissions) = &existing {
        stage.as_file().set_permissions(permissions.clone())?;
    }
    stage.as_file().sync_all()?;
    match existing {
        Some(_) => stage.persist(&path),
        None => stage.persist_noclobber(&path),
    }
    .map_err(|failure| failure.error)
    .with_context(|| format!("installing {}", path.display()))?;
    Ok(path)
}

fn recovery_kinds(root: Node<'_>, source: &str) -> Result<BTreeSet<String>> {
    let mut findings = BTreeSet::new();
    let mut cursor = root.walk();
    loop {
        let node = cursor.node();
        if node.has_error() {
            if node.is_error() {
                let text = source
                    .get(node.byte_range())
                    .context("native error node has an unreadable range")?;
                let mut finding = format!("{}: ", error_context(node));
                for ch in text.chars().take(50) {
                    if ch == '\n' {
                        finding.push_str("\\n");
                    } else {
                        finding.push(ch);
                    }
                }
                findings.insert(finding);
            }
            if node.is_missing() {
                findings.insert(format!("missing_{}", node.kind()));
            }
            if cursor.goto_first_child() {
                continue;
            }
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                return Ok(findings);
            }
        }
    }
}

fn error_context(node: Node<'_>) -> &'static str {
    let Some(parent) = node.parent() else {
        return "root_error";
    };
    match parent.kind() {
        "utterance" | "main_tier" => "utterance_error",
        "header"
        | "participants_header"
        | "languages_header"
        | "id_header"
        | "date_header"
        | "media_header" => "header_error",
        "mor_dependent_tier" | "gra_dependent_tier" | "pho_dependent_tier"
        | "wor_dependent_tier" | "sin_dependent_tier" => "tier_error",
        "line" => "line_error",
        _ => "other_error",
    }
}
