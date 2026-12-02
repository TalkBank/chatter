//! One portable replacement boundary for files written in full before they
//! become visible.
//!
//! A [`FileReplacement`] writes into a temporary file beside its target, named
//! `<target name><random>.chatter-tmp` so that the only possible leftover (a
//! process killed mid-write) is visible and says where it came from. Publishing
//! synchronizes the bytes and gives them the target name.
//!
//! # The target decides how it is published
//!
//! What may stand at the target name is decided before anything is staged, by
//! the target's type, so no caller chooses between "create" and "replace" at
//! publication and the boundary never looks at the name a second time to choose
//! permissions:
//!
//! ```mermaid
//! flowchart LR
//!     new["NewFile + Visibility"] --> stageN["FileReplacement&lt;NewFile&gt;"]
//!     stageN -->|"link, never clobber"| pubN["Published (path, open file)"]
//!     vacant["Admitted::Vacant (NewFile)"] --> stageA["FileReplacement&lt;Admitted&gt;"]
//!     existing["Admitted::Existing (ExistingFile::admit)"] --> stageA
//!     stageA -->|"vacant: link, never clobber"| pubA["published path"]
//!     stageA -->|"existing: same file still named? then rename"| pubA
//!     overwrite["Overwrite"] --> stageO["FileReplacement&lt;Overwrite&gt;"]
//!     stageO -->|"rename"| pubO["published path"]
//! ```
//!
//! - [`NewFile`]: the name must still be vacant at publication. The stage is
//!   linked to it without clobbering, so a file that appeared since admission
//!   is never replaced. Its [`Visibility`] chooses the new file's permissions.
//! - [`Admitted`]: what a caller found at the name, for writers that accept
//!   either. [`Admitted::Vacant`] publishes as a [`NewFile`].
//!   [`Admitted::Existing`] holds an [`ExistingFile`]: a regular file the
//!   caller admitted, named directly (not through a symlink), with the
//!   identity it had then. The stage takes that file's permissions through
//!   the admitted handle. Publication refuses with
//!   [`ReplacementError::Changed`] unless the name still directly holds the
//!   same file, and then renames over it: hard links to the old file keep the
//!   old bytes, and open readers keep reading them.
//! - [`Overwrite`]: no admission. For writers whose own records are the file's
//!   only content (caches, decision records, survey outputs): whatever the name
//!   holds at publication is replaced, and a vacant name is created. When
//!   staging begins, the stage takes the permissions of the regular file the
//!   name resolves to, if any.
//!
//! # Platform behaviour
//!
//! The same code runs on every platform:
//!
//! - An ordinary stage is created through std's `OpenOptions`, so a new file
//!   gets ordinary new-file permissions (the process umask on Unix). An
//!   owner-private stage is created by `tempfile` itself (mode 0600 on Unix).
//!   Nothing else of a replaced file is carried: no extended attributes, ACLs,
//!   owner, timestamps or file flags.
//! - A replacement is renamed with `std::fs::rename`. On Windows it falls back
//!   to a POSIX-semantics rename when the destination is still open, which
//!   callers rely on because they hold the old file open as identity evidence.
//!   (`tempfile`'s own `persist` uses `MoveFileExW` alone, which refuses an
//!   open destination.) A new file is linked with `tempfile`'s
//!   `persist_noclobber`.
//! - Whenever the stage is not published (dropped, or publication refused),
//!   the temporary file is removed: a refused replacement leaves nothing
//!   behind.
//!
//! # Why `tempfile` and not `atomic-write-file`
//!
//! The `atomic-write-file` crate does this whole job portably, and was
//! considered first. It stages under a hidden name (a leading dot), and a
//! process killed mid-write leaves that hidden file behind. A hidden leftover
//! once badly confused a user, so a visible, recognisable temporary name is a
//! requirement here; `tempfile`'s `Builder` gives exact control of the name,
//! and this module adds only the rename and identity steps around it.
//!
//! Callers own content, alias and destination policy (symlinks, read-only
//! files). This boundary never deletes or copies the target as a fallback, and
//! it does not make several files change together.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use tempfile::{NamedTempFile, TempPath};

