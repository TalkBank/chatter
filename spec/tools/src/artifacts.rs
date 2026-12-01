//! Every committed artifact that is GENERATED from `spec/`, and the one
//! description that produces, locates and checks each one.
//!
//! # Why this exists
//!
//! Four separate statements used to answer the same question, and any two of
//! them could disagree:
//!
//! 1. what a generator binary writes, and WHERE (a `--output-dir` argument the
//!    caller supplied);
//! 2. what the book's Regenerating section tells a contributor to type;
//! 3. what a generated file's own header tells you to run, which said
//!    `make test-gen` for a repository that has no `Makefile`;
//! 4. what checks that the committed copy is current, which for four of the six
//!    artifacts was NOTHING. `spec/tools/tests/generated_test_output.rs` pins
//!    the SET of files a generator writes against the set the test tree
//!    `include!`s, and never compares their content to anything.
//!
//! An [`Artifact`] states all of it once. The destination is a constant here
//! rather than an argument, so a generator cannot be pointed at the wrong
//! directory; [`build`](Artifact::build) returns the files rather than writing
//! them, so the currency gate can answer a read-only question without writing
//! anything. `model_sources_gen` writes bootstrap inputs before the runtime
//! `spec_gen` is built; the latter checks the combined registry and writes only
//! downstream artifacts.
//!
//! The first run of the check found the tree-sitter corpus already stale: it
//! still held `errors/e311.txt` where the specs now produce `e311_1.txt` and
//! `e311_2.txt`. That drift had been invisible since 2026-07-30, and reasoning
//! from commit dates had said it was fine, which is why a gate exists and an
//! inference does not.
//!
//! # Adding an artifact
//!
//! Add a row to the appropriate phase: the writers and checker iterate these
//! registries. If a new artifact needs the
//! live parser or model, it belongs in `spec-runtime-tools`'s own registry
//! instead, for the reason that crate exists.

use std::cell::OnceCell;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::output::{error_code_enum, markdown};
use crate::owned_output::PublicationPlan;
use crate::rust_source::format_generated_rust;
use talkbank_spec_vocabulary::registry::CodeRegistry;

/// The complete contents of one artifact: relative path to file body.
///
/// Ordered, because the map is compared, written and printed, and an unstable
/// order would make a diff unreadable and a failure message unreproducible.
pub type GeneratedFiles = BTreeMap<PathBuf, String>;

/// How much of its destination directory an artifact owns.
///
/// The distinction is real and was learned the expensive way: claiming
/// `tests/integration/generated/` wholesale deletes `reference_corpus.rs`,
/// which a DIFFERENT producer writes, and that broke the build immediately when
/// it was tried on 2026-07-29.
#[derive(Debug, Clone, Copy)]
pub enum Ownership {
    /// The generator owns the whole directory and removes obsolete files,
    /// which is how a file disappears when its spec is deleted.
    ///
    /// [`crate::owned_output::GeneratedDir`] refuses a directory that does not carry the
    /// `.generated-output-dir` marker, so this cannot be pointed at a
    /// hand-authored tree.
    WholeDirectory,
    /// The generator owns only the files it currently produces in a shared directory.
    NamedFiles,
}

/// Admitted authored sources held for one artifact run or check.
///
/// Each input is loaded on demand from this root. Successful admission lives
/// until the run ends, so renderers share identities and bytes without
/// reopening sources. A selected artifact only needs its own source kinds.
pub struct ArtifactSources<'repo> {
    root: &'repo Path,
    registry: OnceCell<CodeRegistry>,
    rule_pages: OnceCell<Vec<crate::spec::rule_page::RulePage>>,
}

impl<'repo> ArtifactSources<'repo> {
    /// Bind the input checkout for this run without reading the filesystem.
    #[must_use]
    pub const fn new(root: &'repo Path) -> Self {
        Self {
            root,
            registry: OnceCell::new(),
            rule_pages: OnceCell::new(),
        }
    }

