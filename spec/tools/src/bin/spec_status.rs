//! `spec-status`: what state is the spec system in, right now?
//!
//! # Why this exists
//!
//! Every basic question about the spec system used to be answered by reading
//! source. How many specs are there and how many assert anything? What does an
//! example's `**Source**` line do? What happens to a spec marked
//! `not_implemented`? Which runner checks which artifact? All of it was
//! discoverable only by grepping, and one session answered several of those
//! questions wrongly on the way to answering them right.
//!
//! Prose alone cannot fix that, because prose goes stale and nothing checks it.
//! This command DERIVES its answers from the same code the gates use, so it
//! cannot drift from them: the rule pages come from the loader that
//! publishes them ([`RulePage::load_all`]), each counted by the status its
//! code carries in the registry. Whether each example's claim holds is the
//! example harness's business (`talkbank-parser-tests`'
//! `example_specification`), which this report names rather than reruns.
//!
//! ```bash
//! just spec-status
//! ```

use generators::repo_paths::RepoRoot;
use generators::spec::rule_page::{RuleFiles, RulePage};
use std::collections::BTreeMap;

use talkbank_spec_vocabulary::check_assessment::{ParityManifest, ParityStatus};

/// The repository root, resolved by the workspace's one resolver.
///
/// Fallible, because the resolver now PROVES the directory is a chatter
/// checkout rather than counting two levels up and trusting the result.
fn repo_root() -> Result<RepoRoot, String> {
    RepoRoot::resolve(None).map_err(|why| why.to_string())
}

/// Count the rule pages by the `Status` their CODE carries.
///
/// # Derived from the LOADER, not from the file text
///
/// An earlier version of this report scanned page text for a status line,
/// and when the page format changed it matched nothing and printed every page
/// in a `(none declared, defaulted)` bucket while exiting 0: a status report
/// that had stopped reading statuses. A page does not declare a status at
/// all; it is named for a code, and the code's status lives in
/// `spec/codes/error-codes.toml`, so a page for an unregistered code does not
/// load.
fn page_statuses(pages: &[RulePage]) -> BTreeMap<&'static str, usize> {
    let mut counts: BTreeMap<&'static str, usize> = BTreeMap::new();
    for page in pages {
        *counts.entry(page.status().as_str()).or_default() += 1;
    }
    counts
}

fn main() -> Result<(), String> {
    let root = repo_root()?;
    println!("SPEC SYSTEM STATUS");
    println!("==================\n");

    let registry = root.code_registry().map_err(|error| error.to_string())?;
    let pages = RulePage::load_all(root.as_path(), &registry).map_err(|error| error.to_string())?;
    let examples: usize = pages
        .iter()
        .map(|page| match page.files() {
            RuleFiles::Examples(files) => files.len(),
            RuleFiles::Unreachable => 0,
        })
        .sum();
    println!(
        "Rule pages in {} ({examples} example files):",
        root.join("spec/rules").display()
    );
    for (status, count) in page_statuses(&pages) {
        println!("  {count:>4}  {status}");
    }
    println!(
        "\n  `status` is a fact about a CODE, declared once in\n  \
         spec/codes/error-codes.toml and reached through the code a page is\n  \
         named for. A page for an unregistered code does not load, and the\n  \
         directory is named.\n\n  \
         Every example carries a CLAIM in its page's table: `nothing`, or the\n  \
         codes Chatter must report and where. The example harness checks each\n  \
         claim on both parsers."
    );

    let manifest_path = root.join("crates/talkbank-parser-tests/tests/check_parity/manifest.json");
    let manifest: ParityManifest = serde_json::from_str(
        &std::fs::read_to_string(&manifest_path)
            .map_err(|e| format!("read {manifest_path:?}: {e}"))?,
    )
    .map_err(|e| format!("parse {manifest_path:?}: {e}"))?;

    let assessed = manifest.assess().map_err(str::to_owned)?;
    let mut by_status: BTreeMap<&str, usize> = BTreeMap::new();
    let mut by_reason: BTreeMap<String, usize> = BTreeMap::new();
    for entry in &manifest.entries {
        *by_status.entry(entry.status.as_str()).or_default() += 1;
        if let ParityStatus::NoObligation {
            no_obligation_reason,
        } = &entry.status
        {
            *by_reason
                .entry(format!("{no_obligation_reason:?}"))
                .or_default() += 1;
        }
    }

    println!(
        "\nCHECK assessment ({} inventory entries; declarations, not a fresh runtime receipt):",
        manifest.entries.len()
    );
    for (status, count) in &by_status {
        println!("  {count:>4}  {status}");
    }
    println!(
        "  Inventoried assessment complete: {}; unresolved gaps: {}",
        assessed.is_complete(),
        assessed.gaps()
    );
    for (reason, count) in &by_reason {
        println!("        {count:>4}  no_obligation: {reason}");
    }

    println!(
        "\nGATES (what actually checks what)\n\
         \x20 example_specification       every rule example meets its claim (both parsers)\n\
         \x20 error codes are demonstrated  every implemented code is named by a held claim\n\
         \x20 manifest_agrees_with_clan_reference  parity manifest vs check.cpp\n\
         \x20 clan_check_grounding        fixtures vs the REAL CLAN binary (needs CLAN)\n\
         \x20 generated_form_marker_sites_are_current  form-marker registry outputs\n\
         \x20 generated_symbol_sets_are_current        symbol registry outputs\n\
         \nProcedure: book/src/contributing/spec-workflow.md
 Reference: book/src/architecture/spec-system.md"
    );

    Ok(())
}
