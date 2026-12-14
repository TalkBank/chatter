//! The example-file specification: pages whose tables are claims.
//!
//! A specification directory (`spec/rules/<code>/`, `spec/notation/<name>/`,
//! `spec/gallery/`) holds real, standalone CHAT files and one `README.md`.
//! The first table on that page with the columns
//! `File | What it shows | Must report` is the claim, one row per file:
//!
//! - `nothing`: Chatter reports no diagnostic of any severity;
//! - otherwise the decided diagnostics, separated by `;`, each
//!   `E543 line 4` or `E504 end of file`.
//!
//! A person writes every claim; nothing here writes one. This module turns a
//! page into typed claims ([`ExampleDirectory::load`]), refusing a malformed
//! cell, a row without a file and a file without a row, and judges what a
//! parser reported against a claim ([`judge`]). Running Chatter is the
//! caller's business, so the same judgement serves the test harness and any
//! later tool.
//!
//! The judgement, from the design (`spec/README` and the book's testing
//! chapter):
//!
//! - every claimed code must be reported at its claimed place (for the
//!   re2c parser, which may name a parse-stage fault differently, some error
//!   at that place suffices);
//! - further diagnostics at a claimed place are tolerated: error recovery
//!   produces them, and nobody decides them;
//! - a diagnostic anywhere else fails the example.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};

use crate::repo_paths::{RelPath, RelPathError};

use talkbank_model::{ErrorCode, ParserKind, Severity};

/// The page that holds a directory's claims.
pub const PAGE: &str = "README.md";

/// The areas of `spec/` that hold example directories, each searched
/// recursively for pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Area {
    /// `spec/rules/<CODE>/`: one directory per error code.
    Rules,
    /// `spec/notation/<name>/`: notation pages.
    Notation,
    /// `spec/gallery/`: whole-transcript examples.
    Gallery,
}

impl Area {
    /// Every area, in the order they are searched.
    pub const ALL: [Self; 3] = [Self::Rules, Self::Notation, Self::Gallery];

    /// The area's directory name under `spec/`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Rules => "rules",
            Self::Notation => "notation",
            Self::Gallery => "gallery",
        }
    }

    /// The area's directory relative to the repository root.
    #[must_use]
    pub const fn root(self) -> &'static str {
        match self {
            Self::Rules => "spec/rules",
            Self::Notation => "spec/notation",
            Self::Gallery => "spec/gallery",
        }
    }
}

/// What an example page is: a code's rule page, or a page of another area.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageLocation {
    /// `spec/rules/<CODE>/README.md`, the page of a registered code.
    Rule(ErrorCode),
    /// A page under `spec/notation/`.
    Notation,
    /// A page under `spec/gallery/`.
    Gallery,
}

/// An example page's place: its directory relative to `spec/`
/// (`rules/E505`) and what the page is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PagePath<'path> {
    /// The page's directory, relative to `spec/`.
    pub directory: &'path str,
    /// What the page is.
    pub location: PageLocation,
}

/// The page at the repository-relative `path` (`spec/rules/E505/README.md`),
/// or `None` when `path` is not an example page: a [`PAGE`] inside one of
/// the [`Area`]s.
///
/// The one statement of what an example page is, for the discovering walk
/// and for readers that do not walk the filesystem themselves (the
/// error-code gates read through their own probe-able tree).
///
/// # Errors
/// A page under `spec/rules/` that is not directly in a directory named for
/// a registered code: a rule page belongs to exactly one code.
pub fn page_location(path: &str) -> Option<Result<PagePath<'_>, String>> {
    let directory = path
        .strip_prefix("spec/")?
        .strip_suffix(PAGE)?
        .strip_suffix('/')?;
    let (area, rest) = Area::ALL.iter().find_map(|area| {
        let rest = directory.strip_prefix(area.name())?;
        (rest.is_empty() || rest.starts_with('/')).then_some((*area, rest))
    })?;
    let location = match area {
        Area::Notation => Ok(PageLocation::Notation),
        Area::Gallery => Ok(PageLocation::Gallery),
        Area::Rules => rest
            .strip_prefix('/')
            .filter(|code| !code.contains('/'))
            .and_then(ErrorCode::parse_exact)
            .map(PageLocation::Rule)
            .ok_or_else(|| {
                format!(
                    "{path} is under spec/rules but is not directly in a directory named for a \
                     registered code (a rule page is `spec/rules/<CODE>/README.md`)"
                )
            }),
    };
    Some(location.map(|location| PagePath {
        directory,
        location,
    }))
}

/// The rule profile a specification page's examples run under: a rule
/// page's code carries it in the registry (`rules = "strict_linkers"`), the
/// one owner of that fact; notation and gallery pages use the default.
///
/// # Errors
/// When the registry does not hold the code.
pub fn page_profile(
    registry: &talkbank_spec_vocabulary::registry::CodeRegistry,
    location: PageLocation,
) -> Result<talkbank_spec_vocabulary::rule_profile::RuleProfile, String> {
    match location {
        PageLocation::Notation | PageLocation::Gallery => {
            Ok(talkbank_spec_vocabulary::rule_profile::RuleProfile::Default)
        }
        PageLocation::Rule(code) => {
            let code: talkbank_spec_vocabulary::SpecErrorCode = code
                .as_str()
                .parse()
                .map_err(|error| format!("{code}: {error}"))?;
            registry
                .resolve(&code)
                .map(|entry| entry.rules())
                .map_err(|error| format!("{code}: {error}"))
        }
    }
}

