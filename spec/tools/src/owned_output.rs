//! Preparing a generated-output directory, safely, for every generator.
//!
//! # Why this exists
//!
//! Generators clear stale output so that deleting a spec deletes its generated
//! artifacts. The hazard is that "clear stale output" and "delete files I did
//! not write" are the same operation unless something distinguishes them, and
//! generated files are usually indistinguishable by content from
//! hand-maintained ones sitting beside them.
//!
//! The tree-sitter corpus generator wiped the SHARED `grammar/test/corpus/`
//! root, where
//! `word_markers/marker_density.txt` (1,468 lines mined from wild corpus data)
//! lived alongside generated tests. It destroyed that file twice in three days;
//! both times the loss was caught only because a human read the diff.
//!
//! Before this module the four generators each had their own answer to that
//! problem, and no two agreed. The answer is now a single typed field:
//! [`crate::artifacts::Ownership`], which every artifact declares and the
//! writer honours, so "may I clear this directory" is asked once rather than
//! per generator.
//!
//! # The rule
//!
//! A generator OWNS its output directory outright and may remove stale files.
//! Ownership is claimed by a marker file; [`GeneratedDir`] refuses an existing
//! directory without that marker or with a human-authored claim. Pointing a
//! generator at a shared or hand-maintained tree then
//! fails loudly instead of deleting someone's work.
//!
//! The marker states the rule in situ, so a reader who finds the directory does
//! not have to find this module.
//!
//! # Authored source ownership
//!
//! The example areas (`spec/rules/`, `spec/notation/`, `spec/gallery/`) are
//! the source of truth for what CHAT is. Three tools have written into them, deciding what to write by running the
//! parser and recording what it did, which makes the specification derived from
//! the implementation and every gate green by construction. That is the reverse
//! arrow the spec-system redesign exists to remove, and R5 removes it
//! mechanically rather than by asking people not to do it.
//!
//! Two markers, opposite meanings, one question each:
//!
//! | marker | meaning | who is protected |
//! |---|---|---|
//! | [`OWNERSHIP_MARKER`] | a generator owns this outright | the human, from a mis-aimed generator |
//! | [`HUMAN_AUTHORED_MARKER`] | a human owns this outright | the source of truth, from any generator |
//!
//! Marker admission reads filesystem entries without following links. The\n//! generated claim refuses a competing authored entry before reading marker bytes.

use std::fs::{self, FileType};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

use crate::artifacts::Difference;

mod atomic;
mod publication;
pub(crate) use publication::PublicationPlan;

/// Marker naming a directory as some generator's exclusive territory.
pub const OWNERSHIP_MARKER: &str = ".generated-output-dir";

/// Contents of the marker file.
const MARKER_BODY: &str = "\
This directory is GENERATED. Obsolete files are removed during regeneration.
Do not put anything here by hand: it will be silently lost.

Hand-maintained files belong in a sibling directory that no generator writes to.
";

/// Permission to prune an exclusively generated directory.
///
/// Constructed only after rejecting human ownership and checking the generated
/// marker. The old untyped wholesale-clear operation is deliberately absent.
#[derive(Debug)]
pub struct GeneratedDir {
    dir: PathBuf,
    marker: MarkerState,
}

#[derive(Debug)]
enum MarkerState {
    NewDirectory,
    Refresh,
    Current,
}

impl GeneratedDir {
    /// Admit an absent destination or verify an existing generated directory.
    /// The observation makes no filesystem changes.
    ///
    /// # Errors
    /// Refuses human-owned, ambiguously owned and existing unmarked directories.
    pub fn claim(dir: &Path) -> Result<Self> {
        let Some(directory) = file_type(dir)? else {
            return Ok(Self {
                dir: dir.to_path_buf(),
                marker: MarkerState::NewDirectory,
            });
        };
        if directory.is_symlink() {
            bail!(
                "refusing linked generated ownership path: {}",
                dir.display()
            );
        }
        if !directory.is_dir() {
            bail!("expected a generated output directory at {}", dir.display());
        }

        let authored = file_type(&dir.join(HUMAN_AUTHORED_MARKER))?;
        let marker = dir.join(OWNERSHIP_MARKER);
        let generated = file_type(&marker)?;
        if authored.is_some() {
            if generated.is_some() {
                bail!(
                    "{} carries both `{}` and `{}`, so it claims two owners. \
                     Remove whichever is wrong; refusing rather than choosing one.",
                    dir.display(),
                    HUMAN_AUTHORED_MARKER,
                    OWNERSHIP_MARKER,
                );
            }
            bail!(
                "refusing to write into {}: it carries `{}`, so its files are the \
                 source of truth and are written by people.\n\
                 \n\
                 A tool that decides what a spec says by running the implementation \
                 makes the spec derived from the implementation, and every gate then \
                 passes by construction. Write proposals to `spec/proposals/` for a \
                 person to complete and move.",
                dir.display(),
                HUMAN_AUTHORED_MARKER,
            );
        }

        let Some(generated) = generated else {
            bail!(
                "refusing to prune {}: no `{}` marker, so this directory may hold work that is not generated output",
                dir.display(),
                OWNERSHIP_MARKER,
            );
        };
        if generated.is_symlink() {
            bail!(
                "refusing linked generated ownership path: {}",
                marker.display()
            );
        }
        if !generated.is_file() {
            bail!(
                "generated ownership marker is not a file: {}",
                marker.display()
            );
        }
        let observed = std::fs::read(&marker)
            .with_context(|| format!("reading generated ownership marker {}", marker.display()))?;
        let marker = if observed == MARKER_BODY.as_bytes() {
            MarkerState::Current
        } else {
            MarkerState::Refresh
        };
        Ok(Self {
            dir: dir.to_path_buf(),
            marker,
        })
    }