    /// The source root that also owns this run's generated paths.
    pub(crate) const fn root(&self) -> &'repo Path {
        self.root
    }

    /// The registry admitted from the run's source root.
    ///
    /// # Errors
    /// Reports a read or registry admission failure.
    fn registry(&self) -> Result<&CodeRegistry> {
        retain_source(&self.registry, || Ok(CodeRegistry::load(self.root)?))
    }

    /// The rules under `spec/rules/`, resolved against this run's registry.
    ///
    /// # Errors
    /// Reports an unreadable or malformed rule page.
    pub fn rule_pages(&self) -> Result<&[crate::spec::rule_page::RulePage]> {
        let pages = retain_source(&self.rule_pages, || {
            crate::spec::rule_page::RulePage::load_all(self.root, self.registry()?)
        })?;
        Ok(pages)
    }
}

fn retain_source<T>(slot: &OnceCell<T>, observe: impl FnOnce() -> Result<T>) -> Result<&T> {
    if let Some(value) = slot.get() {
        return Ok(value);
    }
    let value = observe()?;
    Ok(slot.get_or_init(|| value))
}

/// One generated artifact: what it is, where it is committed, and how to build
/// it.
pub struct Artifact {
    /// Short name, used in progress output and failure messages.
    pub what: &'static str,
    /// Destination, relative to the repository root. Never a caller's choice.
    pub root: &'static str,
    /// How much of `root` this artifact owns.
    pub ownership: Ownership,
    /// Produce the complete contents from this run's sources. Writes nothing.
    pub build: fn(&ArtifactSources<'_>) -> Result<GeneratedFiles>,
}

/// Sources that must be written before compiling the runtime generators.
///
/// `model_sources_gen` builds with only the source-generator package selected.
/// The runtime writer checks these inputs but never writes them in-process.
pub static BOOTSTRAP_ARTIFACTS: &[Artifact] = &[Artifact {
    what: "talkbank-model's generated sources",
    root: "crates/talkbank-model/src/errors",
    // The model's error module is hand-authored apart from these two
    // files, so claiming the directory would delete the rest of it.
    ownership: Ownership::NamedFiles,
    build: build_model_sources,
}];

/// Source-rendered artifacts produced after fresh runtime observations exist.
pub static ARTIFACTS: &[Artifact] = &[Artifact {
    what: "published error documentation",
    root: "docs/errors",
    ownership: Ownership::WholeDirectory,
    build: build_error_docs,
}];

// The registry is immutable. Its ownership relationships are admitted during
// compilation instead of recomputed by runtime tests after compilation.
const _: () = {
    const fn path_contains(outer: &str, inner: &str) -> bool {
        let outer = outer.as_bytes();
        let inner = inner.as_bytes();
        if outer.len() > inner.len() {
            return false;
        }
        let mut index = 0;
        while index < outer.len() {
            if outer[index] != inner[index] {
                return false;
            }
            index += 1;
        }
        outer.len() == inner.len() || inner[outer.len()] == b'/'
    }
    let groups = [BOOTSTRAP_ARTIFACTS, ARTIFACTS];
    let mut group = 0;
    while group < groups.len() {
        let mut index = 0;
        while index < groups[group].len() {
            let outer = &groups[group][index];
            let mut other_group = 0;
            while other_group < groups.len() {
                let mut other_index = 0;
                while other_index < groups[other_group].len() {
                    if group != other_group || index != other_index {
                        assert!(
                            !path_contains(outer.root, groups[other_group][other_index].root),
                            "artifact roots must have disjoint ownership"
                        );
                    }
                    other_index += 1;
                }
                other_group += 1;
            }
            index += 1;
        }
        group += 1;
    }
};

/// Look up an artifact by its committed root.
///
/// The root string is an artifact's identity: it is what the registry declares,
/// what the writer writes to, and what a failure message names. `None` means
/// the caller named a root no artifact claims, which is a programming error at
/// the call site rather than a runtime condition.
pub fn artifact_for_root(root: &str) -> Option<&'static Artifact> {
    BOOTSTRAP_ARTIFACTS
        .iter()
        .chain(ARTIFACTS)
        .find(|artifact| artifact.root == root)
}