/// A page's directory relative to `spec/` (`rules/E502`), the directory an
/// example's file is named within. Built only by [`every_example`], from
/// the page it found, so it is never derived from a file name (which, for a
/// row in a subdirectory such as `fixed/`, would be the wrong directory).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageDirectory(RelPath);

impl PageDirectory {
    /// The directory, relative to `spec/`.
    #[must_use]
    pub fn as_rel_path(&self) -> &RelPath {
        &self.0
    }
}

/// An example file named relative to `spec/` (`rules/E507/tab-only.cha`):
/// the one name the harness, the error-code demonstration gate and
/// `spec/known-failures.toml` share, so a lookup cannot miss by being
/// asked with an absolute or directory-relative path.
///
/// A [`RelPath`], so two spellings of one example (a host separator, a
/// leading `./`) are one name, and a name read from a file is parsed.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Deserialize)]
#[serde(transparent)]
pub struct ExampleName(RelPath);

impl ExampleName {
    /// The name of `row`'s file in the page directory `directory`, itself
    /// relative to `spec/`.
    ///
    /// # Errors
    /// When the row's file is not a relative path in the `/` spelling.
    pub fn of(directory: &PageDirectory, row: &ClaimRow) -> Result<Self, RelPathError> {
        RelPath::from_relative(row.file()).map(|file| Self(directory.as_rel_path().join(&file)))
    }

    /// The name `text` (`rules/E507/tab-only.cha`) gives.
    ///
    /// # Errors
    /// When `text` is not a relative path in the `/` spelling.
    pub fn parse(text: &str) -> Result<Self, RelPathError> {
        RelPath::parse(text).map(Self)
    }

    /// The name, relative to `spec/`.
    #[must_use]
    pub fn as_rel_path(&self) -> &RelPath {
        &self.0
    }

    /// For messages: the `/` spelling.
    #[must_use]
    pub fn display(&self) -> &RelPath {
        &self.0
    }

    /// Where the example is below the host directory `spec_root`.
    #[must_use]
    pub fn on_disk_under(&self, spec_root: &Path) -> PathBuf {
        self.0.on_disk_under(spec_root)
    }
}

impl std::fmt::Display for ExampleName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

pub use talkbank_spec_vocabulary::claims::{Claim, Decided, Place};

/// How an example is judged with CRLF and CR line endings, decided by its
/// claim ([`Claim::ending_judgment`]).
///
/// An invalid file must stay invalid under every ending; which diagnostics
/// report it there is detail, as which diagnostics report an invalid file is
/// detail between the parsers. A valid file (`nothing`, or only warnings)
/// must report exactly what it reports with LF: a valid file turning invalid,
/// or gaining a warning, under another ending is a defect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndingJudgment {
    /// Some error, whatever its code or place.
    Verdict,
    /// The same reports as with LF.
    Identical,
}

impl EndingJudgment {
    /// Select the report comparison required by an admitted claim.
    pub fn for_claim(claim: &Claim) -> Self {
        match claim.invalidates() {
            true => Self::Verdict,
            false => Self::Identical,
        }
    }

    /// Whether `found` (reported under the other ending) satisfies this
    /// judgment, given `lf` (reported for the authored file).
    pub fn holds(self, lf: &[Reported], found: &[Reported]) -> bool {
        match self {
            Self::Verdict => found.iter().any(Reported::is_error),
            Self::Identical => lf == found,
        }
    }
}

/// One row of a claim table, as the page's text gives it. Made only by
/// the page admission ([`ExampleDirectory::admit`]) from a row of the shared
/// table reader, so its file is always a relative `.cha` path whose stem can
/// be a transcript name.
#[derive(Debug, Clone)]
pub struct ClaimRow {
    /// The row as the shared table reader admitted it: its line, file and
    /// description.
    table: talkbank_spec_vocabulary::claim_table::TableRow,
    /// The file's own stem, admitted as a transcript name.
    stem: TranscriptStem,
    /// What Chatter must report for it, parsed from the row's claim cell.
    claim: Claim,
}

impl ClaimRow {
    /// The example file, relative to its directory (`fixed/x.cha` included).
    #[must_use]
    pub fn file(&self) -> &Path {
        self.table.file()
    }

    /// The page's plain-words description of what the file shows.
    #[must_use]
    pub fn shows(&self) -> &str {
        self.table.shows()
    }

    /// What Chatter must report for it.
    #[must_use]
    pub fn claim(&self) -> &Claim {
        &self.claim
    }
}

/// Where a specification directory's page and files are read from.
///
/// Admission ([`ExampleDirectory::admit`]) is the same whatever the source:
/// the page must parse, its rows and the directory's CHAT files must be the
/// same set, and a transcript-names file may only name listed files. Two
/// sources implement it: [`Disk`], the checkout as the filesystem holds it,
/// and the gates' [`crate::gate::ReadTree`], whose probes plant changes the
/// filesystem does not have. Before this trait the error-code demonstration
/// gate parsed claim tables on a route of its own and so skipped both
/// directory checks; now it reads the same admitted population as the
/// example harness.
///
/// Paths are in the source's own space: real paths for [`Disk`], paths
/// relative to the tree's root for a `ReadTree`.
pub trait ExampleTree {
    /// A file's text, as the source holds it.
    type Text: AsRef<str>;

