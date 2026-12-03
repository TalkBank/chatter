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
use talkbank_transform::file_replacement::{
    Admitted, ExistingFile, FileReplacement, NewFile, ReplacementError, Visibility,
};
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

impl From<ReplacementError> for PublicationError {
    fn from(error: ReplacementError) -> Self {
        match error {
            ReplacementError::Changed => Self::Changed,
            ReplacementError::Io(error) => Self::Io(error),
        }
    }
}

/// Completed staging; it cannot be constructed from incomplete output bytes.
/// `stage` is its only constructor, after the write.
struct StagedOutput(FileReplacement<Admitted>);

/// Proof that publication, rather than merely serialization, succeeded.
/// Its only constructor is in `StagedOutput::publish`, after successful persistence.
pub(super) struct PublishedOutput(PathBuf);

impl PublishedOutput {
    /// The resolved destination that was published.
    pub(super) fn path(&self) -> &Path {
        &self.0
    }
}

/// Admit `path` for publication: a vacant name, or an existing regular,
/// writable file named directly (not through a symlink: today's policy
/// refuses symlinked outputs), with the identity observed at admission.
fn admit(path: &Path) -> Result<Admitted> {
    let name = path.file_name().ok_or(PublicationError::OutputPath)?;
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let resolved = dunce::canonicalize(parent)?.join(name);
    match fs::symlink_metadata(&resolved) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Admitted::Vacant(
            NewFile::new(resolved, Visibility::Ordinary),
        )),
        Err(error) => Err(error.into()),
        Ok(attributes) => {
            if !attributes.is_file() {
                return Err(PublicationError::UnsupportedTarget);
            }
            if attributes.permissions().readonly() {
                return Err(PublicationError::ReadOnly);
            }
            let file = fs::File::open(&resolved)?;
            Ok(Admitted::Existing(ExistingFile::admit(resolved, file)?))
        }
    }
}

impl StagedOutput {
    fn stage(destination: Admitted, text: &str) -> Result<Self> {
        Ok(Self(FileReplacement::with_contents(
            destination,
            text.as_bytes(),
        )?))
    }

    fn path(&self) -> &Path {
        self.0.target().path()
    }

    fn publish(self) -> Result<PublishedOutput> {
        Ok(PublishedOutput(self.0.publish()?))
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
        let destination = admit(path)?;
        self.source.recheck(self.source.path())?;
        let staged = StagedOutput::stage(destination, self.rewrite.text())?;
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
        let destination = admit(source.path())?;
        source.recheck(destination.path())?;
        Ok(Self {
            source,
            output: StagedOutput::stage(destination, text)?,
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
    use talkbank_repo::directory::sorted_names;

    /// Guards: Source byte identity remains current before and after replacement staging
    /// Kind: contract
    /// Not a type: SourceSnapshot alone constructs PreparedNormalization through its actual
    ///   normalization operation. SourceFix privately retains the exact planning snapshot and
    ///   PostCheckedFix produced by fixed diagnosis and post-checking. Publication consumes those
    ///   associated owners. The former independently supplied snapshot/fix pairing and WrongSource
    ///   runtime comparison are removed. Admission and completed staging remain private consuming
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
        assert_eq!(
            sorted_names(directory.path()).unwrap(),
            ["input.cha", "old.cha"]
        );
    }
}