/// The suffix every staged replacement carries.
const STAGE_SUFFIX: &str = ".chatter-tmp";

/// Who may open a file this boundary creates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Visibility {
    /// Ordinary new-file permissions: std's `OpenOptions` defaults (the
    /// process umask on Unix).
    Ordinary,
    /// Owner-only where the platform has such a mode (`tempfile`'s own
    /// creation: mode 0600 on Unix). Elsewhere the directory's inherited
    /// access control decides, so a caller writing private data must protect
    /// that directory.
    OwnerPrivate,
}

/// A name that must still be vacant when its replacement is published.
///
/// Building one asserts nothing about the name now; publication itself
/// refuses an occupied name, so a file that appears meanwhile is never
/// clobbered.
#[derive(Debug)]
pub struct NewFile {
    path: PathBuf,
    visibility: Visibility,
}

impl NewFile {
    /// A new file at `path`, created with `visibility`.
    #[must_use]
    pub const fn new(path: PathBuf, visibility: Visibility) -> Self {
        Self { path, visibility }
    }

    /// The name the file will be published under.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// A regular file the caller admitted, named directly (not through a symlink),
/// with the identity it had at admission. Only [`Self::admit`] builds one.
#[derive(Debug)]
pub struct ExistingFile {
    path: PathBuf,
    identity: same_file::Handle,
}

impl ExistingFile {
    /// Admit `file`, which the caller opened from `path` after applying its
    /// own policy. Opening follows symlinks, so `path` is observed again
    /// after the open: it must still name `file` directly, as a regular file.
    ///
    /// # Errors
    ///
    /// [`ReplacementError::Changed`] when `path` no longer directly names
    /// `file`; [`ReplacementError::Io`] when either cannot be observed.
    pub fn admit(path: PathBuf, file: File) -> Result<Self, ReplacementError> {
        let existing = Self {
            path,
            identity: same_file::Handle::from_file(file)?,
        };
        existing.unchanged()?;
        Ok(existing)
    }

    /// The admitted name.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The admitted file's identity, held open until publication.
    #[must_use]
    pub const fn identity(&self) -> &same_file::Handle {
        &self.identity
    }

    /// The name still directly holds the admitted regular file.
    fn unchanged(&self) -> Result<(), ReplacementError> {
        if !fs::symlink_metadata(&self.path)?.is_file()
            || same_file::Handle::from_path(&self.path)? != self.identity
        {
            return Err(ReplacementError::Changed);
        }
        Ok(())
    }
}

/// What a caller found at the target name, for writers that accept either a
/// vacant name or an existing regular file. The variant, chosen at admission,
/// decides how the replacement is published.
#[derive(Debug)]
pub enum Admitted {
    /// Nothing was there: publish without clobbering a file that appears
    /// meanwhile.
    Vacant(NewFile),
    /// A regular file was there: replace it only while it is still the one
    /// admitted.
    Existing(ExistingFile),
}

impl Admitted {
    /// The name the replacement is published under.
    #[must_use]
    pub fn path(&self) -> &Path {
        match self {
            Self::Vacant(new) => new.path(),
            Self::Existing(existing) => existing.path(),
        }
    }
}

/// A name whose present content, if any, is replaced without admission or
/// identity check. A symlink at the name is itself replaced, not its target.
#[derive(Debug)]
pub struct Overwrite(PathBuf);

impl Overwrite {
    /// Overwrite whatever `path` holds at publication.
    #[must_use]
    pub const fn new(path: PathBuf) -> Self {
        Self(path)
    }
}

/// A refused publication.
#[derive(Debug, thiserror::Error)]
pub enum ReplacementError {
    /// The name no longer directly holds the admitted file.
    #[error("the target name no longer holds the admitted file")]
    Changed,
    /// The filesystem refused an observation, the write or the rename.
    #[error(transparent)]
    Io(#[from] io::Error),
}

mod sealed {
    /// How a stage's permissions are chosen. Public only inside this private
    /// module, so no caller can name it.
    pub enum StagePermissions {
        /// Created for a new file.
        New(super::Visibility),
        /// Taken from the file being replaced.
        Copied(std::fs::Permissions),
    }