    /// The text of the file at `path`.
    ///
    /// # Errors
    /// When the file is absent, unreadable or not UTF-8.
    fn read_text(&self, path: &Path) -> Result<Self::Text, PageError>;

    /// Every file below `dir`, at any depth, as paths in this source's space.
    ///
    /// # Errors
    /// When the directory cannot be enumerated: a failed walk is never a
    /// smaller set of files.
    fn files_under(&self, dir: &Path) -> Result<Vec<PathBuf>, PageError>;

    /// Whether `path` is a file in this source.
    fn is_file(&self, path: &Path) -> bool;

    /// Whether `path` is a directory in this source.
    fn is_dir(&self, path: &Path) -> bool;
}

/// The checkout as the filesystem holds it: the source every reader outside
/// the gates uses, and the only one whose examples can be read or copied
/// for validation ([`Example::read`], [`Example::subject`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Disk;

impl ExampleTree for Disk {
    type Text = String;

    fn read_text(&self, path: &Path) -> Result<String, PageError> {
        std::fs::read_to_string(path).map_err(|error| PageError::Unreadable {
            path: path.to_path_buf(),
            reason: error.to_string(),
        })
    }

    fn files_under(&self, dir: &Path) -> Result<Vec<PathBuf>, PageError> {
        let mut files = Vec::new();
        for entry in walkdir::WalkDir::new(dir).sort_by_file_name() {
            let entry = entry.map_err(|error| PageError::Unreadable {
                path: dir.to_path_buf(),
                reason: error.to_string(),
            })?;
            if entry.file_type().is_file() {
                files.push(entry.into_path());
            }
        }
        Ok(files)
    }

    fn is_file(&self, path: &Path) -> bool {
        path.is_file()
    }

    fn is_dir(&self, path: &Path) -> bool {
        path.is_dir()
    }
}

/// A gate's tree, read through its counted, probe-able interface, so a
/// gate that admits pages records the reads as its evidence and sees every
/// planted change.
impl ExampleTree for crate::gate::ReadTree {
    type Text = std::rc::Rc<str>;

    fn read_text(&self, path: &Path) -> Result<Self::Text, PageError> {
        let relative = relative_path(path)?;
        crate::gate::ReadTree::read_text(self, &relative).map_err(|error| PageError::Unreadable {
            path: path.to_path_buf(),
            reason: error.to_string(),
        })
    }

    fn files_under(&self, dir: &Path) -> Result<Vec<PathBuf>, PageError> {
        let relative = relative_path(dir)?;
        crate::gate::ReadTree::files_under(self, relative.as_str())
            .map(|files| {
                files
                    .iter()
                    .map(|file| PathBuf::from(file.as_str()))
                    .collect()
            })
            .map_err(|error| PageError::Unreadable {
                path: dir.to_path_buf(),
                reason: error.to_string(),
            })
    }

    fn is_file(&self, path: &Path) -> bool {
        relative_path(path).is_ok_and(|relative| self.file_exists(relative.as_str()))
    }

    fn is_dir(&self, path: &Path) -> bool {
        relative_path(path).is_ok_and(|relative| self.dir_exists(relative.as_str()))
    }
}

/// A tree path as the gates' trees spell it, refusing a path that is not
/// UTF-8 (which no tree path can be) rather than guessing at one.
fn relative_path(path: &Path) -> Result<RelPath, PageError> {
    RelPath::from_relative(path).map_err(|error| PageError::Unreadable {
        path: path.to_path_buf(),
        reason: format!("no tree holds it: {error}"),
    })
}

/// One example of an admitted [`ExampleDirectory`]: its row, where its file
/// is, and the transcript name it is validated under.
///
/// `S` is the [`ExampleTree`] it was admitted from. Only an example admitted
/// from [`Disk`] can be read or copied for validation, so an example a gate
/// admitted from a planted tree cannot be validated as if it were on disk.
#[derive(Debug, Clone)]
pub struct Example<S = Disk> {
    row: ClaimRow,
    /// The file, under the directory's root, in its source's space.
    path: PathBuf,
    /// The name [`TRANSCRIPT_NAMES`] gives it in place of its own stem, if
    /// any.
    given: Option<TranscriptStem>,
    /// The source it was admitted from. `fn() -> S` so the marker never
    /// changes whether an example can be shared across threads.
    source: std::marker::PhantomData<fn() -> S>,
}

impl<S> Example<S> {
    /// Its row on the page.
    #[must_use]
    pub fn row(&self) -> &ClaimRow {
        &self.row
    }

    /// The example file, relative to its directory.
    #[must_use]
    pub fn file(&self) -> &Path {
        self.row.file()
    }

    /// The page's plain-words description of what the file shows.
    #[must_use]
    pub fn shows(&self) -> &str {
        self.row.shows()
    }

    /// What Chatter must report for it.
    #[must_use]
    pub fn claim(&self) -> &Claim {
        self.row.claim()
    }

    /// The file, under the directory's root.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The transcript name the example is validated under: the name the
    /// directory's [`TRANSCRIPT_NAMES`] gives it, or else its own stem.
    #[must_use]
    pub fn validated_as(&self) -> &TranscriptStem {
        self.given.as_ref().unwrap_or(&self.row.stem)
    }

