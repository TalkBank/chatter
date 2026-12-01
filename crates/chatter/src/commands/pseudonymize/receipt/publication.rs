//! Receipt-private staging: no caller outside the receipt owner can publish.

use std::io::Write;
use std::path::{Path, PathBuf};

use talkbank_transform::pseudonymize::PseudonymizedDocument;
use tempfile::NamedTempFile;

/// Value-free filesystem failure: OS messages and paths can disclose names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub(super) enum PublicationError {
    #[error("invalid private output destination")]
    Destination,
    #[error("cannot stage private output")]
    Stage,
    #[error("cannot publish private output without overwriting a destination")]
    Publish,
}

/// Staged bytes are not published output. Dropping this state removes only its
/// own temporary file; neither the source nor any existing destination is owned.
pub(super) struct PendingOutput {
    staged: NamedTempFile,
    destination: PathBuf,
}

/// No-clobber installation owns its exact file while synchronization is pending.
pub(super) struct InstalledOutput {
    file: std::fs::File,
    destination: PathBuf,
}

/// Synchronized publication retains its installed file through receipt completion.
/// Dropping this state closes the handle without deleting the installed file.
pub(super) struct PublishedOutput(InstalledOutput);

impl PendingOutput {
    /// Resolved private destination, for binding receipt identity before writes.
    pub(super) fn destination(&self) -> &Path {
        &self.destination
    }
    /// Only an admitted pseudonymized document can enter the output path.
    /// Temporary files are created beside the destination for same-filesystem
    /// publication. `NamedTempFile` creates owner-only files on Unix; on other
    /// systems callers must protect the destination directory's inherited ACL.
    pub(super) fn stage(
        output: &PseudonymizedDocument<'_>,
        destination: &Path,
    ) -> Result<Self, PublicationError> {
        let name = destination
            .file_name()
            .ok_or(PublicationError::Destination)?;
        let parent = destination.parent().ok_or(PublicationError::Destination)?;
        let parent = if parent.as_os_str().is_empty() {
            Path::new(".")
        } else {
            parent
        };
        let parent = parent
            .canonicalize()
            .map_err(|_| PublicationError::Destination)?;
        let destination = parent.join(name);
        // This rejects existing files, directories and dangling symlinks. It is
        // an early refusal only: persist_noclobber below closes the race.
        match destination.symlink_metadata() {
            Ok(_) => return Err(PublicationError::Destination),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => return Err(PublicationError::Destination),
        }
        let mut staged = NamedTempFile::new_in(&parent).map_err(|_| PublicationError::Stage)?;
        staged
            .write_all(output.text().as_bytes())
            .map_err(|_| PublicationError::Stage)?;
        staged
            .as_file()
            .sync_all()
            .map_err(|_| PublicationError::Stage)?;
        Ok(Self {
            staged,
            destination,
        })
    }

    /// Publish exactly the staged bytes. A destination created since staging
    /// causes refusal; it is never replaced. Receipt orchestration must record
    /// preparation durably before calling this transition.
    pub(super) fn publish(self) -> Result<InstalledOutput, PublicationError> {
        let file = self
            .staged
            .persist_noclobber(&self.destination)
            .map_err(|_| PublicationError::Publish)?;
        Ok(InstalledOutput {
            file,
            destination: self.destination,
        })
    }
}

impl InstalledOutput {
    /// Consume installation evidence once synchronization completes. Failure
    /// leaves an installed file and an honestly prepared receipt.
    pub(super) fn sync(self) -> Result<PublishedOutput, PublicationError> {
        self.file
            .sync_all()
            .map_err(|_| PublicationError::Publish)?;
        Ok(PublishedOutput(self))
    }
}