/// Both Rust files generated into `talkbank-model` from the per-code registry.
///
/// # Why ONE row for two files
///
/// They were two rows, and their roots NESTED: the enum landed in
/// `.../errors/codes`, inside the `DiagnosticKind` registry's `.../errors`.
/// `no_artifact_root_contains_another` fired on exactly that the moment it was
/// strengthened from equality to containment, and it was right to: if the
/// outer row ever became `WholeDirectory`, pruning
/// would delete the inner's committed output after reporting it as `Extra`.
///
/// `GeneratedFiles` is keyed by a path RELATIVE to the root, `write` already
/// does `create_dir_all` on each file's parent and `check` already joins, so a
/// nested key needs no new machinery. One row, ONE registry read, and the
/// containment hazard is gone rather than excused.
fn build_model_sources(sources: &ArtifactSources<'_>) -> Result<GeneratedFiles> {
    let registry = sources.registry()?;
    let mut files = GeneratedFiles::new();
    files.insert(
        Path::new("codes").join(error_code_enum::OUTPUT_FILE),
        render_error_code_enum(registry)?,
    );
    files.insert(
        DIAGNOSTIC_KIND_FILE.into(),
        render_diagnostic_kind(registry)?,
    );
    Ok(files)
}

/// The `ErrorCode` enum, from the per-code registry.
///
/// # Why this is in the pure-markdown half
///
/// It reads a TOML file and writes Rust text; it links no model and no parser.
/// That is what lets it rebuild the enum when the committed enum does not
/// compile, which is the only bootstrap route this subsystem has. See
/// `output::error_code_enum` for the rest of that argument.
fn render_error_code_enum(registry: &CodeRegistry) -> Result<String> {
    Ok(format_generated_rust(&error_code_enum::render(registry))?)
}

/// The file name the `DiagnosticKind` registry produces inside its root.
const DIAGNOSTIC_KIND_FILE: &str = "generated_diagnostic_kind.rs";

/// The exhaustive per-`ErrorCode` `DiagnosticKind` lookup, from the registry.
///
/// # What R1 deleted here, and why the compiler is the replacement
///
/// This used to iterate the COMPILED `ErrorCode::iter()`, build a
/// `BTreeMap<String, (ErrorKind, RepoRelativePath)>` from every spec file, and
/// refuse to run on any divergence in either direction: a variant no spec
/// names, or a spec-named code with no variant. It also required a code's
/// several spec files to agree about `kind`. All three were joins between two
/// vocabularies, and there is one vocabulary now.
///
/// The exhaustiveness that check bought is not lost, it MOVED to the compiler:
/// the enum is generated from this same registry, so a match arm naming a
/// variant that does not exist, or omitting one that does, fails to build
/// `talkbank-model`. That is strictly better than a generator-time check,
/// because it also catches a STALE committed enum, which the old check could
/// not see at all.
fn render_diagnostic_kind(registry: &CodeRegistry) -> Result<String> {
    // `writeln!` into the buffer, not `push_str(&format!(...))`: the sibling
    // generator added in the same commit already does it this way, and one
    // throwaway `String` per arm is the intermediate this workspace's rules
    // name by hand.
    //
    // One arm per kind, its codes joined in registry order (Clippy's
    // match_same_arms): the lookup reads as the partition it is.
    let mut by_kind: Vec<(&str, Vec<String>)> = Vec::new();
    for entry in registry.runtime_entries() {
        let kind = entry.kind().diagnostic_kind_variant();
        let pattern = format!("ErrorCode::{} /* {} */", entry.variant(), entry.code());
        match by_kind.iter_mut().find(|(seen, _)| *seen == kind) {
            Some((_, patterns)) => patterns.push(pattern),
            None => by_kind.push((kind, vec![pattern])),
        }
    }
    let mut arms = String::new();
    for (kind, patterns) in &by_kind {
        let _ = writeln!(
            arms,
            "        {} => DiagnosticKind::{kind},",
            patterns.join(" | ")
        );
    }

    let source = format!(
        "//! Generated by `spec_gen` from each code's `kind` in\n\
         //! `spec/codes/error-codes.toml`. DO NOT EDIT BY HAND.\n\
         //!\n\
         //! Regenerate with `just spec-gen`; `just spec-check` reports whether\n\
         //! this copy is current without writing anything.\n\
         //!\n\
         //! Exhaustive with no defaulted arm, and that is the COMPILER's\n\
         //! guarantee rather than a generator's: `ErrorCode` is generated from\n\
         //! the same registry, so an arm for a variant that does not exist, or\n\
         //! a missing arm for one that does, fails to build this crate.\n\n\
         use super::codes::ErrorCode;\n\
         use super::diagnostic_kind::DiagnosticKind;\n\n\
         /// Exhaustive per-[`ErrorCode`] [`DiagnosticKind`] lookup, generated from\n\
         /// spec. See [`super::diagnostic_kind::kind_of`] for the stable public\n\
         /// entry point that delegates here.\n\
         pub const fn kind_of_from_spec(code: ErrorCode) -> DiagnosticKind {{\n\
         \x20   match code {{\n\
         {arms}\
         \x20   }}\n\
         }}\n"
    );

    Ok(format_generated_rust(&source)?)
}