    /// The transcript name it is validated under, as validation takes it:
    /// always named, by [`Self::validated_as`].
    #[must_use]
    pub fn transcript_name(&self) -> talkbank_model::model::TranscriptName<'_> {
        talkbank_model::model::TranscriptName::Named(self.validated_as().stem().as_stem())
    }

    /// The same name, owned, for a reader that must hold it past the
    /// example's borrow.
    #[must_use]
    pub fn owned_transcript_name(&self) -> talkbank_model::model::OwnedTranscriptName {
        talkbank_model::model::OwnedTranscriptName::Named(self.validated_as().stem().clone())
    }
}

/// What only an example on disk can do: be read, and be copied under its
/// transcript name for validation.
impl Example<Disk> {
    /// The text of its file.
    ///
    /// # Errors
    /// When the file cannot be read, naming it.
    pub fn read(&self) -> Result<String, PageError> {
        std::fs::read_to_string(&self.path).map_err(|error| PageError::Unreadable {
            path: self.path.clone(),
            reason: error.to_string(),
        })
    }

    /// The file to validate: the example itself, or, when it has a given
    /// transcript name, a copy written under that name in its own directory
    /// below `scratch`, so no two names share a directory and a
    /// case-insensitive volume cannot merge them.
    ///
    /// # Errors
    /// When the example cannot be read or the copy cannot be written.
    pub fn subject(&self, scratch: &Path) -> Result<PathBuf, PageError> {
        let Some(name) = &self.given else {
            return Ok(self.path.clone());
        };
        let unreadable = |path: &Path, error: std::io::Error| PageError::Unreadable {
            path: path.to_path_buf(),
            reason: error.to_string(),
        };
        let directory = scratch.join(self.file());
        std::fs::create_dir_all(&directory).map_err(|error| unreadable(&directory, error))?;
        let copy = directory.join(format!("{}.cha", name.as_str()));
        let bytes = std::fs::read(&self.path).map_err(|error| unreadable(&self.path, error))?;
        std::fs::write(&copy, bytes).map_err(|error| unreadable(&copy, error))?;
        Ok(copy)
    }
}

/// The optional file in a specification directory that gives an example a
/// transcript name other than its own file name.
///
/// A rule about the file's own name (W109, W110) has the name as the content
/// under test, and some names cannot be a tracked file name: git on macOS
/// precomposes a decomposed (NFD) name, and a case-insensitive volume cannot
/// hold `Session.cha` beside `session.cha`. The file is TOML, whose `\u`
/// escapes spell such a name exactly:
///
/// ```toml
/// [names]
/// "decomposed-transcript-name.cha" = "Ho\u0308chste"
/// ```
pub const TRANSCRIPT_NAMES: &str = "transcript-names.toml";

/// The transcript name an example is validated under: one file stem, so it
/// can be written as a file name with `.cha` after it. Either an example
/// file's own stem or a name [`TRANSCRIPT_NAMES`] gives in its place.
///
/// It holds the model's own [`talkbank_model::model::OwnedFileStem`], so the
/// name a reader validates under is the one admitted here: nobody re-admits
/// the text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TranscriptStem(talkbank_model::model::OwnedFileStem);

impl TranscriptStem {
    /// Admit `text` as one file stem: nonempty, no path separator, NUL or
    /// `.cha` suffix in any letter case, and not `.` or `..`, and a stem the
    /// model admits.
    fn admit(text: &str) -> Option<Self> {
        let suffixed = text
            .len()
            .checked_sub(4)
            .and_then(|start| text.get(start..))
            .is_some_and(|tail| tail.eq_ignore_ascii_case(".cha"));
        let bad = text.is_empty()
            || text == "."
            || text == ".."
            || suffixed
            || text.contains(['/', '\\', '\0']);
        if bad {
            return None;
        }
        talkbank_model::model::OwnedFileStem::new(text)
            .ok()
            .map(Self)
    }

    /// The name, exactly.
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.0.as_stem().as_str()
    }

    /// The name as the model's admitted stem.
    #[must_use]
    pub fn stem(&self) -> &talkbank_model::model::OwnedFileStem {
        &self.0
    }
}

/// The shape of [`TRANSCRIPT_NAMES`].
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct TranscriptNamesFile {
    names: BTreeMap<PathBuf, String>,
}

/// A specification directory whose page and files agree, one row per file,
/// admitted from the [`ExampleTree`] `S`.
#[derive(Debug, Clone)]
pub struct ExampleDirectory<S = Disk> {
    root: PathBuf,
    examples: Vec<Example<S>>,
}