    /// The closed set of targets: [`super::NewFile`], [`super::Admitted`]
    /// and [`super::Overwrite`].
    pub trait Sealed {
        /// The name the stage is published under.
        fn path(&self) -> &std::path::Path;
        /// How the stage's permissions are chosen.
        fn stage_permissions(&self) -> std::io::Result<StagePermissions>;
    }
}

use sealed::StagePermissions;

/// A publication target. Sealed: the three targets above are the only ones.
pub trait Target: sealed::Sealed {}

impl sealed::Sealed for NewFile {
    fn path(&self) -> &Path {
        &self.path
    }

    fn stage_permissions(&self) -> io::Result<StagePermissions> {
        Ok(StagePermissions::New(self.visibility))
    }
}

impl Target for NewFile {}

impl sealed::Sealed for Admitted {
    fn path(&self) -> &Path {
        Self::path(self)
    }

    fn stage_permissions(&self) -> io::Result<StagePermissions> {
        match self {
            Self::Vacant(new) => new.stage_permissions(),
            // Through the admitted handle: no second look at the name.
            Self::Existing(existing) => Ok(StagePermissions::Copied(
                existing.identity.as_file().metadata()?.permissions(),
            )),
        }
    }
}

impl Target for Admitted {}

impl sealed::Sealed for Overwrite {
    fn path(&self) -> &Path {
        &self.0
    }

    // The writer admitted nothing, so this is the only observation.
    fn stage_permissions(&self) -> io::Result<StagePermissions> {
        match fs::metadata(&self.0) {
            // A directory's permissions are not a file's (on Windows they carry
            // the directory attribute); publication refuses that target.
            Ok(existing) if existing.is_file() => {
                Ok(StagePermissions::Copied(existing.permissions()))
            }
            Ok(_) => Ok(StagePermissions::New(Visibility::Ordinary)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                Ok(StagePermissions::New(Visibility::Ordinary))
            }
            Err(error) => Err(error),
        }
    }
}

impl Target for Overwrite {}

/// A replacement being written beside its target. Dropping it removes the
/// stage. The target type decides how it is published.
pub struct FileReplacement<T: Target> {
    stage: NamedTempFile,
    target: T,
}

/// A new file just linked into place, with the handle that wrote it, still
/// open.
#[derive(Debug)]
pub struct Published {
    path: PathBuf,
    file: File,
}

impl Published {
    /// The published name.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The published name and the still-open file.
    #[must_use]
    pub fn into_parts(self) -> (PathBuf, File) {
        (self.path, self.file)
    }
}

impl<T: Target> FileReplacement<T> {
    /// Start a replacement of `target`. No target bytes are changed until
    /// publication.
    ///
    /// # Errors
    ///
    /// When the target has no file name, or the stage cannot be created.
    pub fn begin(target: T) -> io::Result<Self> {
        let stage = {
            let path = target.path();
            let name = path.file_name().ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "a replaced file needs a file name",
                )
            })?;
            let directory = path
                .parent()
                .filter(|parent| !parent.as_os_str().is_empty())
                .unwrap_or_else(|| Path::new("."));
            let mut builder = tempfile::Builder::new();
            builder.prefix(name).suffix(STAGE_SUFFIX);
            let ordinary = |builder: &tempfile::Builder<'_, '_>| {
                builder.make_in(directory, |path| {
                    fs::OpenOptions::new()
                        .write(true)
                        .create_new(true)
                        .open(path)
                })
            };
            match target.stage_permissions()? {
                StagePermissions::New(Visibility::Ordinary) => ordinary(&builder)?,
                StagePermissions::New(Visibility::OwnerPrivate) => {
                    builder.tempfile_in(directory)?
                }
                StagePermissions::Copied(permissions) => {
                    let stage = ordinary(&builder)?;
                    stage.as_file().set_permissions(permissions)?;
                    stage
                }
            }
        };
        Ok(Self { stage, target })
    }

    /// Start a replacement whose complete new content is `bytes`.
    ///
    /// # Errors
    ///
    /// As [`Self::begin`], or when the bytes cannot be written.
    pub fn with_contents(target: T, bytes: &[u8]) -> io::Result<Self> {
        let mut replacement = Self::begin(target)?;
        replacement.write_all(bytes)?;
        Ok(replacement)
    }

    /// The staged file, for writes through a cloned handle.
    #[must_use]
    pub fn file(&self) -> &File {
        self.stage.as_file()
    }

    /// Flush and synchronize the stage; its guard still owns the name and
    /// removes it if publication does not happen.
    fn close(mut self) -> io::Result<(Synced, T)> {
        self.stage.flush()?;
        self.stage.as_file().sync_all()?;
        let (file, staged) = self.stage.into_parts();
        Ok((Synced { file, staged }, self.target))
    }

    /// The target this replacement will be published to.
    #[must_use]
    pub const fn target(&self) -> &T {
        &self.target
    }
}