/// The published per-code documentation and its index, from the rule pages.
///
/// # Why this is in the registry at all
///
/// It was TRACKED, GENERATED and UNGATED, which is the one combination that
/// silently rots: nothing regenerated it and nothing compared it. When it was
/// added on 2026-08-15 the committed copy was already stale, and not
/// cosmetically. `docs/errors/E311.md` told readers "Planned; documented but
/// not yet enforced by the validator" for a check that is Active, and omitted
/// an example the spec had gained. A published document telling users a check
/// does not fire, when it does, is worse than no document.
///
/// Every code is documented by its `spec/rules/<code>/` directory, so each
/// diagnostic's documentation link resolves to a page built from the same
/// files the example harness checks.
fn build_error_docs(sources: &ArtifactSources<'_>) -> Result<GeneratedFiles> {
    let pages = sources.rule_pages()?;
    let mut files = GeneratedFiles::new();
    files.insert("index.md".into(), markdown::generate_error_index(pages));
    for page in pages {
        files.insert(
            format!("{}.md", page.code()).into(),
            markdown::generate_rule_page(page),
        );
    }
    Ok(files)
}

/// How a committed copy differs from what the specs say it should be.
///
/// A typed difference rather than a formatted string, so a caller can count
/// them, group them, or decide that one kind matters more than another. The
/// gate's message is built from these; it does not receive them pre-rendered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Difference {
    /// The specs produce this file and the committed tree does not have it.
    Missing(PathBuf),
    /// The committed tree has this file and the specs do not produce it.
    Extra(PathBuf),
    /// Both have it, with different bytes.
    Differs(PathBuf),
}

impl Difference {
    /// The file this difference is about.
    ///
    /// Sorting by this groups a file's problems together. The first version
    /// sorted by the rendered `Display` string, which allocated two `String`s
    /// per comparison and ordered by the fixed prefix, so every `extra:` came
    /// before every `missing:` and a reader looking for one file had to scan.
    fn path(&self) -> &Path {
        match self {
            Self::Missing(path) | Self::Extra(path) | Self::Differs(path) => path,
        }
    }
}

impl std::fmt::Display for Difference {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Missing(path) => write!(f, "missing:  {}", path.display()),
            Self::Extra(path) => write!(f, "extra:    {}", path.display()),
            Self::Differs(path) => write!(f, "stale:    {}", path.display()),
        }
    }
}

impl Artifact {
    /// The committed location, under `repo_root`.
    pub fn path(&self, repo_root: &Path) -> PathBuf {
        repo_root.join(self.root)
    }

    /// Compare current filesystem entries with the rendered bytes.
    ///
    /// # Errors
    /// Reports renderer, ownership or filesystem admission failures.
    pub fn check(&self, sources: &ArtifactSources<'_>) -> Result<Vec<Difference>> {
        let files = (self.build)(sources)
            .with_context(|| format!("building {} for comparison", self.what))?;
        let mut differences = self.plan(sources, &files)?.differences();
        differences.sort_by(|a, b| a.path().cmp(b.path()));
        Ok(differences)
    }

    /// Rebuild the committed copy and return the number of content files written.
    ///
    /// # Errors
    /// Reports rendering, admission, publication or retirement failures.
    pub fn write(&self, sources: &ArtifactSources<'_>) -> Result<usize> {
        let files = (self.build)(sources).with_context(|| format!("building {}", self.what))?;
        self.plan(sources, &files)?.publish(drop)?.retire()
    }