/// Why a page cannot be read as claims. Every variant names the page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageError {
    /// The page or a file could not be read.
    Unreadable {
        /// What could not be read.
        path: PathBuf,
        /// The operating system's reason.
        reason: String,
    },
    /// The page's claim table cannot be read: no table, or a row of the
    /// wrong shape or with a malformed file cell, as the shared table reader
    /// ([`talkbank_spec_vocabulary::claim_table`]) says.
    Table {
        /// The page.
        page: PathBuf,
        /// What the table reader refused.
        error: talkbank_spec_vocabulary::claim_table::TableError,
    },
    /// A claim cell cannot be read.
    ClaimCell {
        /// The page.
        page: PathBuf,
        /// The 1-based line of the row.
        line: usize,
        /// The part that could not be read.
        part: String,
    },
    /// The same file has two rows.
    DuplicateRow {
        /// The page.
        page: PathBuf,
        /// The file.
        file: PathBuf,
    },
    /// A row names a file the directory does not have.
    RowWithoutFile {
        /// The page.
        page: PathBuf,
        /// The file.
        file: PathBuf,
    },
    /// The directory has a CHAT file the table does not claim.
    FileWithoutRow {
        /// The page.
        page: PathBuf,
        /// The file.
        file: PathBuf,
    },
    /// The transcript-names file names a file the table does not list.
    NameForNoRow {
        /// The transcript-names file.
        names: PathBuf,
        /// The file it names.
        file: PathBuf,
    },
    /// A transcript name is not one file stem.
    TranscriptName {
        /// The transcript-names file.
        names: PathBuf,
        /// The file it names.
        file: PathBuf,
        /// The name as written.
        name: String,
    },
}

impl fmt::Display for PageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable { path, reason } => {
                write!(f, "{}: cannot be read: {reason}", path.display())
            }
            Self::Table { page, error } => write!(f, "{}: {error}", page.display()),
            Self::ClaimCell { page, line, part } => write!(
                f,
                "{}:{line}: cannot read the claim `{part}`; write `nothing`, or claims like \
                 `E543 line 4` or `E504 end of file` separated by `;`",
                page.display()
            ),
            Self::DuplicateRow { page, file } => {
                write!(f, "{}: {} has two rows", page.display(), file.display())
            }
            Self::RowWithoutFile { page, file } => write!(
                f,
                "{}: the row for {} names no file in the directory",
                page.display(),
                file.display()
            ),
            Self::NameForNoRow { names, file } => write!(
                f,
                "{}: gives a transcript name to {}, which the page does not list",
                names.display(),
                file.display()
            ),
            Self::TranscriptName { names, file, name } => write!(
                f,
                "{}: the transcript name {name:?} for {} is not one file stem (nonempty, no \
                 path separator, no `.cha`)",
                names.display(),
                file.display()
            ),
            Self::FileWithoutRow { page, file } => write!(
                f,
                "{}: {} has no row; every example file needs a claim",
                page.display(),
                file.display()
            ),
        }
    }
}

impl std::error::Error for PageError {}

impl<S: ExampleTree> ExampleDirectory<S> {
    /// Read `root`'s page from `tree` and admit it only if its rows and the
    /// directory's CHAT files (searched recursively) are the same set, and
    /// its transcript-names file, if any, names only listed files.
    ///
    /// # Errors
    /// The first way the page, its files or its transcript names disagree.
    pub fn admit(tree: &S, root: &Path) -> Result<Self, PageError> {
        let page = root.join(PAGE);
        let text = tree.read_text(&page)?;
        let rows = parse_table(&page, text.as_ref())?;
        let mut claimed = BTreeSet::new();
        for row in &rows {
            if !claimed.insert(row.file().to_path_buf()) {
                return Err(PageError::DuplicateRow {
                    page,
                    file: row.file().to_path_buf(),
                });
            }
        }
        let present = chat_files_under(tree, root)?;
        if let Some(file) = claimed.difference(&present).next() {
            return Err(PageError::RowWithoutFile {
                page,
                file: file.clone(),
            });
        }
        if let Some(file) = present.difference(&claimed).next() {
            return Err(PageError::FileWithoutRow {
                page,
                file: file.clone(),
            });
        }
        let names_path = root.join(TRANSCRIPT_NAMES);
        let mut given = BTreeMap::new();
        if tree.is_file(&names_path) {
            let text = tree.read_text(&names_path)?;
            let parsed: TranscriptNamesFile =
                toml::from_str(text.as_ref()).map_err(|error| PageError::Unreadable {
                    path: names_path.clone(),
                    reason: error.to_string(),
                })?;
            for (file, name) in parsed.names {
                if !claimed.contains(&file) {
                    return Err(PageError::NameForNoRow {
                        names: names_path,
                        file,
                    });
                }
                let Some(stem) = TranscriptStem::admit(&name) else {
                    return Err(PageError::TranscriptName {
                        names: names_path,
                        file,
                        name,
                    });
                };
                given.insert(file, stem);
            }
        }
        let examples = rows
            .into_iter()
            .map(|row| Example {
                path: root.join(row.file()),
                given: given.remove(row.file()),
                row,
                source: std::marker::PhantomData,
            })
            .collect();
        Ok(Self {
            root: root.to_path_buf(),
            examples,
        })
    }

    /// The directory, in its source's space.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Its examples, in page order.
    pub fn examples(&self) -> &[Example<S>] {
        &self.examples
    }
}

impl ExampleDirectory<Disk> {
    /// Read `root`'s page from disk and admit it; see [`Self::admit`].
    ///
    /// # Errors
    /// As [`Self::admit`].
    pub fn load(root: &Path) -> Result<Self, PageError> {
        Self::admit(&Disk, root)
    }

    /// The rule directory of `code`, `spec/rules/<code>/`: the one way a
    /// reader names a rule's examples, by a code the compiler knows rather
    /// than a string.
    ///
    /// # Errors
    /// As [`ExampleDirectory::load`], when the page or its files disagree,
    /// or the code has no rule directory.
    pub fn rule(code: ErrorCode) -> Result<Self, PageError> {
        Self::load(&crate::repo_paths::spec_path(&format!(
            "rules/{}",
            code.as_str()
        )))
    }

