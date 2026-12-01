//! Deterministic build-time fingerprints.
//!
//! Two products share one digest routine:
//!
//! - [`SourceFingerprint::read_tree`] hashes one directory, for a crate that
//!   keys a cache on its own source.
//! - [`BinaryIdentity`] hashes every build input of one binary: the source of
//!   every workspace crate it links, the workspace manifest, the lockfile and
//!   the toolchain. A binary's build script stamps it into the executable.

use std::{fmt, fs, io, path::Path};

mod binary_identity;

pub use binary_identity::{BinaryIdentity, BinaryIdentityError, ManifestProblem};

/// A complete source-tree digest, available only after successful admission.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SourceFingerprint(u64);

impl SourceFingerprint {
    /// Hash sorted relative paths and exact file bytes, failing on unreadable
    /// entries or symlinks. The root must be a directory, including when empty.
    ///
    /// # Errors
    ///
    /// Returns an I/O error when `root` is not a directory, an entry cannot be
    /// read, or an entry is a symbolic link.
    pub fn read_tree(root: &Path) -> io::Result<Self> {
        let mut paths = Vec::new();
        collect(root, root, &mut paths)?;
        paths.sort();
        let mut digest = Digest::new();
        for relative in paths {
            let bytes = fs::read(root.join(&relative))?;
            digest.absorb(relative.as_bytes());
            digest.absorb(&bytes);
        }
        Ok(digest.finish())
    }
}

/// FNV-1a over length-prefixed components: the one digest routine both
/// fingerprints use.
///
/// Every component is preceded by its length as eight little-endian bytes, so
/// a path cannot merge with the file content after it and no delimiter needs
/// to be reserved: source bytes may contain any byte at all.
struct Digest(u64);

impl Digest {
    /// FNV-1a 64-bit offset basis.
    const fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }

    /// Fold one length-prefixed component into the digest.
    fn absorb(&mut self, component: &[u8]) {
        for byte in (component.len() as u64)
            .to_le_bytes()
            .iter()
            .chain(component)
        {
            // FNV-1a 64-bit prime.
            self.0 = (self.0 ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }

    /// The only way to obtain a fingerprint: after every component is folded.
    const fn finish(self) -> SourceFingerprint {
        SourceFingerprint(self.0)
    }
}

impl fmt::Display for SourceFingerprint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:016x}", self.0)
    }
}

/// Collect `root`'s regular files as `/`-separated paths relative to `root`.
fn collect(root: &Path, directory: &Path, paths: &mut Vec<String>) -> io::Result<()> {
    let mut files = Vec::new();
    collect_files(directory, &mut files)?;
    for path in files {
        paths.push(relative_text(root, &path)?);
    }
    Ok(())
}

/// The one tree walker: every regular file under `directory`, recursively.
///
/// Fails on a non-directory root, a symbolic link or any other non-regular
/// entry, so no digest is ever computed over a partial or redirected tree.
fn collect_files(directory: &Path, files: &mut Vec<std::path::PathBuf>) -> io::Result<()> {
    if !fs::symlink_metadata(directory)?.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "source root must be a directory",
        ));
    }
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let path = entry.path();
        if kind.is_dir() {
            collect_files(&path, files)?;
        } else if kind.is_file() {
            files.push(path);
        } else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!(
                    "source entry is not a regular file or directory: {}",
                    path.display()
                ),
            ));
        }
    }
    Ok(())
}

/// `path` relative to `root`, UTF-8, with `/` separators on every platform, so
/// a digest never depends on where or on which system the tree is checked out.
fn relative_text(root: &Path, path: &Path) -> io::Result<String> {
    let relative = path.strip_prefix(root).map_err(io::Error::other)?;
    let relative = relative
        .to_str()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "source path is not UTF-8"))?;
    Ok(relative.replace(std::path::MAIN_SEPARATOR, "/"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    // Test concurrency talkbank-build-lib-isolation: unique temporary roots isolate all writes
    // links and removals; no user checkout or process working directory is modified.

    // Test state talkbank-build-lib-state: each contract owns temporary source trees and real file
    // mutations. The Unix link contract also owns its external target directory for the exact
    // link-admission effect.

    /// Guards: Source fingerprints preserve relative identity and respond to actual content and
    ///   path changes.
    /// Kind: boundary
    /// Not a type: `SourceFingerprint` owns a finished deterministic digest after recursive
    ///   regular-file admission. Link and unsupported-entry refusal occurs before external bytes
    ///   may contribute. The two equivalent owned trees must agree, while edit addition removal
    ///   rename and missing-root transitions must produce their independently expected identity or
    ///   refusal.
    /// State: [talkbank-build-lib-state]
    /// Concurrency: [talkbank-build-lib-isolation]
    #[test]
    fn source_edits_additions_removals_and_relocation() -> std::io::Result<()> {
        let first = tempfile::tempdir()?;
        let second = tempfile::tempdir()?;
        for root in [first.path(), second.path()] {
            fs::create_dir(root.join("nested"))?;
            fs::write(root.join("nested/parser.rs"), "old predicate")?;
        }
        let before = SourceFingerprint::read_tree(first.path())?;
        assert_eq!(before, SourceFingerprint::read_tree(second.path())?);
        fs::write(first.path().join("nested/parser.rs"), "new predicate")?;
        assert_ne!(before, SourceFingerprint::read_tree(first.path())?);
        fs::write(first.path().join("nested/parser.rs"), "old predicate")?;
        fs::write(first.path().join("lexer.re"), "a lexer rule")?;
        assert_ne!(before, SourceFingerprint::read_tree(first.path())?);
        fs::remove_file(first.path().join("lexer.re"))?;
        assert_eq!(before, SourceFingerprint::read_tree(first.path())?);
        fs::rename(
            first.path().join("nested/parser.rs"),
            first.path().join("nested/other.rs"),
        )?;
        assert_ne!(before, SourceFingerprint::read_tree(first.path())?);
        assert!(SourceFingerprint::read_tree(&first.path().join("absent")).is_err());
        Ok(())
    }

    #[cfg(unix)]
    /// Guards: A source-tree symlink cannot admit bytes outside its owned root.
    /// Kind: boundary
    /// Not a type: `SourceFingerprint` owns a finished deterministic digest after recursive
    ///   regular-file admission. Link and unsupported-entry refusal occurs before external bytes
    ///   may contribute. The actual Unix sibling-directory link must refuse recursive
    ///   fingerprinting instead of following the external source file.
    /// State: [talkbank-build-lib-state]
    /// Concurrency: [talkbank-build-lib-isolation]
    #[test]
    fn source_links_cannot_reach_unowned_inputs() -> std::io::Result<()> {
        let root = tempfile::tempdir()?;
        let outside = tempfile::tempdir()?;
        fs::write(outside.path().join("parser.rs"), "outside source")?;
        std::os::unix::fs::symlink(outside.path(), root.path().join("sibling"))?;
        assert!(SourceFingerprint::read_tree(root.path()).is_err());
        Ok(())
    }
}