impl FileReplacement<NewFile> {
    /// Synchronize the staged bytes and give them the target name only if
    /// nothing has that name yet. Failure removes the stage.
    ///
    /// # Errors
    ///
    /// When the name is occupied, or the stage cannot be synchronized or
    /// linked.
    pub fn publish(self) -> io::Result<Published> {
        let (synced, target) = self.close()?;
        synced.link_new(target.path)
    }
}

impl FileReplacement<Admitted> {
    /// Synchronize the staged bytes and publish them as admitted: a vacant
    /// name only if it is still vacant, an existing file only while its name
    /// still directly holds that file. Failure leaves the target as it is and
    /// removes the stage.
    ///
    /// # Errors
    ///
    /// [`ReplacementError::Changed`] when the name no longer holds the
    /// admitted file; [`ReplacementError::Io`] when the name is occupied or
    /// synchronization, the observation, the link or the rename fails.
    pub fn publish(self) -> Result<PathBuf, ReplacementError> {
        let (synced, target) = self.close()?;
        match target {
            Admitted::Vacant(new) => Ok(synced.link_new(new.path)?.path),
            Admitted::Existing(existing) => {
                existing.unchanged()?;
                Ok(synced.rename_over(existing.path)?)
            }
        }
    }
}

impl FileReplacement<Overwrite> {
    /// Synchronize the staged bytes and rename them over the target name,
    /// whatever it holds now. Failure leaves the target in place and removes
    /// the stage.
    ///
    /// # Errors
    ///
    /// When synchronization or the rename fails.
    pub fn publish(self) -> io::Result<PathBuf> {
        let (synced, Overwrite(path)) = self.close()?;
        synced.rename_over(path)
    }
}

/// A flushed and synchronized stage: its handle, and the guard that still
/// removes its name unless it is published.
struct Synced {
    file: File,
    staged: TempPath,
}

impl Synced {
    /// Link the stage to a vacant name, keeping its handle open.
    fn link_new(self, path: PathBuf) -> io::Result<Published> {
        let Self { file, staged } = self;
        staged
            .persist_noclobber(&path)
            .map_err(|error| error.error)?;
        Ok(Published { path, file })
    }