    /// Each example with the text of its file, in page order.
    ///
    /// # Errors
    /// When a file cannot be read, naming it.
    pub fn sources(&self) -> impl Iterator<Item = Result<(&Example, String), PageError>> {
        self.examples
            .iter()
            .map(|example| example.read().map(|text| (example, text)))
    }
}

/// Every specification directory under `spec_root` in `tree`: each
/// directory below `rules/`, `notation/` and `gallery/` that holds a page,
/// in the order the tree lists them.
///
/// # Errors
/// When an area that is present cannot be enumerated.
pub fn discover<S: ExampleTree>(tree: &S, spec_root: &Path) -> Result<Vec<PathBuf>, PageError> {
    let mut found = Vec::new();
    for area in Area::ALL {
        let area_root = spec_root.join(area.name());
        if !tree.is_dir(&area_root) {
            continue;
        }
        for file in tree.files_under(&area_root)? {
            // A page found by the walk always has the directory it was found in.
            if file.file_name().is_some_and(|name| name == PAGE)
                && let Some(directory) = file.parent()
            {
                found.push(directory.to_path_buf());
            }
        }
    }
    Ok(found)
}

/// One example of the specification, with what a reader needs to run it the
/// way the example harness does: its name relative to `spec/`, its page's
/// directory and the rule profile its page's code declares.
///
/// Built only by [`every_example`], so holding one means its page was
/// admitted ([`ExampleDirectory::load`]) and placed ([`page_location`]) and
/// its profile resolved ([`page_profile`]): no reader walks `spec/` or
/// re-derives a profile for itself.
#[derive(Debug, Clone)]
pub struct ProfiledExample<S = Disk> {
    example: Example<S>,
    name: ExampleName,
    page: PageDirectory,
    location: PageLocation,
    profile: talkbank_spec_vocabulary::rule_profile::RuleProfile,
}

impl<S> ProfiledExample<S> {
    /// The admitted example: its row, file and transcript name.
    #[must_use]
    pub fn example(&self) -> &Example<S> {
        &self.example
    }

    /// Its file, named relative to `spec/` (`rules/E507/tab-only.cha`).
    #[must_use]
    pub fn name(&self) -> &ExampleName {
        &self.name
    }

    /// Its page's directory, relative to `spec/` (`rules/E507`).
    #[must_use]
    pub fn page(&self) -> &PageDirectory {
        &self.page
    }

    /// What its page is: a code's rule page, or a notation or gallery page.
    #[must_use]
    pub const fn location(&self) -> PageLocation {
        self.location
    }

    /// The rules it is validated under.
    #[must_use]
    pub fn profile(&self) -> talkbank_spec_vocabulary::rule_profile::RuleProfile {
        self.profile
    }

    /// The transcript name it is validated under; see
    /// [`Example::transcript_name`].
    #[must_use]
    pub fn transcript_name(&self) -> talkbank_model::model::TranscriptName<'_> {
        self.example.transcript_name()
    }
}

/// Why the specification's examples cannot be admitted as one population.
#[derive(Debug)]
pub enum ExampleSetError {
    /// The areas could not be walked.
    Walk(PageError),
    /// Every page that could not be admitted.
    Pages(Vec<PageError>),
    /// A page in the wrong place, or one whose code the registry cannot
    /// resolve.
    Placement(String),
    /// The code registry could not be loaded.
    Registry(String),
    /// No example at all: a reader iterating nothing passes vacuously.
    Empty(PathBuf),
}

impl fmt::Display for ExampleSetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Walk(error) => write!(f, "{error}"),
            Self::Pages(errors) => {
                for (index, error) in errors.iter().enumerate() {
                    if index > 0 {
                        f.write_str("\n")?;
                    }
                    write!(f, "{error}")?;
                }
                Ok(())
            }
            Self::Placement(why) | Self::Registry(why) => f.write_str(why),
            Self::Empty(root) => write!(f, "no example pages found under {}", root.display()),
        }
    }
}

impl std::error::Error for ExampleSetError {}

/// Every example of the specification under `spec_root` in `tree`, in page
/// order within [`discover`]'s order, each with its page and profile.
///
/// Readers of the committed specification use [`every_committed_example`],
/// which is this over [`Disk`], admitted once per process. The error-code
/// demonstration gate calls it over its probe-able tree, so the population
/// it counts claims from is admitted exactly as the harness's is.
///
/// # Errors
/// Every page that cannot be admitted; a page in the wrong place or for an
/// unregistered code; or no example at all.
pub fn every_example<S: ExampleTree>(
    tree: &S,
    spec_root: &Path,
    registry: &talkbank_spec_vocabulary::registry::CodeRegistry,
) -> Result<Vec<ProfiledExample<S>>, ExampleSetError> {
    let mut examples = Vec::new();
    let mut page_errors = Vec::new();
    for directory in discover(tree, spec_root).map_err(ExampleSetError::Walk)? {
        let ExampleDirectory {
            root,
            examples: rows,
        } = match ExampleDirectory::admit(tree, &directory) {
            Ok(loaded) => loaded,
            Err(error) => {
                page_errors.push(error);
                continue;
            }
        };
        // The page's directory relative to `spec/`, from its components, so
        // `page_location` reads the same `/` spelling on every platform.
        let within = RelPath::under(spec_root, &root)
            .map_err(|error| ExampleSetError::Placement(error.to_string()))?;
        let page = format!("spec/{within}/{PAGE}");
        let placed = page_location(&page)
            .ok_or_else(|| ExampleSetError::Placement(format!("{page} is not an example page")))?
            .map_err(ExampleSetError::Placement)?;
        let profile =
            page_profile(registry, placed.location).map_err(ExampleSetError::Placement)?;
        let page = PageDirectory(within);
        let location = placed.location;
        for example in rows {
            let name = ExampleName::of(&page, example.row())
                .map_err(|error| ExampleSetError::Placement(error.to_string()))?;
            examples.push(ProfiledExample {
                name,
                page: page.clone(),
                location,
                example,
                profile,
            });
        }
    }
    if !page_errors.is_empty() {
        return Err(ExampleSetError::Pages(page_errors));
    }
    if examples.is_empty() {
        return Err(ExampleSetError::Empty(spec_root.to_path_buf()));
    }
    Ok(examples)
}

