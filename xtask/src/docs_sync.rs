//! CI guardrail for public docs that describe the current `chatter` surface.
//!
//! Checks that user-facing documentation does not reference removed CLI flags,
//! retired commands, or maintainer-local paths.

use std::path::{Path, PathBuf};

use crate::Result;

const SCAN_PATHS: &[&str] = &[
    "README.md",
    "book/src/introduction.md",
    "book/src/install",
    "book/src/quickstart",
    "book/src/chatter",
    "crates/chatter/README.md",
];

const SKIP_DIRS: &[&str] = &[".git", "target"];

struct BannedPattern {
    pattern: &'static str,
    reason: &'static str,
}

const BANNED_PATTERNS: &[BannedPattern] = &[
    BannedPattern {
        pattern: "--fail-fast",
        reason: "removed validate flag; use --max-errors",
    },
    BannedPattern {
        pattern: "talkbank-private",
        reason: "private archive path should not appear in public user or integrator docs",
    },
    BannedPattern {
        pattern: "~/java-chatter",
        reason: "maintainer-local historical path",
    },
    BannedPattern {
        pattern: "~/OSX-CLAN",
        reason: "maintainer-local historical path",
    },
];

/// Filesystem effects remain outside complete documentation admission.
trait DocumentationSource {
    fn files(&self, root: &Path) -> Result<Vec<PathBuf>>;
    fn read(&self, path: &Path) -> Result<String>;
}
struct NativeDocumentation;
impl DocumentationSource for NativeDocumentation {
    fn files(&self, root: &Path) -> Result<Vec<PathBuf>> {
        let mut files = Vec::new();
        for relative in SCAN_PATHS {
            let entries = walkdir::WalkDir::new(root.join(relative))
                .follow_links(true)
                .into_iter()
                .filter_entry(|entry| {
                    !entry
                        .file_name()
                        .to_str()
                        .is_some_and(|name| SKIP_DIRS.contains(&name))
                });
            for entry in entries {
                let entry = entry?;
                if entry.file_type().is_file() {
                    files.push(entry.into_path());
                }
            }
        }
        files.sort();
        files.dedup();
        Ok(files)
    }
    fn read(&self, path: &Path) -> Result<String> {
        Ok(std::fs::read_to_string(path)?)
    }
}

struct Documentation {
    path: PathBuf,
    text: String,
}
/// Complete immutable source snapshot. Only successful discovery and every read can construct it.
struct DocumentationPopulation<'root> {
    root: &'root Path,
    documents: Vec<Documentation>,
}
impl<'root> DocumentationPopulation<'root> {
    fn observe(source: &impl DocumentationSource, root: &'root Path) -> Result<Self> {
        let files = source.files(root)?;
        if files.is_empty() {
            return Err("empty documentation population".into());
        }
        let documents = files
            .into_iter()
            .map(|path| {
                let text = source.read(&path)?;
                Ok(Documentation { path, text })
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Self { root, documents })
    }
    fn check(self) -> Result<()> {
        let mut failures = Vec::new();
        for document in self.documents {
            let relative = document.path.strip_prefix(self.root)?;
            for (line_number, line) in document.text.lines().enumerate() {
                for banned in BANNED_PATTERNS {
                    if line.contains(banned.pattern) {
                        failures.push(format!(
                            "{}:{}: `{}` ({})\n  {}",
                            relative.display(),
                            line_number + 1,
                            banned.pattern,
                            banned.reason,
                            line.trim()
                        ));
                    }
                }
            }
        }
        if failures.is_empty() {
            Ok(())
        } else {
            Err(format!(
                "public docs contain stale or private references:\n{}",
                failures.join("\n\n")
            )
            .into())
        }
    }
}

pub fn run(root: &Path) -> Result<()> {
    DocumentationPopulation::observe(&NativeDocumentation, root)?.check()?;
    println!("docs sync: OK");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    enum Listing {
        Complete(Vec<PathBuf>),
        Failed,
    }
    enum Reading {
        Text(&'static str),
        Failed,
    }
    struct SourceDouble {
        listing: Listing,
        reading: Reading,
    }
    impl DocumentationSource for SourceDouble {
        fn files(&self, _root: &Path) -> Result<Vec<PathBuf>> {
            match &self.listing {
                Listing::Complete(files) => Ok(files.clone()),
                Listing::Failed => Err("discovery failed".into()),
            }
        }
        fn read(&self, _path: &Path) -> Result<String> {
            match self.reading {
                Reading::Text(text) => Ok(text.to_owned()),
                Reading::Failed => Err("selected source read failed".into()),
            }
        }
    }

    /// Guards: Documentation checking requires a nonempty complete readable population
    /// Kind: boundary
    /// Not a type: `DocumentationPopulation` has private construction and consumes a complete
    ///   admitted snapshot before policy checking. A typed filesystem double supplies raw discovery
    ///   empty-population read-failure clean-text and stale-flag outcomes before that admission.
    /// State: All source listings text and failures are in-memory effect doubles. No filesystem
    ///   subprocess clock network or mutable environment is used for this decision matrix.
    /// Concurrency: Every double and admitted snapshot is invocation-local.
    #[test]
    fn documentation_admission_refuses_incomplete_sources() -> Result<()> {
        let root = Path::new("checkout");
        for source in [
            SourceDouble {
                listing: Listing::Failed,
                reading: Reading::Text("clean"),
            },
            SourceDouble {
                listing: Listing::Complete(vec![]),
                reading: Reading::Text("clean"),
            },
            SourceDouble {
                listing: Listing::Complete(vec![root.join("README.md")]),
                reading: Reading::Failed,
            },
        ] {
            assert!(DocumentationPopulation::observe(&source, root).is_err());
        }
        let clean = SourceDouble {
            listing: Listing::Complete(vec![root.join("README.md")]),
            reading: Reading::Text("current docs"),
        };
        DocumentationPopulation::observe(&clean, root)?.check()?;
        let stale = SourceDouble {
            reading: Reading::Text("chatter validate --fail-fast"),
            ..clean
        };
        assert!(
            DocumentationPopulation::observe(&stale, root)?
                .check()
                .is_err()
        );
        Ok(())
    }

    /// Guards: The current committed user-facing documentation passes the actual native reader
    /// Kind: contract
    /// Not a type: The source double covers the admission and policy matrix. This focused real
    ///   adapter contract qualifies actual traversal and UTF-8 reads of every selected committed
    ///   documentation root. Rust types cannot prove the filesystem contains that complete input.
    /// State: The current committed documentation tree is read-only. No Cargo child generator
    ///   filesystem write network clock or global environment mutation is required.
    /// Concurrency: Inputs remain immutable during qualification and every admitted snapshot is local.
    #[test]
    fn committed_documentation_matches_current_command_policy() -> Result<()> {
        run(crate::repo_root()?)
    }
}
