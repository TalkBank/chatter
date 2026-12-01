//! Shared runtime root for the parser audits and gates.
//!
//! Admission is owned by `talkbank-repo`; a missing checkout fails the gate
//! instead of letting an audit inspect an empty or unrelated tree.

use std::path::Path;

/// The admitted runtime checkout, shared for this test/audit process.
///
/// # Panics
/// When checkout admission fails. These source-based audits cannot run without it.
#[allow(clippy::expect_used)] // Test/audit infrastructure, never a shipped consumer.
pub fn workspace_root() -> &'static Path {
    talkbank_repo::root()
        .expect("runtime chatter checkout")
        .as_path()
}

/// The bytes of one specification example, named relative to `spec/`
/// (for example `rules/E507/one-language.cha`).
///
/// Every test that reuses a specification example reads it through here, so
/// the examples' location is written once instead of being rebuilt by
/// joining relative paths onto some other directory.
///
/// # Panics
/// When the example does not exist: a test naming a missing example is
/// stale and must fail, never read an empty input.
#[must_use]
#[allow(clippy::panic)] // Test/audit infrastructure, never a shipped consumer.
pub fn spec_example(relative: &str) -> String {
    let path = spec_path(relative);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("specification example {}: {error}", path.display()))
}

/// Where a specification example is, named relative to `spec/`: the one
/// place that location is written.
#[must_use]
pub fn spec_path(relative: &str) -> std::path::PathBuf {
    workspace_root().join("spec").join(relative)
}

/// One specification example, named relative to `spec/`
/// (`rules/E501/x.cha`): the type a test's table of examples holds. Its name
/// is private and only [`Self::new`] makes one, and every read goes through
/// the admitted population
/// ([`crate::example_claims::committed_example`]), so a table entry that
/// names no example fails at its first use rather than reading a stray file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpecExamplePath(&'static str);

impl SpecExamplePath {
    /// Name the example `relative` to `spec/`.
    #[must_use]
    pub const fn new(relative: &'static str) -> Self {
        Self(relative)
    }

    /// The admitted example this names.
    ///
    /// # Panics
    /// When the population names no such example: the table is stale.
    #[must_use]
    #[allow(clippy::panic)] // Test/audit infrastructure, never a shipped consumer.
    pub fn example(self) -> &'static crate::example_claims::ProfiledExample {
        crate::example_claims::committed_example(self.0)
            .unwrap_or_else(|why| panic!("specification example {}: {why}", self.0))
    }

    /// The example's bytes.
    ///
    /// # Panics
    /// When the example does not exist or cannot be read.
    #[must_use]
    #[allow(clippy::panic)] // Test/audit infrastructure, never a shipped consumer.
    pub fn read(self) -> String {
        self.example()
            .example()
            .read()
            .unwrap_or_else(|why| panic!("specification example {}: {why}", self.0))
    }

    /// Where the example's file is under `spec/`.
    #[must_use]
    pub fn path(self) -> std::path::PathBuf {
        self.example().example().path().to_path_buf()
    }

    /// The example's name, for messages.
    #[must_use]
    pub const fn name(self) -> &'static str {
        self.0
    }
}