/// Every example of the committed specification of this checkout, resolved
/// against its committed code registry and admitted once per process.
///
/// THE population "all the spec examples" means: the example harness judges
/// it, [`crate::chat_corpus::ChatCorpus::specification`] parses it, and every
/// other reader that needs every example reads it here instead of walking
/// the areas itself.
///
/// # Errors
/// As [`every_example`], or when the registry cannot be loaded; the failure
/// is retained and returned to every caller.
pub fn every_committed_example() -> Result<&'static [ProfiledExample], &'static ExampleSetError> {
    static EXAMPLES: std::sync::OnceLock<Result<Vec<ProfiledExample>, ExampleSetError>> =
        std::sync::OnceLock::new();
    EXAMPLES
        .get_or_init(|| {
            let root = crate::repo_paths::workspace_root();
            let registry = talkbank_spec_vocabulary::registry::CodeRegistry::load(root)
                .map_err(|error| ExampleSetError::Registry(error.to_string()))?;
            every_example(&Disk, &root.join("spec"), &registry)
        })
        .as_ref()
        .map(Vec::as_slice)
}

/// The admitted example named `name` relative to `spec/`
/// (`rules/E501/second-languages.cha`), from [`every_committed_example`]:
/// a test that names one example reads it through the population rather
/// than a path of its own.
///
/// # Errors
/// When the population cannot be admitted or holds no such example.
pub fn committed_example(name: &str) -> Result<&'static ProfiledExample, String> {
    let examples = every_committed_example().map_err(ToString::to_string)?;
    let wanted = ExampleName::parse(name).map_err(|error| error.to_string())?;
    examples
        .iter()
        .find(|example| example.name() == &wanted)
        .ok_or_else(|| format!("no specification example {name}"))
}

/// The `.cha` files below `root` in `tree`, relative to `root`.
fn chat_files_under<S: ExampleTree>(tree: &S, root: &Path) -> Result<BTreeSet<PathBuf>, PageError> {
    let mut files = BTreeSet::new();
    for path in tree.files_under(root)? {
        if path.extension().is_some_and(|ext| ext == "cha") {
            let relative = path
                .strip_prefix(root)
                .map_err(|error| PageError::Unreadable {
                    path: path.clone(),
                    reason: error.to_string(),
                })?;
            files.insert(relative.to_path_buf());
        }
    }
    Ok(files)
}

/// The rows of the first claim table on the page, from its text alone,
/// read by the one table reader the harness and the generators share
/// ([`talkbank_spec_vocabulary::claim_table`]), with each file's stem
/// admitted as a transcript name and each claim cell parsed.
///
/// This reads claims without checking them against the directory's files;
/// [`ExampleDirectory::admit`] is the admission that does both, and the only
/// caller.
///
/// # Errors
///
/// When the page has no claim table or a row is malformed.
fn parse_table(page: &Path, text: &str) -> Result<Vec<ClaimRow>, PageError> {
    let rows = talkbank_spec_vocabulary::claim_table::parse_table(text).map_err(|error| {
        PageError::Table {
            page: page.to_path_buf(),
            error,
        }
    })?;
    rows.into_iter()
        .map(|table| {
            Ok(ClaimRow {
                stem: admit_file_stem(page, &table)?,
                claim: parse_claim_cell(page, table.line(), table.claim())?,
                table,
            })
        })
        .collect()
}

/// The stem of a table row's file, admitted as a transcript name: the
/// table reader has already admitted the path as relative and `.cha`.
fn admit_file_stem(
    page: &Path,
    row: &talkbank_spec_vocabulary::claim_table::TableRow,
) -> Result<TranscriptStem, PageError> {
    row.file()
        .file_stem()
        .and_then(std::ffi::OsStr::to_str)
        .and_then(TranscriptStem::admit)
        .ok_or_else(|| PageError::Table {
            page: page.to_path_buf(),
            error: talkbank_spec_vocabulary::claim_table::TableError::FileCell {
                line: row.line(),
                cell: format!("`{}`", row.file().display()),
            },
        })
}

/// A claim cell: `nothing`, or decided diagnostics separated by `;`.
fn parse_claim_cell(page: &Path, line: usize, cell: &str) -> Result<Claim, PageError> {
    Claim::parse(cell).map_err(|error| PageError::ClaimCell {
        page: page.to_path_buf(),
        line,
        part: error.into_part(),
    })
}