    fn marker_difference(&self) -> Option<Difference> {
        match self.marker {
            MarkerState::NewDirectory => Some(Difference::Missing(OWNERSHIP_MARKER.into())),
            MarkerState::Refresh => Some(Difference::Differs(OWNERSHIP_MARKER.into())),
            MarkerState::Current => None,
        }
    }

    fn initialize(self) -> Result<()> {
        use atomic::Installation;

        let installation = match self.marker {
            MarkerState::NewDirectory => {
                std::fs::create_dir_all(&self.dir).with_context(|| {
                    format!("creating generated output directory {}", self.dir.display())
                })?;
                Installation::Create
            }
            MarkerState::Refresh => Installation::Replace,
            MarkerState::Current => return Ok(()),
        };
        let target = atomic::FileTarget::new(self.dir.join(OWNERSHIP_MARKER), installation);
        target.stage(MARKER_BODY.as_bytes())?.publish().map(drop)
    }
}

/// Marker naming a directory as human-authored source that no generator writes.
pub const HUMAN_AUTHORED_MARKER: &str = ".human-authored";

/// Contents of the human-authored marker.
#[cfg(test)]
const HUMAN_AUTHORED_BODY: &str = "\
The files in this directory are the SOURCE OF TRUTH and are written by people.

No generator may write here. A tool that decides what a specification says by
running the implementation makes the specification derived from the
implementation, so every gate passes by construction and none of them can tell a
finished rule from a gap. Three tools did exactly that; the marker is what stops
the fourth.

A bootstrap tool that proposes specs writes to `spec/proposals/`, which a person
reads, completes and moves. It can never write the source of truth.
";

fn file_type(path: &Path) -> Result<Option<FileType>> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => Ok(Some(metadata.file_type())),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error).with_context(|| format!("observing {}", path.display())),
    }
}

