//! CHAT publication boundary. No existing destination is opened for writing.
//!
//! Admission -> fully written staging -> atomic publication, through
//! `talkbank_transform::file_replacement`: the bytes are written beside the
//! destination as `<name><random>.chatter-tmp`, synchronized, and renamed. A
//! new output never clobbers a file that appears in the meantime; an existing
//! one keeps its permissions. The same code runs on every platform, so nothing
//! else of the old file (extended attributes, ACLs, owner, timestamps, file
//! flags) is carried over, and a refused publication leaves no stage. These are
//! ordinary local-filesystem guarantees, not a compare-and-swap against
//! concurrent writers or directory crash durability.

use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use talkbank_transform::Rewrite;
use talkbank_transform::file_replacement::FileReplacement;
use talkbank_transform::source_edit::{EditedSource, NotReproducible, SourceBoundEdit};

/// Publication failures remain distinct from parser/content failures.
#[derive(Debug, thiserror::Error)]
pub(super) enum PublicationError {
    #[error("output must name a file in an existing directory")]
    OutputPath,
    #[error("publication refuses symlink and nonregular output targets")]
    UnsupportedTarget,
    #[error("publication refuses a read-only output file")]
    ReadOnly,
    #[error("output changed before publication")]
    Changed,
    #[error(transparent)]
    Io(#[from] io::Error),
}

type Result<T> = std::result::Result<T, PublicationError>;

/// A destination admitted for publication. Only `admit` constructs it; there
/// is no raw-parts constructor.
enum Destination {
    New(PathBuf),
    Replace(ExistingFile),
}

/// An existing regular, writable file, named directly (not through a
/// symlink: today's policy refuses symlinked outputs), with the identity
/// observed at admission. The retained handle keeps that identity comparable
/// until publication.
struct ExistingFile {
    path: PathBuf,
    identity: same_file::Handle,
}

impl ExistingFile {
    /// `path`'s `symlink_metadata` already showed a writable regular file.
    /// Opening follows symlinks, so the path is observed again after the
    /// open: a symlink swapped in between the two observations is refused.
    fn admit(path: PathBuf) -> Result<Self> {
        let identity = same_file::Handle::from_file(fs::File::open(&path)?)?;
        let existing = Self { path, identity };
        existing.unchanged()?;
        Ok(existing)
    }

    /// The name still holds the admitted regular file.
    fn unchanged(&self) -> Result<()> {
        if !fs::symlink_metadata(&self.path)?.is_file()
            || same_file::Handle::from_path(&self.path)? != self.identity
        {
            return Err(PublicationError::Changed);
        }
        Ok(())
    }
}

/// Completed staging; it cannot be constructed from incomplete output bytes.
/// `Destination::stage` is its only constructor, after the write.
struct StagedOutput {
    replacement: FileReplacement,
    destination: Destination,
}

/// Proof that publication, rather than merely serialization, succeeded.
/// Both constructors are in `StagedOutput::publish`, after successful persistence.
pub(super) struct PublishedOutput(PathBuf);

impl PublishedOutput {
    /// The resolved destination that was published.
    pub(super) fn path(&self) -> &Path {
        &self.0
    }
}

impl Destination {
    fn admit(path: &Path) -> Result<Self> {
        let name = path.file_name().ok_or(PublicationError::OutputPath)?;
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let resolved = fs::canonicalize(parent)?.join(name);
        match fs::symlink_metadata(&resolved) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::New(resolved)),
            Err(error) => Err(error.into()),
            Ok(attributes) => {
                if !attributes.is_file() {
                    return Err(PublicationError::UnsupportedTarget);
                }
                if attributes.permissions().readonly() {
                    return Err(PublicationError::ReadOnly);
                }
                ExistingFile::admit(resolved).map(Self::Replace)
            }
        }
    }

    fn path(&self) -> &Path {
        match self {
            Self::New(path) => path,
            Self::Replace(existing) => &existing.path,
        }
    }

    fn stage(self, text: &str) -> Result<StagedOutput> {
        Ok(StagedOutput {
            replacement: FileReplacement::with_contents(self.path(), text.as_bytes())?,
            destination: self,
        })
    }
}

impl StagedOutput {
    fn path(&self) -> &Path {
        self.destination.path()
    }

    fn publish(self) -> Result<PublishedOutput> {
        let Self {
            replacement,
            destination,
        } = self;
        match destination {
            Destination::New(path) => {
                replacement.publish_new()?;
                Ok(PublishedOutput(path))
            }
            Destination::Replace(existing) => {
                existing.unchanged()?;
                replacement.publish()?;
                Ok(PublishedOutput(existing.path))
            }
        }
    }
}

/// The bytes used for planning and the identity of the file they came from.
/// Retaining the handle prevents path replacement from impersonating this source.
pub(super) struct SourceSnapshot {
    path: PathBuf,
    identity: same_file::Handle,
    text: String,
}

/// The retained file identity carried alongside the original repair bytes.
pub(super) struct RepairOrigin {
    path: PathBuf,
    identity: same_file::Handle,
}

