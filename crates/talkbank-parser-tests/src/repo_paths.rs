//! Shared runtime root for the parser audits and gates.
//!
//! Admission is owned by `talkbank-repo`; a missing checkout fails the gate
//! instead of letting an audit inspect an empty or unrelated tree.

use std::fmt;
use std::path::{Component, Path, PathBuf};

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
///
/// # Panics
/// When `relative` is not a relative path in the `/` spelling: the caller
/// named no example at all.
#[must_use]
#[allow(clippy::panic)] // Test/audit infrastructure, never a shipped consumer.
pub fn spec_path(relative: &str) -> std::path::PathBuf {
    RelPath::parse(relative)
        .unwrap_or_else(|error| panic!("specification example {relative}: {error}"))
        .on_disk_under(&workspace_root().join("spec"))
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

/// A path relative to the repository root or to another stated root (such as
/// `spec/`), as `/`-joined segments: the one spelling of such a path, on every
/// platform.
///
/// Identities, lookup keys and comparisons of repository and specification
/// paths go through this type. A host `PathBuf` rendered with `display` or
/// `to_string_lossy` carries the host separator (`spec/rules\E001` on
/// Windows), so a comparison against a path written with `/` silently never
/// matched: the catch-all gate reported every listed file as new, on Windows
/// only, and the example loader refused every page. A `RelPath` is built from
/// a host path's components ([`Self::from_relative`], [`Self::under`]) or from
/// text through the validating [`Self::parse`]; nothing else makes one.
///
/// Invariant: each segment is non-empty, contains neither `/` nor `\`, and
/// is not `.` or `..`. The empty path is the root itself.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RelPath(String);

/// Why a text or a host path is not a [`RelPath`].
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RelPathError {
    /// The text starts at a root (`/x`) or a drive (`C:`), so it is not relative.
    #[error("{0} is not a relative path")]
    NotRelative(String),
    /// A segment is empty, `.`, `..` or contains a backslash.
    #[error("{path} has the segment {segment:?}, which a relative path cannot have")]
    BadSegment {
        /// The whole text, for the message.
        path: String,
        /// The offending segment.
        segment: String,
    },
    /// A component of a host path is not UTF-8.
    #[error("{} is not UTF-8", .0.display())]
    NotUtf8(PathBuf),
    /// A host path is not below the root it was taken relative to.
    #[error("{} is not under {}", .file.display(), .root.display())]
    NotUnder {
        /// The root.
        root: PathBuf,
        /// The path that is not under it.
        file: PathBuf,
    },
}

impl RelPath {
    /// The root itself: the empty relative path.
    #[must_use]
    pub const fn root() -> Self {
        Self(String::new())
    }

    /// Parse `/`-separated text (`spec/rules/E001/README.md`). Leading `./`
    /// segments are dropped; anything that is not a relative path in this
    /// spelling (a leading `/`, a drive, a backslash, an empty, `.` or `..`
    /// segment) is refused rather than rewritten.
    ///
    /// # Errors
    /// [`RelPathError::NotRelative`] or [`RelPathError::BadSegment`].
    pub fn parse(text: &str) -> Result<Self, RelPathError> {
        let mut rest = text;
        while let Some(stripped) = rest.strip_prefix("./") {
            rest = stripped;
        }
        if rest == "." {
            rest = "";
        }
        let drive = matches!(rest.as_bytes(), [letter, b':', ..] if letter.is_ascii_alphabetic());
        if rest.starts_with('/') || drive {
            return Err(RelPathError::NotRelative(text.to_owned()));
        }
        if rest.is_empty() {
            return Ok(Self::root());
        }
        match rest.split('/').find(|segment| {
            segment.is_empty() || *segment == "." || *segment == ".." || segment.contains('\\')
        }) {
            Some(segment) => Err(RelPathError::BadSegment {
                path: text.to_owned(),
                segment: segment.to_owned(),
            }),
            None => Ok(Self(rest.to_owned())),
        }
    }

    /// A relative host path, from its components: the same `RelPath` whatever
    /// separator the host used. `.` components are dropped.
    ///
    /// # Errors
    /// A root, prefix or `..` component, or a component that is not UTF-8.
    pub fn from_relative(path: &Path) -> Result<Self, RelPathError> {
        let mut segments: Vec<&str> = Vec::new();
        for component in path.components() {
            match component {
                Component::Normal(name) => segments.push(
                    name.to_str()
                        .ok_or_else(|| RelPathError::NotUtf8(path.to_path_buf()))?,
                ),
                Component::CurDir => {}
                Component::Prefix(_) | Component::RootDir => {
                    return Err(RelPathError::NotRelative(path.display().to_string()));
                }
                Component::ParentDir => {
                    return Err(RelPathError::BadSegment {
                        path: path.display().to_string(),
                        segment: "..".to_owned(),
                    });
                }
            }
        }
        // A Unix name may contain a backslash; it is still refused, because
        // the same text on Windows would be two segments.
        match segments.iter().find(|segment| segment.contains('\\')) {
            Some(segment) => Err(RelPathError::BadSegment {
                path: path.display().to_string(),
                segment: (*segment).to_owned(),
            }),
            None => Ok(Self(segments.join("/"))),
        }
    }

    /// `file`, found by walking below `root`, relative to `root`.
    ///
    /// # Errors
    /// When `file` is not under `root` (never kept as an absolute path, which
    /// would match nothing a policy list names), or [`Self::from_relative`]
    /// refuses the rest.
    pub fn under(root: &Path, file: &Path) -> Result<Self, RelPathError> {
        match file.strip_prefix(root) {
            Ok(relative) => Self::from_relative(relative),
            Err(_) => Err(RelPathError::NotUnder {
                root: root.to_path_buf(),
                file: file.to_path_buf(),
            }),
        }
    }

    /// This path followed by `rest`.
    #[must_use]
    pub fn join(&self, rest: &Self) -> Self {
        match (self.0.is_empty(), rest.0.is_empty()) {
            (true, _) => rest.clone(),
            (false, true) => self.clone(),
            (false, false) => Self(format!("{}/{}", self.0, rest.0)),
        }
    }

    /// Where this path is below the host directory `root`, joined segment by
    /// segment so the host separator is used throughout.
    #[must_use]
    pub fn on_disk_under(&self, root: &Path) -> PathBuf {
        self.segments()
            .fold(root.to_path_buf(), |path, segment| path.join(segment))
    }

    /// The segments, in order; none for the root.
    pub fn segments(&self) -> impl Iterator<Item = &str> {
        self.0.split('/').filter(|segment| !segment.is_empty())
    }

    /// The path as text, `/`-separated.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Whether this path is `dir` or sits inside it. The root contains every
    /// path.
    #[must_use]
    pub fn is_under(&self, dir: &Self) -> bool {
        dir.0.is_empty()
            || self.0 == dir.0
            || (self.0.starts_with(&dir.0) && self.0.as_bytes().get(dir.0.len()) == Some(&b'/'))
    }

    /// Whether the extension matches, ignoring ASCII case.
    #[must_use]
    pub fn extension_is(&self, ext: &str) -> bool {
        match self.file_name().rsplit_once('.') {
            Some((_, found)) => found.eq_ignore_ascii_case(ext),
            None => false,
        }
    }

    /// The last segment. A path with no separator is its own file name.
    #[must_use]
    pub fn file_name(&self) -> &str {
        match self.0.rsplit_once('/') {
            Some((_, name)) => name,
            None => &self.0,
        }
    }
}

impl fmt::Display for RelPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::str::FromStr for RelPath {
    type Err = RelPathError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::parse(text)
    }
}

/// A `RelPath` read from a file (`spec/known-failures.toml`) is parsed, never
/// taken as given.
impl<'de> serde::Deserialize<'de> for RelPath {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::parse(&text).map_err(serde::de::Error::custom)
    }
}
