//! A rule: `spec/rules/<code>/`, a page and its CHAT files.
//!
//! The example-file specification keeps one directory per error code, with a
//! `README.md` whose table claims what Chatter reports for each standalone
//! CHAT file in it (checked by the example harness in
//! `talkbank-parser-tests`). The published documentation page for the code is
//! built from the directory, so every diagnostic's link resolves to the same
//! files the harness checks.
//!
//! This loader reads only what the documentation needs: the code (the
//! directory name, which must be registered), the title (the page's heading
//! `# <code>: <title>`), the page text, and the example files in the order
//! the table lists them. Whether the claims hold is the harness's business.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use talkbank_spec_vocabulary::claim_table;
use talkbank_spec_vocabulary::registry::CodeRegistry;
use talkbank_spec_vocabulary::rule_profile::RuleProfile;

use talkbank_spec_vocabulary::registry::ErrorKind;
use talkbank_spec_vocabulary::{SpecErrorCode, Status};

/// The page in each rule directory.
const PAGE: &str = "README.md";

/// One example file of a rule.
#[derive(Debug, Clone)]
pub struct RuleFile {
    /// The path inside the rule directory, `/`-separated (`fixed/x.cha`).
    pub path: String,
    /// The file, exactly.
    pub text: String,
}

/// A rule page's example files: at least one, or none because the registry
/// says no CHAT input reaches the code. Built only by [`RulePage::load`],
/// which refuses an empty table for any other code.
#[derive(Debug, Clone)]
pub enum RuleFiles {
    /// The files the table lists, in its order; never empty.
    Examples(Vec<RuleFile>),
    /// No file: the code is `unreachable_from_chat`.
    Unreachable,
}

/// A rule, read for publication.
#[derive(Debug, Clone)]
pub struct RulePage {
    code: SpecErrorCode,
    title: String,
    page: String,
    files: RuleFiles,
    status: Status,
    rules: RuleProfile,
    kind: ErrorKind,
}

impl RulePage {
    /// Every directory under `spec/rules/`, in code order, each resolved
    /// against the registry. An unregistered directory name, a page whose
    /// heading does not name its code, or a table row naming a missing file
    /// is refused.
    pub fn load_all(repo_root: &Path, registry: &CodeRegistry) -> Result<Vec<Self>> {
        let root = repo_root.join("spec/rules");
        if !root.is_dir() {
            return Ok(Vec::new());
        }
        let mut directories: Vec<PathBuf> = std::fs::read_dir(&root)
            .with_context(|| format!("listing {}", root.display()))?
            .map(|entry| entry.map(|entry| entry.path()))
            .collect::<std::io::Result<_>>()
            .with_context(|| format!("listing {}", root.display()))?;
        directories.retain(|path| path.is_dir());
        directories.sort();
        directories
            .iter()
            .map(|directory| Self::load(directory, registry))
            .collect()
    }

    /// One rule directory, resolved against the registry.
    pub(crate) fn load(directory: &Path, registry: &CodeRegistry) -> Result<Self> {
        let name = directory
            .file_name()
            .and_then(|name| name.to_str())
            .with_context(|| format!("{} has no UTF-8 name", directory.display()))?;
        let code: SpecErrorCode = name
            .parse()
            .with_context(|| format!("{} is not named for an error code", directory.display()))?;
        let entry = registry
            .resolve(&code)
            .with_context(|| format!("{} names an unregistered code", directory.display()))?;
        let page_path = directory.join(PAGE);
        let page = std::fs::read_to_string(&page_path)
            .with_context(|| format!("reading {}", page_path.display()))?;
        let heading = page.lines().next().unwrap_or_default();
        let prefix = format!("# {code}: ");
        let Some(title) = heading.strip_prefix(&prefix) else {
            bail!(
                "{}: the first line must be `{prefix}<title>`",
                page_path.display()
            );
        };
        // The one claim-table reader the example harness also uses: a
        // malformed row is refused here as it is there, never skipped, so
        // the published page lists exactly the files the harness checks.
        let rows = claim_table::parse_table(&page)
            .with_context(|| format!("{}: the claim table", page_path.display()))?;
        let files = rows
            .iter()
            .map(|row| {
                let full = directory.join(row.file());
                let path = row_path(row.file()).with_context(|| {
                    format!("{}:{}: the row's file", page_path.display(), row.line())
                })?;
                let text = std::fs::read_to_string(&full).with_context(|| {
                    format!("{}: reading the row's file {path}", page_path.display())
                })?;
                Ok(RuleFile { path, text })
            })
            .collect::<Result<Vec<_>>>()?;
        // Only a code the registry says no CHAT input reaches may have no
        // example; for any other an empty table is a forgotten example.
        let files = match (files.is_empty(), entry.status()) {
            (false, _) => RuleFiles::Examples(files),
            (true, Status::UnreachableFromChat) => RuleFiles::Unreachable,
            (true, Status::Implemented | Status::NotImplemented | Status::Deprecated) => bail!(
                "{}: the claim table lists no files; only a code no CHAT input reaches \
                 (registry status unreachable_from_chat) may have none",
                page_path.display()
            ),
        };
        Ok(Self {
            code,
            title: title.trim().to_owned(),
            page,
            files,
            status: entry.status(),
            rules: entry.rules(),
            kind: entry.kind(),
        })
    }

    /// The code.
    pub fn code(&self) -> &SpecErrorCode {
        &self.code
    }

    /// The title, from the page heading.
    pub fn title(&self) -> &str {
        &self.title
    }

    /// The page, exactly.
    pub fn page(&self) -> &str {
        &self.page
    }

    /// The example files, or that the code has none.
    pub fn files(&self) -> &RuleFiles {
        &self.files
    }

    /// Whether the validator enforces the rule, from the registry.
    pub fn status(&self) -> Status {
        self.status
    }

    /// The rules under which the code's rule runs, from the registry.
    pub fn rules(&self) -> RuleProfile {
        self.rules
    }

    /// What the diagnostic is, from the registry.
    pub fn kind(&self) -> ErrorKind {
        self.kind
    }
}

/// A row's file as the published page names it: `/`-separated on every
/// host, so the documentation does not depend on the platform that built it.
fn row_path(file: &Path) -> Result<String> {
    let parts = file
        .iter()
        .map(|part| {
            part.to_str()
                .with_context(|| format!("{} is not UTF-8", file.display()))
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(parts.join("/"))
}