impl RepairOrigin {
    pub(super) fn path(&self) -> &Path {
        &self.path
    }
}

impl SourceSnapshot {
    pub(super) fn read(path: &Path) -> Result<Self> {
        let mut file = fs::File::open(path)?;
        if !file.metadata()?.is_file() {
            return Err(PublicationError::UnsupportedTarget);
        }
        let mut text = String::new();
        file.read_to_string(&mut text)?;
        Ok(Self {
            path: path.to_owned(),
            identity: same_file::Handle::from_file(file)?,
            text,
        })
    }

    pub(super) fn text(&self) -> &str {
        &self.text
    }
    pub(super) fn path(&self) -> &Path {
        &self.path
    }

    pub(super) fn start_repair(
        self,
        parse: talkbank_model::ErrorFreeChatFile,
    ) -> std::result::Result<SourceBoundEdit<'static, RepairOrigin>, NotReproducible> {
        SourceBoundEdit::open(
            self.text,
            RepairOrigin {
                path: self.path,
                identity: self.identity,
            },
            parse,
        )
    }

    pub(super) fn finish_repair(
        edited: EditedSource<'static, RepairOrigin>,
    ) -> (Self, String, talkbank_model::ChatFile) {
        let (original, origin, text, model) = edited.into_parts();
        let source = Self {
            path: origin.path,
            identity: origin.identity,
            text: original.into_owned(),
        };
        (source, text, model)
    }

    /// Canonicalization (parse, full validation, loss-checked rewrite)
    /// retains the exact snapshot that supplied source and name.
    /// The transcript is validated under the name of the file actually
    /// written: `written` (an `-o` path), or this snapshot's own path when
    /// the output goes to stdout or over the input.
    pub(super) fn normalize(
        &self,
        written: Option<&Path>,
    ) -> std::result::Result<PreparedNormalization<'_>, talkbank_transform::PipelineError> {
        let input = talkbank_transform::NormalizationSource::new(
            self.text(),
            talkbank_model::model::TranscriptName::for_path(written.unwrap_or(self.path())),
        );
        let rewrite = talkbank_transform::normalize_chat(input)?;
        Ok(PreparedNormalization {
            source: self,
            rewrite,
        })
    }

    fn recheck(&self, destination: &Path) -> Result<()> {
        let mut file = fs::File::open(destination)?;
        let identity = same_file::Handle::from_file(file.try_clone()?)?;
        let mut current = String::new();
        file.read_to_string(&mut current)?;
        if identity != self.identity || current != self.text {
            return Err(PublicationError::Changed);
        }
        Ok(())
    }
}

/// One completed rewrite remains associated with its producing file snapshot.
/// Only the snapshot's fixed normalization operation constructs this owner.
pub(super) struct PreparedNormalization<'source> {
    source: &'source SourceSnapshot,
    rewrite: Rewrite,
}

impl PreparedNormalization<'_> {
    pub(super) fn text(&self) -> &str {
        self.rewrite.text()
    }

    pub(super) fn publish(self, path: &Path) -> Result<PublishedOutput> {
        let destination = Destination::admit(path)?;
        self.source.recheck(self.source.path())?;
        let staged = destination.stage(self.rewrite.text())?;
        self.source.recheck(self.source.path())?;
        staged.publish()
    }
}

/// A staged replacement retains its planning source until publication.
struct StagedReplacement<'source> {
    source: &'source SourceSnapshot,
    output: StagedOutput,
}

impl<'source> StagedReplacement<'source> {
    // Private: callers must enter through a content-admitted fix or transform.
    fn stage(source: &'source SourceSnapshot, text: &str) -> Result<Self> {
        let destination = Destination::admit(source.path())?;
        source.recheck(destination.path())?;
        Ok(Self {
            source,
            output: destination.stage(text)?,
        })
    }

    fn publish(self) -> Result<PublishedOutput> {
        self.source.recheck(self.output.path())?;
        self.output.publish()
    }
}

/// Consume a policy-checked fix; a raw string cannot enter this writer.
pub(super) fn publish_fix(fix: super::fix::SourceFix<'_>) -> Result<PublishedOutput> {
    let (source, checked) = fix.into_parts();
    StagedReplacement::stage(source, checked.text())?.publish()
}