impl PublishedOutput {
    /// Sensitive destination for the explicit private receipt, never logging.
    pub(super) fn destination(&self) -> &Path {
        &self.0.destination
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::pseudonymize::fixture::{EXPECTED, golden};

    // No new scratch directory: the test owns this one auto-cleaned path in the
    // existing system temporary directory, retaining its cleanup guard.
    fn vacant_destination() -> tempfile::TempPath {
        let path = NamedTempFile::new().unwrap().into_temp_path();
        std::fs::remove_file(&path).unwrap();
        path
    }

    // Test concurrency receipt-publication-isolation: onceLock serializes construction of the
    // shared immutable proof. Every actual destination and staging file is test-owned and unique.
    // The late collision is deliberately created on the test thread, without process-global
    // patches.

    // Test state receipt-publication-state: one process-wide immutable admitted golden proof is
    // shared. Each adapter contract owns its temporary path cleanup guards. Real files qualify
    // byte persistence deletion collision and permissions, and the Unix contract additionally owns
    // a dangling symlink and target path. These are focused native adapter claims with no decision
    // matrix requiring simulated filesystem failures.

    /// Guards: Staging cleanup and synchronized publication preserve exact private golden bytes
    /// Kind: contract
    /// Not a type: The immutable fixture graph retains its NameMap, admitted source/CST/model and
    ///   completed stable PseudonymizedDocument in distinct OnceLock owners with genuine static
    ///   borrows. No raw model or independently paired source constructs the output. PendingOutput
    ///   consumes into InstalledOutput and consuming synchronization alone constructs
    ///   PublishedOutput.  Real filesystem deletion on abandoned staging no-clobber installation
    ///   owner-only Unix permissions and persistence after handle drop require native observation
    ///   after the phase graph is enforced.
    /// State: [receipt-publication-state]
    /// Concurrency: [receipt-publication-isolation]
    #[test]
    fn admitted_golden_is_private_until_published_and_survives_handle_drop() {
        let output = golden();
        let path = vacant_destination();
        let abandoned = PendingOutput::stage(output, &path).unwrap();
        let staging_path = abandoned.staged.path().to_owned();
        assert!(staging_path.exists());
        drop(abandoned);
        assert!(!staging_path.exists());
        assert!(!path.exists());
        let pending = PendingOutput::stage(output, &path).unwrap();
        assert!(!path.exists());
        let published = pending.publish().unwrap().sync().unwrap();
        assert_eq!(
            std::fs::read_to_string(published.destination()).unwrap(),
            EXPECTED
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        drop(published);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), EXPECTED);
    }

    /// Guards: Destination races preserve the actual winning file bytes
    /// Kind: contract
    /// Not a type: The immutable fixture graph retains its NameMap, admitted source/CST/model and
    ///   completed stable PseudonymizedDocument in distinct OnceLock owners with genuine static
    ///   borrows. No raw model or independently paired source constructs the output. PendingOutput
    ///   consumes into InstalledOutput and consuming synchronization alone constructs
    ///   PublishedOutput.  The filesystem can change after admission. Creating the destination
    ///   between staging and persist must refuse without replacing its bytes, and fresh staging
    ///   must observe that existing destination.
    /// State: [receipt-publication-state]
    /// Concurrency: [receipt-publication-isolation]
    #[test]
    fn refuses_existing_destination_and_a_destination_created_after_staging() {
        let output = golden();
        let path = vacant_destination();
        let pending = PendingOutput::stage(output, &path).unwrap();
        std::fs::write(&path, "existing protected bytes").unwrap();
        assert!(matches!(pending.publish(), Err(PublicationError::Publish)));
        assert!(matches!(
            PendingOutput::stage(output, &path),
            Err(PublicationError::Destination)
        ));
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "existing protected bytes"
        );
    }

    #[cfg(unix)]
    /// Guards: Dangling output symlinks retain their exact target without publication
    /// Kind: contract
    /// Not a type: The immutable fixture graph retains its NameMap, admitted source/CST/model and
    ///   completed stable PseudonymizedDocument in distinct OnceLock owners with genuine static
    ///   borrows. No raw model or independently paired source constructs the output. PendingOutput
    ///   consumes into InstalledOutput and consuming synchronization alone constructs
    ///   PublishedOutput.  Actual Unix symlink metadata must refuse staging retain the link target
    ///   and leave that target absent. In-memory state cannot certify these native path semantics.
    /// State: [receipt-publication-state]
    /// Concurrency: [receipt-publication-isolation]
    #[test]
    fn dangling_symlink_is_never_followed_or_replaced() {
        let output = golden();
        let destination = vacant_destination();
        let target = vacant_destination();
        std::os::unix::fs::symlink(&target, &destination).unwrap();
        assert!(matches!(
            PendingOutput::stage(output, &destination),
            Err(PublicationError::Destination)
        ));
        assert_eq!(
            std::fs::read_link(&destination).unwrap(),
            target.as_ref() as &Path
        );
        assert!(!target.exists());
    }
}
