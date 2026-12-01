//! Read-only publication planning followed by replacement and retirement.

use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::fs::{self, FileType};
use std::path::{Component, Path, PathBuf};

use anyhow::{Context, Result, bail};

use super::atomic::{FileTarget, Installation};
use super::{GeneratedDir, HUMAN_AUTHORED_MARKER, OWNERSHIP_MARKER, file_type};
use crate::artifacts::{Difference, GeneratedFiles, Ownership};

/// All expected files and retirements have been observed. Only changed files
/// retain a write operation. The plan borrows their original rendered bytes.
pub(crate) struct PublicationPlan<'a> {
    root: PathBuf,
    whole: Option<WholeDirectoryPlan>,
    writes: Vec<PendingWrite<'a>>,
}

/// Pruning requires both the exclusive directory claim and its observed inventory.
struct WholeDirectoryPlan {
    marker: GeneratedDir,
    obsolete: Vec<PathBuf>,
}

struct PendingWrite<'a> {
    relative: &'a Path,
    installation: Installation,
    content: &'a str,
}

impl<'a> PublicationPlan<'a> {
    pub(crate) fn prepare(
        root: &Path,
        ownership: Ownership,
        files: &'a GeneratedFiles,
    ) -> Result<Self> {
        let mut disk = DestinationTree::new(root);
        let whole = match ownership {
            Ownership::WholeDirectory => Some(WholeDirectoryPlan {
                marker: GeneratedDir::claim(root)?,
                obsolete: disk.whole_retirements(files)?,
            }),
            Ownership::NamedFiles => None,
        };

        let mut writes = Vec::new();
        for (relative, content) in files {
            if let Some(parent_file) = relative
                .ancestors()
                .skip(1)
                .find(|p| files.contains_key(*p))
            {
                bail!(
                    "generated file {} obstructs {}",
                    parent_file.display(),
                    relative.display()
                );
            }
            let installation = match disk.observe_file(relative)? {
                Observation::Missing => Installation::Create,
                Observation::Existing => {
                    let path = root.join(relative);
                    let existing =
                        fs::read(&path).with_context(|| format!("reading {}", path.display()))?;
                    if existing == content.as_bytes() {
                        continue;
                    }
                    Installation::Replace
                }
            };
            writes.push(PendingWrite {
                relative,
                installation,
                content,
            });
        }
        Ok(Self {
            root: root.to_owned(),
            whole,
            writes,
        })
    }

    pub(crate) fn differences(self) -> Vec<Difference> {
        let mut differences: Vec<_> = self
            .writes
            .into_iter()
            .map(|write| match write.installation {
                Installation::Create => Difference::Missing(write.relative.to_owned()),
                Installation::Replace => Difference::Differs(write.relative.to_owned()),
            })
            .collect();
        if let Some(whole) = self.whole {
            differences.extend(whole.marker.marker_difference());
            differences.extend(whole.obsolete.into_iter().map(Difference::Extra));
        }
        differences
    }

    pub(crate) fn publish(
        self,
        mut record_install: impl FnMut(PathBuf),
    ) -> Result<PublishedArtifact> {
        let obsolete = match self.whole {
            Some(whole) => {
                whole.marker.initialize()?;
                Some(whole.obsolete)
            }
            None => None,
        };
        let written = self.writes.len();
        let mut output_dirs = HashSet::new();
        for write in self.writes {
            let target = FileTarget::new(self.root.join(write.relative), write.installation);
            let parent = target.parent()?;
            if !output_dirs.contains(parent) {
                fs::create_dir_all(parent)
                    .with_context(|| format!("creating {}", parent.display()))?;
                output_dirs.insert(parent.to_path_buf());
            }
            let installed = target.stage(write.content.as_bytes())?.publish()?;
            record_install(installed);
        }
        Ok(PublishedArtifact {
            root: self.root,
            written,
            obsolete,
        })
    }
}

/// Only successful replacement of every changed file exposes retirement.
pub(crate) struct PublishedArtifact {
    root: PathBuf,
    written: usize,
    obsolete: Option<Vec<PathBuf>>,
}

impl PublishedArtifact {
    pub(crate) fn retire(self) -> Result<usize> {
        for relative in self.obsolete.into_iter().flatten() {
            let path = self.root.join(relative);
            fs::remove_file(&path)
                .with_context(|| format!("removing obsolete generated file {}", path.display()))?;
        }
        Ok(self.written)
    }
}