/// Publish the completed transform bytes retained with their producing source snapshot.
pub(super) fn publish_transform(edit: super::debug::PreparedTransform) -> Result<PublishedOutput> {
    let (source, text) = edit.into_parts();
    StagedReplacement::stage(&source, &text)?.publish()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The sorted names in `directory`, to show that no stage remains.
    fn names(directory: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(directory)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    /// Guards: Source byte identity remains current before and after replacement staging
    /// Kind: contract
    /// Not a type: SourceSnapshot alone constructs PreparedNormalization through its actual
    ///   normalization operation. SourceFix privately retains the exact planning snapshot and
    ///   PostCheckedFix produced by fixed diagnosis and post-checking. Publication consumes those
    ///   associated owners. The former independently supplied snapshot/fix pairing and WrongSource
    ///   runtime comparison are removed. Destination and completed staging remain private consuming
    ///   capabilities.  Actual writes and path replacement can invalidate an immutable snapshot.
    ///   Native handle identity must distinguish equal bytes at a replaced inode and retain
    ///   before/after-staging rejection with unchanged current bytes.
    /// State: An owned temporary directory and retained native snapshot handles qualify actual byte
    ///   overwrites and equal-byte inode replacement, then real staging before and after
    ///   controlled source changes; the refused stage must not remain.
    /// Concurrency: Competing writes and renames occur on the test thread within its owned
    ///   directory. Each fresh snapshot observes the newly selected native file, without global
    ///   state.
    #[test]
    fn source_snapshot_refuses_changed_bytes_and_replaced_identity() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("input.cha");
        fs::write(&path, "original").unwrap();
        let source = SourceSnapshot::read(&path).unwrap();
        fs::write(&path, "modified").unwrap();
        assert!(matches!(
            source.recheck(&path),
            Err(PublicationError::Changed)
        ));
        fs::rename(&path, directory.path().join("old.cha")).unwrap();
        fs::write(&path, "original").unwrap();
        assert!(matches!(
            source.recheck(&path),
            Err(PublicationError::Changed)
        ));
        assert_eq!(fs::read_to_string(&path).unwrap(), "original");
        let source = SourceSnapshot::read(&path).unwrap();
        fs::write(&path, "changed before staging").unwrap();
        assert!(matches!(
            StagedReplacement::stage(&source, "edit"),
            Err(PublicationError::Changed)
        ));
        let source = SourceSnapshot::read(&path).unwrap();
        let staged = StagedReplacement::stage(&source, "edit").unwrap();
        fs::write(&path, "changed after staging").unwrap();
        assert!(matches!(staged.publish(), Err(PublicationError::Changed)));
        assert_eq!(fs::read_to_string(&path).unwrap(), "changed after staging");
        assert_eq!(names(directory.path()), ["input.cha", "old.cha"]);
    }

    /// Guards: A destination created after staging retains the competing writer bytes
    /// Kind: contract
    /// Not a type: SourceSnapshot alone constructs PreparedNormalization through its actual
    ///   normalization operation. SourceFix privately retains the exact planning snapshot and
    ///   PostCheckedFix produced by fixed diagnosis and post-checking. Publication consumes those
    ///   associated owners. The former independently supplied snapshot/fix pairing and WrongSource
    ///   runtime comparison are removed. Destination and completed staging remain private consuming
    ///   capabilities.  Actual no-clobber persistence must refuse a file created after admission.
    ///   This low-level filesystem adapter accepts literal staged bytes and exercises no CHAT
    ///   parsing or model semantics.
    /// State: An owned directory actual staged file and destination created after admission qualify
    ///   native no-clobber persistence and exact winning bytes. Literal adapter bytes need no CHAT
    ///   parser.
    /// Concurrency: The test alone owns its staging and destination paths. It creates the competing
    ///   file synchronously after staging, with no shared directory or environment changes.
    #[test]
    fn creation_race_never_clobbers_the_winner() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("output.cha");
        let staged = Destination::admit(&path)
            .unwrap()
            .stage("complete staged replacement")
            .unwrap();
        fs::write(&path, b"other writer").unwrap();
        assert!(staged.publish().is_err());
        assert_eq!(fs::read(&path).unwrap(), b"other writer");
        assert_eq!(names(directory.path()), ["output.cha"]);
    }

    /// Guards: Replacing the destination inode preserves both competing and original files
    /// Kind: contract
    /// Not a type: SourceSnapshot alone constructs PreparedNormalization through its actual
    ///   normalization operation. SourceFix privately retains the exact planning snapshot and
    ///   PostCheckedFix produced by fixed diagnosis and post-checking. Publication consumes those
    ///   associated owners. The former independently supplied snapshot/fix pairing and WrongSource
    ///   runtime comparison are removed. Destination and completed staging remain private consuming
    ///   capabilities.  The OS can replace a destination after staging. Identity
    ///   re-observation must refuse publication, preserve the competing file and renamed
    ///   original, and leave no stage.
    /// State: An owned directory retains the admitted original its renamed path a newly created
    ///   competing inode and a staged replacement. Real file identity and both file reads qualify
    ///   refusal and preservation.
    /// Concurrency: The test performs its controlled rename and replacement within its own
    ///   directory. Every handle and cleanup guard is local.
    #[test]
    fn replacement_race_refuses_changed_identity() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("output.cha");
        fs::write(&path, b"old output").unwrap();
        let staged = Destination::admit(&path)
            .unwrap()
            .stage("complete staged replacement")
            .unwrap();
        fs::rename(&path, directory.path().join("kept-old.cha")).unwrap();
        fs::write(&path, b"other writer").unwrap();
        assert!(staged.publish().is_err());
        assert_eq!(fs::read(&path).unwrap(), b"other writer");
        assert_eq!(
            fs::read(directory.path().join("kept-old.cha")).unwrap(),
            b"old output"
        );
        assert_eq!(names(directory.path()), ["kept-old.cha", "output.cha"]);
    }
}
