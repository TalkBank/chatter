//! Exclusive ownership and ordered publication of response-cache snapshots.
//!
//! The process lock lives beside the destination, not on the inode replaced by
//! rename. Keep that lockfile in place: deleting it would let another opener
//! lock a different inode and defeat exclusivity.

use std::collections::BTreeMap;
use std::fs::{File, OpenOptions, TryLockError};
use std::path::Path;
use std::sync::MutexGuard;

use talkbank_transform::file_replacement::{FileReplacement, Overwrite};

use super::{CacheError, CachePath, ResponseCache};

/// Canonical cache location with exclusive process ownership until drop.
#[derive(Debug)]
pub(super) struct ExclusiveCache {
    path: CachePath,
    _lease: File,
}

impl ExclusiveCache {
    pub(super) fn acquire(requested: CachePath) -> Result<Self, CacheError> {
        let path = match requested.0.canonicalize() {
            Ok(path) => path,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                // A dangling symlink is not a new cache; preserve it and fail.
                if std::fs::symlink_metadata(&requested.0).is_ok() {
                    return Err(CacheError::Io {
                        path: requested.0,
                        source: error,
                    });
                }
                let name = requested.0.file_name().ok_or_else(|| CacheError::Io {
                    path: requested.0.clone(),
                    source: std::io::Error::new(
                        std::io::ErrorKind::InvalidInput,
                        "cache path needs a filename",
                    ),
                })?;
                let parent =
                    parent_of(&requested.0)
                        .canonicalize()
                        .map_err(|source| CacheError::Io {
                            path: requested.0.clone(),
                            source,
                        })?;
                parent.join(name)
            }
            Err(source) => {
                return Err(CacheError::Io {
                    path: requested.0,
                    source,
                });
            }
        };
        let mut lock_path = path.as_os_str().to_os_string();
        lock_path.push(".lock");
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(lock_path)
            .map_err(|source| CacheError::Io {
                path: path.clone(),
                source,
            })?;
        match file.try_lock() {
            Ok(()) => Ok(Self {
                path: CachePath(path),
                _lease: file,
            }),
            Err(TryLockError::WouldBlock) => Err(CacheError::InUse { path }),
            Err(TryLockError::Error(source)) => Err(CacheError::Io { path, source }),
        }
    }

    pub(super) fn path(&self) -> &Path {
        &self.path.0
    }

    fn io_error(&self, source: std::io::Error) -> CacheError {
        CacheError::Io {
            path: self.path.0.clone(),
            source,
        }
    }
}

fn parent_of(path: &Path) -> &Path {
    path.parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
}

/// A complete replacement map while holding the current map's write lock.
/// No mutation of published memory has occurred yet.
pub(super) struct PreparedSnapshot<'cache> {
    owner: &'cache ExclusiveCache,
    current: MutexGuard<'cache, BTreeMap<String, String>>,
    next: BTreeMap<String, String>,
}

impl<'cache> PreparedSnapshot<'cache> {
    pub(super) fn new(cache: &'cache ResponseCache, key: &str, body: String) -> Self {
        let current = match cache.entries.lock() {
            Ok(map) => map,
            Err(poisoned) => poisoned.into_inner(),
        };
        let mut next = current.clone();
        next.insert(key.to_owned(), body);
        Self {
            owner: &cache.owner,
            current,
            next,
        }
    }

    /// Write the complete snapshot beside the cache file before permitting rename.
    pub(super) fn stage(self) -> Result<StagedSnapshot<'cache>, CacheError> {
        let bytes = serde_json::to_vec(&self.next).map_err(|error| CacheError::Corrupt {
            path: self.owner.path.0.clone(),
            reason: error.to_string(),
        })?;
        let target = Overwrite::new(self.owner.path().to_owned());
        let replacement = FileReplacement::with_contents(target, &bytes)
            .map_err(|error| self.owner.io_error(error))?;
        Ok(StagedSnapshot {
            prepared: self,
            replacement,
        })
    }
}

/// A fully written stage beside the cache file, still holding the memory lock.
pub(super) struct StagedSnapshot<'cache> {
    prepared: PreparedSnapshot<'cache>,
    replacement: FileReplacement<Overwrite>,
}

impl StagedSnapshot<'_> {
    /// Publish to disk first (synchronized file, then rename), then update
    /// memory to the same visible snapshot. A refused rename removes the
    /// stage and leaves disk and memory as they were.
    pub(super) fn publish(self) -> Result<(), CacheError> {
        let Self {
            mut prepared,
            replacement,
        } = self;
        replacement
            .publish()
            .map_err(|error| prepared.owner.io_error(error))?;
        *prepared.current = prepared.next;
        Ok(())
    }
}
