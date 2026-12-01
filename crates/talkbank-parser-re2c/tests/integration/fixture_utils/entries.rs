//! Checked-in fixture populations: one entry per blank-line-separated block.
//!
//! This crate's integration tests read fixtures through it; the in-crate
//! native-AST tests split the same files the same way in their own loader.

use std::path::{Path, PathBuf};

/// A readable fixture with at least one newline-terminated logical entry.
/// Private admission decodes the population and terminates each entry once.
/// Consumers borrow those strings without cloning or repairing line endings.
pub struct FixtureEntries {
    first: String,
    rest: Vec<String>,
}

type FixtureIter<'a> = std::iter::Chain<std::iter::Once<&'a String>, std::slice::Iter<'a, String>>;

#[derive(Debug, thiserror::Error)]
pub enum FixtureLoadError {
    #[error("could not read fixture {path}: {source}", path = path.display())]
    Read {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("fixture {path} contains no entries", path = .0.display())]
    Empty(PathBuf),
}

impl FixtureEntries {
    pub fn read(path: &Path) -> Result<Self, FixtureLoadError> {
        let content = std::fs::read_to_string(path).map_err(|source| FixtureLoadError::Read {
            path: path.to_owned(),
            source,
        })?;
        Self::from_text(path, &content)
    }

    /// Decode and terminate every logical entry once, before exposing the population.
    pub fn from_text(path: &Path, content: &str) -> Result<Self, FixtureLoadError> {
        let mut entries = Vec::new();
        let mut current = String::new();
        for line in content.lines() {
            if line.starts_with('#') {
                continue;
            }
            if line.is_empty() {
                if !current.is_empty() {
                    current.push('\n');
                    entries.push(std::mem::take(&mut current));
                }
            } else {
                if !current.is_empty() {
                    current.push('\n');
                }
                current.push_str(line);
            }
        }
        if !current.is_empty() {
            current.push('\n');
            entries.push(current);
        }
        let mut entries = entries.into_iter();
        let first = entries
            .next()
            .ok_or_else(|| FixtureLoadError::Empty(path.to_owned()))?;
        Ok(Self {
            first,
            rest: entries.collect(),
        })
    }

    pub const fn entry_count(&self) -> usize {
        1 + self.rest.len()
    }

    pub fn iter(&self) -> FixtureIter<'_> {
        std::iter::once(&self.first).chain(self.rest.iter())
    }
}

impl<'a> IntoIterator for &'a FixtureEntries {
    type Item = &'a String;
    type IntoIter = FixtureIter<'a>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// The checked-in fixture directory.
pub fn fixture_directory() -> PathBuf {
    talkbank_repo::root()
        .expect("runtime chatter checkout")
        .join("crates/talkbank-parser-re2c/tests/fixtures")
}

/// Load one checked-in fixture or fail the requesting test.
/// This belongs to the integration target, never the production library API.
pub fn load_fixture(name: &str) -> FixtureEntries {
    let path = fixture_directory().join(format!("{name}.txt"));
    FixtureEntries::read(&path).unwrap_or_else(|error| panic!("{error}"))
}