    fn plan<'files>(
        &self,
        sources: &ArtifactSources<'_>,
        files: &'files GeneratedFiles,
    ) -> Result<PublicationPlan<'files>> {
        let root = self.path(sources.root());
        PublicationPlan::prepare(&root, self.ownership, files)
            .with_context(|| format!("preparing {} at {}", self.what, root.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Test concurrency tools-artifacts-isolation: separate temporary directories isolate file
    // operations and explicit fixed timestamps avoid sleeps and shared clocks.

    /// Guards: Currency distinguishes an absent file from mismatching bytes and refuses links.
    /// Kind: contract
    /// Not a type: Generated paths are planned from typed output, but only the real filesystem
    ///   can supply a missing entry, non-UTF-8 bytes, or a link to identical bytes.
    /// State: One temporary output directory advances through those observations.
    /// Concurrency: [tools-artifacts-isolation]
    #[test]
    fn currency_compares_bytes_and_refuses_linked_output() -> Result<()> {
        let repo = tempfile::tempdir()?;
        let sources = ArtifactSources::new(repo.path());
        let artifact = Artifact {
            what: "test output",
            root: "shared",
            ownership: Ownership::NamedFiles,
            build: |_| {
                Ok(GeneratedFiles::from([(
                    "current.txt".into(),
                    "hello".into(),
                )]))
            },
        };
        let output = artifact.path(repo.path());
        let name = Path::new("current.txt");
        assert_eq!(
            artifact.check(&sources)?,
            [Difference::Missing(name.into())]
        );
        std::fs::create_dir(&output)?;
        let path = output.join(name);
        std::fs::write(&path, [0xff])?;
        let changed = artifact.check(&sources)?;
        assert_eq!(std::fs::read(&path)?, [0xff]);
        #[cfg(unix)]
        {
            let elsewhere = repo.path().join("elsewhere.txt");
            std::fs::write(&elsewhere, "hello")?;
            std::fs::remove_file(&path)?;
            std::os::unix::fs::symlink(&elsewhere, &path)?;
            let Err(error) = artifact.check(&sources) else {
                anyhow::bail!("linked output was accepted as current");
            };
            assert!(format!("{error:#}").contains("expected a regular generated file"));
            assert_eq!(std::fs::read_to_string(&elsewhere)?, "hello");
        }
        assert_eq!(changed, [Difference::Differs(name.into())]);
        Ok(())
    }

    /// Guards: Named-file publication preserves unchanged mtimes, other producers and the old
    ///   hard-link bytes. A stale generated file retains its permissions on replacement, and a
    ///   read-only destination keeps its previous bytes.
    /// Kind: journey
    /// Not a type: A staged file admits one installation. The native rename must replace only the
    ///   selected directory entry, carry the old mode on Unix and leave its hard-link sibling
    ///   holding the original bytes. An explicit read-only permission must refuse replacement
    ///   without leaving a stage. A byte-identical file must keep its actual mtime.
    /// State: One temporary output tree holds an unrelated file, a fixed timestamp and
    ///   a hard link to the changed generated file. The test changes and restores its permissions.
    /// Concurrency: [tools-artifacts-isolation]
    #[test]
    fn named_artifact_changes_only_its_current_paths() -> Result<()> {
        let repo = tempfile::tempdir()?;
        let artifact = Artifact {
            what: "test output",
            root: "shared",
            ownership: Ownership::NamedFiles,
            build: |_| {
                Ok(BTreeMap::from([(
                    PathBuf::from("nested/current.rs"),
                    "generated\n".into(),
                )]))
            },
        };
        let root = artifact.path(repo.path());
        std::fs::create_dir_all(&root)?;
        std::fs::write(root.join("other.rs"), "another producer")?;
        assert_eq!(artifact.write(&ArtifactSources::new(repo.path()))?, 1);
        let current = root.join("nested/current.rs");
        let time = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000);
        std::fs::File::options()
            .write(true)
            .open(&current)?
            .set_times(std::fs::FileTimes::new().set_modified(time))?;
        let before = std::fs::metadata(&current)?.modified()?;
        assert_eq!(artifact.write(&ArtifactSources::new(repo.path()))?, 0);
        assert_eq!(std::fs::metadata(&current)?.modified()?, before);
        std::fs::write(&current, "stale")?;
        let previous = root.join("previous.rs");
        std::fs::hard_link(&current, &previous)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&current, std::fs::Permissions::from_mode(0o640))?;
        }
        let writable = std::fs::metadata(&current)?.permissions();
        let mut readonly = writable.clone();
        readonly.set_readonly(true);
        std::fs::set_permissions(&current, readonly)?;
        let refused = artifact.write(&ArtifactSources::new(repo.path()));
        std::fs::set_permissions(&current, writable)?;
        let Err(error) = refused else {
            anyhow::bail!("read-only destination was accepted");
        };
        assert!(format!("{error:#}").contains("read-only"));
        assert_eq!(std::fs::read(&current)?, b"stale");
        assert_eq!(std::fs::read_dir(root.join("nested"))?.count(), 1);

        assert_eq!(artifact.write(&ArtifactSources::new(repo.path()))?, 1);
        assert_eq!(std::fs::read_to_string(&current)?, "generated\n");
        assert_eq!(std::fs::read_to_string(previous)?, "stale");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(&current)?.permissions().mode() & 0o777,
                0o640
            );
        }
        assert_eq!(
            std::fs::read_to_string(root.join("other.rs"))?,
            "another producer"
        );
        Ok(())
    }

    /// Guards: Exclusive generated publication checks its marker and retirements, prunes obsolete
    ///   files, preserves current bytes and refuses nested authored and linked entries.
    /// Kind: journey
    /// Not a type: Ownership is a closed enum and the core registry now const-admits disjoint roots
    ///   and shared-directory ownership. Native marker admission pruning and stable-mtime behavior
    ///   require the actual output adapter. An existing nested entry can be protected regardless
    ///   of the validity of the root's ownership marker.
    /// State: Each invocation creates one temporary output tree to observe actual publication
    ///   pruning ownership markers and modification times.
    /// Concurrency: [tools-artifacts-isolation]
    #[test]
    fn whole_artifact_preserves_current_files_and_prunes_stale_output() -> Result<()> {
        let repo = tempfile::tempdir()?;
        let sources = ArtifactSources::new(repo.path());
        let artifact = Artifact {
            what: "owned output",
            root: "owned",
            ownership: Ownership::WholeDirectory,
            build: |_| {
                Ok(BTreeMap::from([(
                    PathBuf::from("current.txt"),
                    "current".into(),
                )]))
            },
        };
        let marker = crate::owned_output::OWNERSHIP_MARKER;
        assert_eq!(
            artifact.check(&sources)?,
            [
                Difference::Missing(marker.into()),
                Difference::Missing("current.txt".into()),
            ]
        );
        assert_eq!(artifact.write(&sources)?, 1);
        let root = artifact.path(repo.path());
        let current = root.join("current.txt");
        let time = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000);
        std::fs::File::options()
            .write(true)
            .open(&current)?
            .set_times(std::fs::FileTimes::new().set_modified(time))?;
        let before = std::fs::metadata(&current)?.modified()?;
        std::fs::write(root.join("stale.txt"), "retired")?;
        std::fs::write(root.join(marker), "earlier marker bytes")?;
        assert_eq!(
            artifact.check(&sources)?,
            [
                Difference::Differs(marker.into()),
                Difference::Extra("stale.txt".into()),
            ]
        );
        assert_eq!(artifact.write(&sources)?, 0);
        assert_eq!(std::fs::metadata(&current)?.modified()?, before);
        assert!(!root.join("stale.txt").exists());
        assert!(artifact.check(&sources)?.is_empty());
        let nested = root.join("manual");
        std::fs::create_dir(&nested)?;
        crate::owned_output::mark_human_authored(&nested)?;
        let precious = root.join("precious.txt");
        std::fs::write(&precious, "human work")?;
        assert!(artifact.write(&sources).is_err());
        assert_eq!(std::fs::read_to_string(&precious)?, "human work");
        #[cfg(unix)]
        {
            std::fs::remove_file(nested.join(crate::owned_output::HUMAN_AUTHORED_MARKER))?;
            let outside = repo.path().join("outside.txt");
            std::fs::write(&outside, "outside")?;
            std::os::unix::fs::symlink(&outside, nested.join("linked.txt"))?;
            assert!(artifact.write(&sources).is_err());
            assert_eq!(std::fs::read_to_string(&precious)?, "human work");
            assert_eq!(std::fs::read_to_string(outside)?, "outside");
        }
        Ok(())
    }

    /// Guards: An obstructed output refuses publication during observation or preserves stale
    ///   files when a subsequent write fails. Completing a retry then retires those files.
    /// Kind: journey
    /// Not a type: A generated filename does not determine whether its destination currently
    ///   holds a directory. The adapter must refuse an observed obstruction before mutation. A
    ///   ready plan records observed entries without controlling later filesystem changes. The
    ///   native no-clobber install must reject a new obstruction and clean up its staged sibling.
    /// State: An isolated output root supplies real existing bytes and an obstructing directory
    ///   inserted on both sides of preparation. The case alias control uses the native filesystem's
    ///   spelling rules.
    /// Concurrency: Each ownership case uses a separate temporary repository. A sequential setup
    ///   reproduces the exact interleaving between observation and the later write.
    #[test]
    fn obstructed_artifact_preserves_previous_bytes_and_defers_pruning() -> Result<()> {
        for ownership in [Ownership::NamedFiles, Ownership::WholeDirectory] {
            let repo = tempfile::tempdir()?;
            let artifact = Artifact {
                what: "test output",
                root: "generated",
                ownership,
                build: |_| {
                    Ok(BTreeMap::from([
                        ("first.txt".into(), "new first".into()),
                        ("last.txt".into(), "new last".into()),
                    ]))
                },
            };
            let root = artifact.path(repo.path());
            if matches!(ownership, Ownership::WholeDirectory) {
                artifact.write(&ArtifactSources::new(repo.path()))?;
                std::fs::remove_file(root.join("last.txt"))?;
            }
            let obstruction = root.join("last.txt");
            std::fs::create_dir_all(&obstruction)?;
            let first = root.join("first.txt");
            let extra = root.join("extra.txt");
            std::fs::write(&first, "old first")?;
            std::fs::write(&extra, "previous extra")?;

            assert!(artifact.write(&ArtifactSources::new(repo.path())).is_err());
            assert_eq!(std::fs::read_to_string(&first)?, "old first");
            assert_eq!(std::fs::read_to_string(&extra)?, "previous extra");

            std::fs::remove_dir(&obstruction)?;
            let alias = root.join("LAST.txt");
            std::fs::write(&alias, "alternate spelling")?;
            if obstruction.exists() {
                let Err(error) = artifact.write(&ArtifactSources::new(repo.path())) else {
                    anyhow::bail!("generated output accepted a spelling alias");
                };
                assert!(format!("{error:#}").contains("spelling on disk"));
                assert_eq!(std::fs::read_to_string(&first)?, "old first");
                assert_eq!(std::fs::read_to_string(&alias)?, "alternate spelling");
                assert_eq!(std::fs::read_to_string(&extra)?, "previous extra");
            }
            std::fs::remove_file(alias)?;

            let files = (artifact.build)(&ArtifactSources::new(repo.path()))?;
            let plan = PublicationPlan::prepare(&root, ownership, &files)?;
            std::fs::create_dir(&obstruction)?;
            let entries = std::fs::read_dir(&root)?.count();
            assert!(plan.publish(drop).is_err());
            assert_eq!(std::fs::read_dir(&root)?.count(), entries);
            assert_eq!(std::fs::read_to_string(&first)?, "new first");
            assert_eq!(std::fs::read_to_string(&extra)?, "previous extra");

            std::fs::remove_dir(&obstruction)?;
            assert_eq!(artifact.write(&ArtifactSources::new(repo.path()))?, 1);
            assert_eq!(std::fs::read_to_string(obstruction)?, "new last");
            match ownership {
                Ownership::WholeDirectory => assert!(!extra.exists()),
                Ownership::NamedFiles => {
                    assert_eq!(std::fs::read_to_string(extra)?, "previous extra");
                }
            }
        }
        Ok(())
    }
}