enum Observation {
    Existing,
    Missing,
}

enum DirectoryEntries {
    Missing,
    Present(HashMap<OsString, FileType>),
}

/// Holds the actual spellings of entries in each touched directory. Metadata
/// lookup alone can resolve an alternate spelling to another output on a
/// case-insensitive volume. An exact listing plus a lookup on misses detects it.
struct DestinationTree<'a> {
    root: &'a Path,
    observed: HashMap<PathBuf, DirectoryEntries>,
}

impl<'a> DestinationTree<'a> {
    fn new(root: &'a Path) -> Self {
        Self {
            root,
            observed: HashMap::new(),
        }
    }

    /// Inventory the exclusive tree once. Subsequent file admission uses the
    /// same native entries instead of rediscovering the parent directories.
    fn whole_retirements(&mut self, current: &GeneratedFiles) -> Result<Vec<PathBuf>> {
        let mut directories = vec![PathBuf::new()];
        let mut stale = Vec::new();
        while let Some(parent) = directories.pop() {
            self.observe_directory(&parent)?;
            let Some(DirectoryEntries::Present(entries)) = self.observed.get(&parent) else {
                continue;
            };
            for (name, kind) in entries {
                let relative = parent.join(name);
                if kind.is_dir() {
                    directories.push(relative);
                } else if !kind.is_file() {
                    bail!(
                        "refusing to prune non-regular generated entry: {}",
                        self.root.join(relative).display()
                    );
                } else if relative != Path::new(OWNERSHIP_MARKER)
                    && !current.contains_key(&relative)
                {
                    stale.push(relative);
                }
            }
        }
        stale.sort_unstable();
        Ok(stale)
    }

    fn observe_file(&mut self, relative: &Path) -> Result<Observation> {
        if relative.file_name().is_none()
            || relative.components().any(|component| {
                !matches!(component, Component::Normal(name)
                    if name != HUMAN_AUTHORED_MARKER && name != OWNERSHIP_MARKER)
            })
        {
            bail!("invalid generated artifact path: {}", relative.display());
        }
        match self.entry(relative)? {
            Some(kind) if kind.is_file() => Ok(Observation::Existing),
            Some(_) => bail!(
                "expected a regular generated file at {}",
                self.root.join(relative).display()
            ),
            None => Ok(Observation::Missing),
        }
    }

    fn entry(&mut self, relative: &Path) -> Result<Option<FileType>> {
        let parent = relative.parent().context("artifact path has no parent")?;
        let name = relative.file_name().context("artifact path has no name")?;
        self.observe_directory(parent)?;
        let Some(DirectoryEntries::Present(entries)) = self.observed.get(parent) else {
            return Ok(None);
        };
        if let Some(kind) = entries.get(name) {
            return Ok(Some(*kind));
        }
        let full = self.root.join(relative);
        if file_type(&full)?.is_some() {
            bail!(
                "generated path {} does not match its spelling on disk",
                full.display()
            );
        }
        Ok(None)
    }

    fn observe_directory(&mut self, relative: &Path) -> Result<()> {
        if self.observed.contains_key(relative) {
            return Ok(());
        }
        let full = self.root.join(relative);
        let kind = if relative.as_os_str().is_empty() {
            file_type(&full)?
        } else {
            self.entry(relative)?
        };
        let entries = match kind {
            Some(kind) if kind.is_dir() => {
                let mut entries = HashMap::new();
                for entry in
                    fs::read_dir(&full).with_context(|| format!("listing {}", full.display()))?
                {
                    let entry = entry.with_context(|| format!("listing {}", full.display()))?;
                    entries.insert(entry.file_name(), entry.file_type()?);
                }
                if entries.contains_key(std::ffi::OsStr::new(HUMAN_AUTHORED_MARKER)) {
                    bail!(
                        "generated artifact destination {} is human-authored",
                        full.display()
                    );
                }
                DirectoryEntries::Present(entries)
            }
            Some(_) => bail!(
                "expected a directory at {} for generated output",
                full.display()
            ),
            None => DirectoryEntries::Missing,
        };
        self.observed.insert(relative.to_path_buf(), entries);
        Ok(())
    }
}