/// One diagnostic as a parser reported it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reported {
    /// Its code, which also decides its severity.
    pub code: ErrorCode,
    /// Where it points; `None` for a diagnostic with no place in the file.
    pub place: Option<Place>,
}

impl Reported {
    /// Error or warning, derived from the code's kind as every diagnostic's
    /// severity is.
    #[must_use]
    pub const fn severity(&self) -> Severity {
        self.code.severity()
    }

    /// Whether it is an error, the severity that makes a file invalid.
    #[must_use]
    pub const fn is_error(&self) -> bool {
        matches!(self.severity(), Severity::Error)
    }
}

/// How a report falls short of a claim.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shortfall {
    /// A claimed warning or style finding was not reported at its place.
    Missing(Decided),
    /// No error was reported at a place claimed to hold one.
    Unflagged(Place),
    /// The claimed place holds errors, none under the claimed code.
    Miscoded {
        /// The claimed invalidity.
        claimed: Decided,
        /// The first error code reported at its place instead.
        first: ErrorCode,
        /// Any further error codes reported there.
        rest: Vec<ErrorCode>,
    },
    /// No error at all was reported anywhere in a file claimed invalid
    /// (re2c's test, which judges the verdict and never the place).
    NoError,
    /// A diagnostic was reported where nothing was claimed.
    Unclaimed(Reported),
}

impl fmt::Display for Shortfall {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing(decided) => write!(f, "missing {} at {}", decided.code, decided.place),
            Self::Unflagged(place) => write!(f, "no error at {place}"),
            Self::Miscoded {
                claimed,
                first,
                rest,
            } => {
                write!(
                    f,
                    "{} at {} reported as {first}",
                    claimed.code, claimed.place
                )?;
                rest.iter().try_for_each(|code| write!(f, " {code}"))
            }
            Self::NoError => f.write_str("no error anywhere in a file claimed invalid"),
            Self::Unclaimed(reported) => match reported.place {
                Some(place) => write!(f, "unclaimed {} at {place}", reported.code),
                None => write!(f, "unclaimed {} with no place in the file", reported.code),
            },
        }
    }
}

/// Judge what `parser` reported for a file against the page's claim; an
/// empty result means the claim holds.
///
/// Tree-sitter is held to the claim's places and codes: each claimed
/// diagnostic must be reported at its place under its own code.
/// Editors use the code to select the appropriate response.
/// An invalidity whose place holds only other errors is
/// [`Shortfall::Miscoded`]; one whose place holds no error is
/// [`Shortfall::Unflagged`], the worse failure. A file claimed valid
/// (no claimed invalidity) must report nothing at an unclaimed place;
/// further errors in a file claimed invalid are left unjudged, since what a
/// parser reports after recovery is detail.
///
/// The re2c parser is judged by verdict only, never by code or place: on a
/// file claimed invalid it must report some error, anywhere in the file; on
/// a file claimed to be valid it must report no error, and on a `nothing`
/// claim nothing at all.
pub fn judge(claim: &Claim, parser: ParserKind, reported: &[Reported]) -> Vec<Shortfall> {
    match parser {
        ParserKind::TreeSitter => judge_places(claim, reported),
        ParserKind::Re2c => judge_verdict(claim, reported),
    }
}

/// Every claimed diagnostic reported at its place under its code, and, on a
/// file claimed valid, no report at an unclaimed place.
fn judge_places(claim: &Claim, reported: &[Reported]) -> Vec<Shortfall> {
    let mut shortfalls: Vec<Shortfall> = claim
        .decided()
        .filter_map(|decided| {
            let here = || {
                reported
                    .iter()
                    .filter(|report| report.place == Some(decided.place))
            };
            if here().any(|report| report.code == decided.code) {
                return None;
            }
            Some(match decided.invalidates() {
                false => Shortfall::Missing(*decided),
                true => {
                    let mut errors = here()
                        .filter(|report| report.is_error())
                        .map(|report| report.code);
                    match errors.next() {
                        None => Shortfall::Unflagged(decided.place),
                        Some(first) => Shortfall::Miscoded {
                            claimed: *decided,
                            first,
                            rest: errors.collect(),
                        },
                    }
                }
            })
        })
        .collect();
    if !claim.invalidates() {
        let claimed: BTreeSet<Place> = claim.decided().map(|decided| decided.place).collect();
        shortfalls.extend(
            reported
                .iter()
                .filter(|report| !report.place.is_some_and(|place| claimed.contains(&place)))
                .map(|report| Shortfall::Unclaimed(*report)),
        );
    }
    shortfalls
}

/// The verdict: some error anywhere in a file claimed invalid, and none on a
/// file claimed valid.
fn judge_verdict(claim: &Claim, reported: &[Reported]) -> Vec<Shortfall> {
    match claim {
        Claim::Nothing => reported.iter().copied().map(Shortfall::Unclaimed).collect(),
        Claim::Reports { .. } if !claim.invalidates() => reported
            .iter()
            .filter(|report| report.is_error())
            .copied()
            .map(Shortfall::Unclaimed)
            .collect(),
        Claim::Reports { .. } => match reported.iter().any(Reported::is_error) {
            true => Vec::new(),
            false => vec![Shortfall::NoError],
        },
    }
}

pub mod known_failures;

#[cfg(test)]
mod tests;