    /// Close the stage's handle and rename the stage over `path`.
    fn rename_over(self, path: PathBuf) -> io::Result<PathBuf> {
        let Self { file, mut staged } = self;
        drop(file);
        fs::rename(&staged, &path)?;
        // The stage's name no longer exists, so its removal is disarmed
        // without touching the filesystem. `TempPath::keep` would be wrong
        // here: on Windows it resets the attributes of the stage's path,
        // which after the rename names nothing, so every replacement failed
        // with NotFound there (on Unix `keep` touches nothing).
        staged.disable_cleanup(true);
        Ok(path)
    }
}

impl<T: Target> Write for FileReplacement<T> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.stage.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.stage.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;
    use talkbank_repo::directory::sorted_names;

    // Test concurrency talkbank-transform-file-replacement-isolation: no global paths or
    // configuration are changed. Each deterministic obstruction occurs within the test-owned
    // directory.

    // Test state talkbank-transform-file-replacement-state: each contract owns a unique TempDir
    // and real destination files. Identity controls retain a reader and a hard link.

    /// Guards: Publication replaces the chosen name while retaining old readers and hard-link
    ///   contents, and leaves no stage behind.
    /// Kind: contract
    /// Not a type: FileReplacement owns one staged sibling and consumes it on publication. The
    ///   real filesystem decides directory-entry replacement while a reader holds the old file
    ///   (on Windows this depends on std's POSIX-semantics rename fallback) and whether a
    ///   hard-linked sibling keeps the old inode.
    /// State: [talkbank-transform-file-replacement-state]
    /// Concurrency: [talkbank-transform-file-replacement-isolation]
    #[test]
    fn replacement_retains_open_reader_and_hard_link_bytes() -> Result<(), ReplacementError> {
        let directory = tempfile::tempdir()?;
        // A non-ASCII name, including a character outside the Basic Multilingual Plane.
        let destination = directory.path().join("rapport-\u{e9}-\u{1f4dd}.txt");
        let sibling = directory.path().join("sibling.txt");
        fs::write(&destination, b"old bytes")?;
        fs::hard_link(&destination, &sibling)?;
        let before = sorted_names(directory.path())?;
        let mut reader = File::open(&destination)?;
        let identity = same_file::Handle::from_file(reader.try_clone()?)?;
        let admitted = ExistingFile::admit(destination.clone(), File::open(&destination)?)?;
        let replacement =
            FileReplacement::with_contents(Admitted::Existing(admitted), b"new bytes")?;
        assert_eq!(fs::read(&destination)?, b"old bytes");
        replacement.publish()?;
        assert_eq!(sorted_names(directory.path())?, before);
        assert_eq!(fs::read(&destination)?, b"new bytes");
        assert_eq!(fs::read(&sibling)?, b"old bytes");
        let mut old = String::new();
        reader.read_to_string(&mut old)?;
        assert_eq!(old, "old bytes");
        assert_ne!(identity, same_file::Handle::from_path(&destination)?);
        assert_eq!(identity, same_file::Handle::from_path(&sibling)?);
        Ok(())
    }

    /// Guards: An abandoned or refused replacement leaves nothing behind but the untouched
    ///   target, and a staged replacement is visibly named after its destination.
    /// Kind: contract
    /// Not a type: Dropping the owned stage and the consuming refusal both release the
    ///   temporary name, but only the real filesystem shows that the name is gone, and only it
    ///   decides that a rename onto a non-empty directory fails.
    /// State: [talkbank-transform-file-replacement-state]
    /// Concurrency: [talkbank-transform-file-replacement-isolation]
    #[test]
    fn abandoned_and_refused_replacements_leave_nothing_behind() -> io::Result<()> {
        let directory = tempfile::tempdir()?;
        let destination = directory.path().join("report.toml");
        fs::write(&destination, b"old bytes")?;
        let before = sorted_names(directory.path())?;
        let replacement =
            FileReplacement::with_contents(Overwrite::new(destination.clone()), b"new bytes")?;
        let staged: Vec<String> = sorted_names(directory.path())?
            .into_iter()
            .filter(|name| !before.contains(name))
            .collect();
        let [stage] = staged.as_slice() else {
            panic!("expected exactly one stage, found {staged:?}");
        };
        assert!(stage.starts_with("report.toml") && stage.ends_with(STAGE_SUFFIX));
        drop(replacement);
        assert_eq!(sorted_names(directory.path())?, before);
        assert_eq!(fs::read(&destination)?, b"old bytes");

        fs::remove_file(&destination)?;
        fs::create_dir(&destination)?;
        fs::write(destination.join("retained"), b"old bytes")?;
        let before = sorted_names(directory.path())?;
        let refused =
            FileReplacement::with_contents(Overwrite::new(destination.clone()), b"new bytes")?
                .publish();
        assert!(refused.is_err());
        assert_eq!(sorted_names(directory.path())?, before);
        assert_eq!(fs::read(destination.join("retained"))?, b"old bytes");
        Ok(())
    }

    /// Guards: A new-file publication never clobbers a file that appeared after staging, and
    ///   leaves no stage behind.
    /// Kind: contract
    /// Not a type: The competing file is created by another writer at run time; only the real
    ///   filesystem's exclusive link or rename decides the race.
    /// State: [talkbank-transform-file-replacement-state]
    /// Concurrency: [talkbank-transform-file-replacement-isolation]
    #[test]
    fn new_file_publication_never_clobbers_a_later_writer() -> Result<(), ReplacementError> {
        let directory = tempfile::tempdir()?;
        let destination = directory.path().join("output.cha");
        let target = Admitted::Vacant(NewFile::new(destination.clone(), Visibility::Ordinary));
        let replacement = FileReplacement::with_contents(target, b"staged bytes")?;
        fs::write(&destination, b"other writer")?;
        assert!(replacement.publish().is_err());
        assert_eq!(sorted_names(directory.path())?, ["output.cha"]);
        assert_eq!(fs::read(&destination)?, b"other writer");
        Ok(())
    }

    /// Guards: A replacement of an admitted file is refused, and leaves no stage, once the
    ///   name holds a different file or a symlink to the admitted one.
    /// Kind: contract
    /// Not a type: ExistingFile carries the identity observed at admission, but another writer
    ///   can rename, recreate or relink the name at run time; only re-observing the real name
    ///   at publication sees it.
    /// State: [talkbank-transform-file-replacement-state]
    /// Concurrency: [talkbank-transform-file-replacement-isolation]
    #[test]
    fn admitted_replacement_refuses_a_changed_name() -> Result<(), ReplacementError> {
        let directory = tempfile::tempdir()?;
        let destination = directory.path().join("output.cha");
        let kept = directory.path().join("kept.cha");
        fs::write(&destination, b"old output")?;
        let admitted = ExistingFile::admit(destination.clone(), File::open(&destination)?)?;
        let replacement =
            FileReplacement::with_contents(Admitted::Existing(admitted), b"staged bytes")?;
        fs::rename(&destination, &kept)?;
        fs::write(&destination, b"other writer")?;
        assert!(matches!(
            replacement.publish(),
            Err(ReplacementError::Changed)
        ));
        assert_eq!(fs::read(&destination)?, b"other writer");
        assert_eq!(sorted_names(directory.path())?, ["kept.cha", "output.cha"]);

        let admitted = ExistingFile::admit(kept.clone(), File::open(&kept)?)?;
        let replacement =
            FileReplacement::with_contents(Admitted::Existing(admitted), b"staged bytes")?;
        fs::rename(&kept, directory.path().join("moved.cha"))?;
        talkbank_repo::links::to_file(directory.path().join("moved.cha"), &kept)?;
        assert!(matches!(
            replacement.publish(),
            Err(ReplacementError::Changed)
        ));
        assert!(fs::symlink_metadata(&kept)?.is_symlink());
        assert_eq!(fs::read(&kept)?, b"old output");
        assert_eq!(
            sorted_names(directory.path())?,
            ["kept.cha", "moved.cha", "output.cha"]
        );
        Ok(())
    }
}
