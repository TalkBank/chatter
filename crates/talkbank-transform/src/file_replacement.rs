//! One portable replacement boundary for files written in full before they
//! become visible.
//!
//! A [`FileReplacement`] writes into a temporary file beside the destination,
//! named `<destination name><random>.chatter-tmp` so that the only possible
//! leftover (a process killed mid-write) is visible and says where it came
//! from. [`FileReplacement::publish`] synchronizes the bytes and renames the
//! file over the destination. The same code runs on every platform:
//!
//! - The stage is created through std's `OpenOptions`, so a new destination
//!   gets ordinary new-file permissions (the process umask on Unix), and an
//!   existing one keeps its permissions through `std::fs::set_permissions`.
//!   Nothing else of the old file is carried: no extended attributes, ACLs,
//!   owner, timestamps or file flags.
//! - The rename is `std::fs::rename`. On Windows it falls back to a
//!   POSIX-semantics rename when the destination is still open, which callers
//!   rely on because they hold the old file open as identity evidence.
//!   (`tempfile`'s own `persist` uses `MoveFileExW` alone, which refuses an
//!   open destination.)
//! - Whenever the stage is not published (dropped, or the rename is refused),
//!   the temporary file is removed: a refused replacement leaves nothing
//!   behind.
//!
//! Callers own content, alias and destination policy (symlinks, identity
//! re-checks). This boundary never deletes or copies the target as a fallback,
//! and it does not make several files change together.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use tempfile::NamedTempFile;

/// The suffix every staged replacement carries.
const STAGE_SUFFIX: &str = ".chatter-tmp";

/// A replacement being written beside its destination. Dropping it removes the
/// stage. It does not authorize overwriting any particular file; that decision
/// belongs to the caller's content and destination policy.
pub struct FileReplacement {
    stage: NamedTempFile,
    destination: PathBuf,
}

impl FileReplacement {
    /// Start a replacement of `destination`, which may or may not exist yet.
    /// When it exists, the stage takes its permissions now. No destination
    /// bytes are changed until [`Self::publish`].
    pub fn begin(destination: &Path) -> io::Result<Self> {
        let name = destination.file_name().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "a replaced file needs a file name",
            )
        })?;
        let directory = destination
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let stage = tempfile::Builder::new()
            .prefix(name)
            .suffix(STAGE_SUFFIX)
            .make_in(directory, |path| {
                fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(path)
            })?;
        match fs::metadata(destination) {
            // A directory's permissions are not a file's (on Windows they carry
            // the directory attribute); `publish` refuses that destination.
            Ok(existing) if existing.is_file() => {
                stage.as_file().set_permissions(existing.permissions())?;
            }
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        Ok(Self {
            stage,
            destination: destination.to_owned(),
        })
    }

    /// Start a replacement whose complete new content is `bytes`.
    pub fn with_contents(destination: &Path, bytes: &[u8]) -> io::Result<Self> {
        let mut replacement = Self::begin(destination)?;
        replacement.write_all(bytes)?;
        Ok(replacement)
    }

    /// The staged file, for writes through a cloned handle.
    pub fn file(&self) -> &File {
        self.stage.as_file()
    }

    /// Synchronize the staged bytes and rename them over the destination.
    /// Failure leaves the destination in place and removes the stage.
    pub fn publish(self) -> io::Result<()> {
        let (staged, destination) = self.close()?;
        fs::rename(&staged, &destination)?;
        // The stage's name no longer exists; disarm its removal.
        staged.keep().map(drop).map_err(|error| error.error)
    }

    /// Synchronize the staged bytes and give them the destination name only if
    /// nothing has that name yet, so a file that appeared since admission is
    /// never clobbered. Failure removes the stage.
    pub fn publish_new(self) -> io::Result<()> {
        let (staged, destination) = self.close()?;
        staged
            .persist_noclobber(&destination)
            .map_err(|error| error.error)
    }

    /// Flush, synchronize and close the stage; its guard still owns the name
    /// and removes it if the caller's rename does not happen.
    fn close(mut self) -> io::Result<(tempfile::TempPath, PathBuf)> {
        self.stage.flush()?;
        self.stage.as_file().sync_all()?;
        Ok((self.stage.into_temp_path(), self.destination))
    }
}

impl Write for FileReplacement {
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
    use std::collections::BTreeSet;
    use std::ffi::OsString;
    use std::io::Read;

    /// Every name in `directory`, so a test sees that no stage remains without
    /// knowing the random part of its name.
    fn names(directory: &Path) -> io::Result<BTreeSet<OsString>> {
        fs::read_dir(directory)?
            .map(|entry| entry.map(|entry| entry.file_name()))
            .collect()
    }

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
    fn replacement_retains_open_reader_and_hard_link_bytes() -> io::Result<()> {
        let directory = tempfile::tempdir()?;
        // A non-ASCII name, including a character outside the Basic Multilingual Plane.
        let destination = directory.path().join("rapport-\u{e9}-\u{1f4dd}.txt");
        let sibling = directory.path().join("sibling.txt");
        fs::write(&destination, b"old bytes")?;
        fs::hard_link(&destination, &sibling)?;
        let before = names(directory.path())?;
        let mut reader = File::open(&destination)?;
        let identity = same_file::Handle::from_file(reader.try_clone()?)?;
        let replacement = FileReplacement::with_contents(&destination, b"new bytes")?;
        assert_eq!(fs::read(&destination)?, b"old bytes");
        replacement.publish()?;
        assert_eq!(names(directory.path())?, before);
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
        let before = names(directory.path())?;
        let replacement = FileReplacement::with_contents(&destination, b"new bytes")?;
        let staged: Vec<OsString> = names(directory.path())?
            .difference(&before)
            .cloned()
            .collect();
        let [stage] = staged.as_slice() else {
            panic!("expected exactly one stage, found {staged:?}");
        };
        let stage = stage.to_str().unwrap();
        assert!(stage.starts_with("report.toml") && stage.ends_with(STAGE_SUFFIX));
        drop(replacement);
        assert_eq!(names(directory.path())?, before);
        assert_eq!(fs::read(&destination)?, b"old bytes");

        fs::remove_file(&destination)?;
        fs::create_dir(&destination)?;
        fs::write(destination.join("retained"), b"old bytes")?;
        let before = names(directory.path())?;
        let refused = FileReplacement::with_contents(&destination, b"new bytes")?.publish();
        assert!(refused.is_err());
        assert_eq!(names(directory.path())?, before);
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
    fn new_file_publication_never_clobbers_a_later_writer() -> io::Result<()> {
        let directory = tempfile::tempdir()?;
        let destination = directory.path().join("output.cha");
        let replacement = FileReplacement::with_contents(&destination, b"staged bytes")?;
        fs::write(&destination, b"other writer")?;
        assert!(replacement.publish_new().is_err());
        assert_eq!(
            names(directory.path())?,
            BTreeSet::from(["output.cha".into()])
        );
        assert_eq!(fs::read(&destination)?, b"other writer");
        Ok(())
    }
}