/// Claim a human-authored directory, so the claim is committed rather than
/// assumed.
///
/// Used by the test that asserts the real spec directories carry it. Kept beside
/// the marker it writes so the body has one owner.
///
/// # Errors
///
/// Propagates the write failure.
#[cfg(test)]
pub(crate) fn mark_human_authored(dir: &Path) -> Result<()> {
    std::fs::write(dir.join(HUMAN_AUTHORED_MARKER), HUMAN_AUTHORED_BODY)
        .with_context(|| format!("writing the human-authored marker in {}", dir.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The directories that ARE the source of truth, relative to the repo.
    ///
    /// A committed marker can be deleted as easily as it was added, so the gate
    /// is this list, not the files. Adding a source-of-truth directory without
    /// adding it here is the drift this catches.
    const HUMAN_AUTHORED_DIRS: &[&str] = &["spec/rules", "spec/notation", "spec/gallery"];

    /// Guards: Every checked-in spec source tree actively refuses a generated write claim.
    /// Kind: contract
    /// Not a type: The generated directory type carries admitted ownership. The actual
    ///   filesystem locations must still carry the authored marker that makes it refuse.
    /// State: Reads the checkout's committed ownership marker paths.
    /// Concurrency: The checkout markers are read-only during this test.
    #[test]
    fn the_source_of_truth_directories_are_claimed() -> Result<()> {
        let repo = talkbank_repo::root()?;
        for relative in HUMAN_AUTHORED_DIRS {
            let Err(error) = GeneratedDir::claim(&repo.as_path().join(relative)) else {
                bail!("generated ownership admitted the authored directory {relative}");
            };
            assert!(error.to_string().contains(HUMAN_AUTHORED_MARKER), "{error}");
        }
        Ok(())
    }

    /// Guards: Authored ownership refuses a write and a second marker reports both claims.
    /// Kind: contract
    /// Not a type: A refused claim cannot issue GeneratedDir. The two actual marker combinations
    ///   must still produce the corresponding repair guidance.
    /// State: Writes both marker files in a single isolated directory.
    /// Concurrency: The uniquely owned directory advances through the two states sequentially.
    #[test]
    fn refuses_authored_and_conflicting_ownership() -> Result<()> {
        let root = tempfile::tempdir()?;
        let dir = root.path();
        mark_human_authored(dir)?;
        let Err(error) = GeneratedDir::claim(dir) else {
            bail!("generated ownership admitted an authored directory");
        };
        assert!(error.to_string().contains(HUMAN_AUTHORED_MARKER), "{error}");

        std::fs::write(dir.join(OWNERSHIP_MARKER), "")?;
        let Err(error) = GeneratedDir::claim(dir) else {
            bail!("generated ownership admitted conflicting markers");
        };
        assert!(error.to_string().contains("two owners"), "{error}");
        Ok(())
    }

    /// Guards: symlinked ownership marker refuses without clobbering target bytes
    /// Kind: contract
    /// Not a type: GeneratedDir is issued only after observing ownership. The native marker
    ///   entry must be classified as a link even though its target contains valid file bytes.
    /// State: A temporary tree links a claimed marker to a separate real file.
    /// Concurrency: The directory and the link target belong to this invocation alone.
    #[test]
    #[cfg(unix)]
    fn claim_refuses_linked_marker_without_overwriting_its_target() -> Result<()> {
        let root = tempfile::tempdir()?;
        let dir = root.path().join("generated");
        std::fs::create_dir(&dir)?;
        let outside = root.path().join("outside.txt");
        std::fs::write(&outside, "not generated")?;
        std::os::unix::fs::symlink(&outside, dir.join(OWNERSHIP_MARKER))?;
        let claim = GeneratedDir::claim(&dir);
        assert_eq!(std::fs::read_to_string(outside)?, "not generated");
        assert!(claim.is_err());
        Ok(())
    }

    /// Guards: A dangling authored marker still blocks generated ownership.
    /// Kind: contract
    /// Not a type: An admitted directory rules out a competing author claim.
    ///   The real filesystem can contain a marker entry with no link target.
    /// State: An isolated directory has a regular generated marker and an authored symlink.
    /// Concurrency: The test owns the directory, link and generated bytes.
    #[test]
    #[cfg(unix)]
    fn dangling_authored_marker_blocks_generated_ownership() -> Result<()> {
        let root = tempfile::tempdir()?;
        let dir = root.path();
        let generated = dir.join(OWNERSHIP_MARKER);
        std::fs::write(&generated, MARKER_BODY)?;
        let authored = dir.join(HUMAN_AUTHORED_MARKER);
        std::os::unix::fs::symlink(dir.join("missing-target"), &authored)?;

        let Err(error) = GeneratedDir::claim(dir) else {
            bail!("a dangling authored marker was treated as absent");
        };
        assert!(error.to_string().contains("two owners"), "{error}");
        assert!(
            std::fs::symlink_metadata(&authored)?
                .file_type()
                .is_symlink()
        );
        assert_eq!(std::fs::read_to_string(&generated)?, MARKER_BODY);
        Ok(())
    }

    /// Guards: unmarked existing data refuses generated ownership and survives
    /// Kind: contract
    /// Not a type: The ownership observation must distinguish an existing unmarked directory
    ///   from an absent destination, which can be claimed during publication.
    /// State: A temporary directory contains a real authored file and no marker.
    /// Concurrency: The unmarked directory belongs to this invocation alone.
    #[test]
    fn refuses_a_directory_it_does_not_own() -> Result<()> {
        let root = tempfile::tempdir()?;
        let dir = root.path().join("shared");
        std::fs::create_dir_all(&dir)?;
        let precious = dir.join("marker_density.txt");
        std::fs::write(&precious, "authored notes")?;

        let Err(error) = GeneratedDir::claim(&dir) else {
            bail!("generated ownership admitted an existing unmarked directory");
        };
        assert_eq!(std::fs::read_to_string(&precious)?, "authored notes");
        assert!(
            error.to_string().contains(OWNERSHIP_MARKER),
            "the error must name the marker so the reader can act on it"
        );
        Ok(())
    }
}
