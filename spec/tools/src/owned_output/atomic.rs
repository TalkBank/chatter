//! Publish a complete file from a temporary sibling on the same filesystem.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use tempfile::{Builder, NamedTempFile};

pub(super) enum Installation {
    Create,
    Replace,
}

/// The destination and its admitted creation or replacement policy travel together.
pub(super) struct FileTarget {
    path: PathBuf,
    installation: Installation,
}

impl FileTarget {
    pub(super) fn new(path: PathBuf, installation: Installation) -> Self {
        Self { path, installation }
    }

    pub(super) fn parent(&self) -> Result<&Path> {
        self.path
            .parent()
            .with_context(|| format!("no parent directory for {}", self.path.display()))
    }

    pub(super) fn stage(self, contents: &[u8]) -> Result<StagedWrite> {
        self.stage_file(contents)
            .with_context(|| format!("staging generated file {}", self.path.display()))
            .map(|file| StagedWrite { file, target: self })
    }

    fn stage_file(&self, contents: &[u8]) -> Result<NamedTempFile<fs::File>> {
        // Created through std's own `OpenOptions`, so a new file gets ordinary
        // new-file permissions on every platform (the umask on Unix); a
        // replacement copies the target's permissions below.
        let mut file = Builder::new()
            .prefix(".artifact-")
            .make_in(self.parent()?, |path| {
                fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(path)
            })?;
        file.write_all(contents)?;

        if matches!(self.installation, Installation::Replace) {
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
        file.as_file().sync_all()?;
        Ok(file)
    }
}

/// A fully written and synchronized sibling. The temporary file remains owned
/// until publication succeeds, including when the installation syscall fails.
pub(super) struct StagedWrite {
    file: NamedTempFile<fs::File>,
    target: FileTarget,
}

impl StagedWrite {
    pub(super) fn publish(self) -> Result<PathBuf> {
        let path = &self.target.path;
        match self.target.installation {
            Installation::Create => self.file.persist_noclobber(path),
            Installation::Replace => self.file.persist(path),
        }
        .map_err(|error| error.error)
        .with_context(|| format!("installing generated file {}", path.display()))?;
        Ok(self.target.path)
    }
}
