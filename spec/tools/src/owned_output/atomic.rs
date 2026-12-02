//! Publish a complete file from a temporary sibling on the same filesystem.
//!
//! The stage is named `<target name><random>.chatter-tmp`, so the only
//! possible leftover (a process killed mid-write) is visible and says where it
//! came from. A new file is linked without clobbering one that appeared
//! meanwhile; a replacement is renamed with `std::fs::rename`, which on Windows
//! also replaces a destination that is still open (`tempfile`'s own `persist`
//! refuses that). A stage that is not published is removed.
//!
//! This is the generators' copy of the main workspace's
//! `talkbank_transform::file_replacement`, kept to the same behaviour. The
//! generators cannot depend on that crate: they emit model sources, so they
//! must build without the model. A small shared leaf crate is the intended
//! single home for both.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use tempfile::{Builder, NamedTempFile};

/// The suffix every staged file carries, as in the main workspace.
const STAGE_SUFFIX: &str = ".chatter-tmp";

/// Whether the target name is expected to be vacant or to hold a regular file.
pub enum Installation {
    /// The name must still be vacant at publication.
    Create,
    /// The name holds a writable regular file, re-observed when staging.
    Replace,
}

/// The destination and its admitted creation or replacement policy travel together.
pub struct FileTarget {
    path: PathBuf,
    installation: Installation,
}

impl FileTarget {
    /// A target at `path`, installed as `installation`.
    #[must_use]
    pub const fn new(path: PathBuf, installation: Installation) -> Self {
        Self { path, installation }
    }

    /// The directory the file is published into.
    ///
    /// # Errors
    ///
    /// When the path has no parent.
    pub fn parent(&self) -> Result<&Path> {
        self.path
            .parent()
            .with_context(|| format!("no parent directory for {}", self.path.display()))
    }

    /// Write `contents` completely beside the target.
    ///
    /// # Errors
    ///
    /// When the stage cannot be created, written or synchronized, or a
    /// replacement target is no longer a writable regular file.
    pub fn stage(self, contents: &[u8]) -> Result<StagedWrite> {
        self.stage_file(contents)
            .with_context(|| format!("staging generated file {}", self.path.display()))
            .map(|file| StagedWrite { file, target: self })
    }

    fn stage_file(&self, contents: &[u8]) -> Result<NamedTempFile<fs::File>> {
        let name = self
            .path
            .file_name()
            .with_context(|| format!("no file name in {}", self.path.display()))?;
        // Created through std's own `OpenOptions`, so a new file gets ordinary
        // new-file permissions on every platform (the umask on Unix); a
        // replacement copies the target's permissions below.
        let mut file =
            Builder::new()
                .prefix(name)
                .suffix(STAGE_SUFFIX)
                .make_in(self.parent()?, |path| {
                    fs::OpenOptions::new()
                        .write(true)
                        .create_new(true)
                        .open(path)
                })?;
        file.write_all(contents)?;

        match self.installation {
            Installation::Create => {}
            Installation::Replace => {
                // Observation in the plan does not freeze the filesystem. Refuse
                // a missing or non-regular target and copy the current permissions.
                let metadata = fs::symlink_metadata(&self.path)?;
                if !metadata.is_file() {
                    bail!("expected an existing regular file for replacement");
                }
                let permissions = metadata.permissions();
                if permissions.readonly() {
                    bail!("replacement target is read-only");
                }
                file.as_file().set_permissions(permissions)?;
            }
        }
        file.as_file().sync_all()?;
        Ok(file)
    }
}

/// A fully written and synchronized sibling. The temporary file remains owned
/// until publication succeeds, including when the installation syscall fails.
pub struct StagedWrite {
    file: NamedTempFile<fs::File>,
    target: FileTarget,
}

impl StagedWrite {
    /// Give the staged bytes the target name.
    ///
    /// # Errors
    ///
    /// When a created name is occupied, or the link or rename fails; the
    /// stage is removed.
    pub fn publish(self) -> Result<PathBuf> {
        let Self { file, target } = self;
        let mut staged = file.into_temp_path();
        match target.installation {
            Installation::Create => staged
                .persist_noclobber(&target.path)
                .map_err(|error| error.error),
            Installation::Replace => fs::rename(&staged, &target.path).map(|()| {
                // The stage's name no longer exists, so its removal is
                // disarmed without touching the filesystem. `TempPath::keep`
                // would reset the attributes of that vanished path on
                // Windows and fail with NotFound.
                staged.disable_cleanup(true);
            }),
        }
        .with_context(|| format!("installing generated file {}", target.path.display()))?;
        Ok(target.path)
    }
}
