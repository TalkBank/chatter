//! Complete a write in an exclusively owned sibling before replacing a file.

use std::io::{self, Write};
use std::path::{Path, PathBuf};

use tempfile::NamedTempFile;

/// Only a fully written and flushed sibling can be published. Dropping this
/// state removes its owned temporary file without touching the destination.
/// Publication is one rename, not a multi-file transaction or durability proof.
pub(crate) struct PreparedFile {
    temporary: NamedTempFile,
    destination: PathBuf,
}

impl PreparedFile {
    pub(crate) fn prepare(destination: &Path, content: &[u8]) -> io::Result<Self> {
        let parent = destination
            .parent()
            .filter(|path| !path.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let mut temporary = tempfile::Builder::new()
            .prefix(".chatter-")
            .tempfile_in(parent)?;
        temporary.write_all(content)?;
        temporary.flush()?;
        Ok(Self {
            temporary,
            destination: destination.to_path_buf(),
        })
    }

    pub(crate) fn publish(self) -> io::Result<()> {
        crate::file_replacement::FileReplacement::prepare(self.temporary, &self.destination)?
            .publish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    // Test concurrency talkbank-transform-atomic-file-isolation: each destination and obstruction
    // is exclusively owned and mutated synchronously without process-global state.

    // Test state talkbank-transform-atomic-file-state: each contract owns a unique temporary
    // directory and real destination/stage files because destructor and filesystem refusal effects
    // are the claim.

    /// Guards: Abandoning prepared bytes leaves the real destination unchanged.
    /// Kind: contract
    /// Not a type: PreparedFile privately owns fully written/flushed temporary bytes and consumes
    ///   its state before FileReplacement publication. Dropping the state discards only its owned
    ///   sibling. The actual temporary sibling must hold replacement bytes then disappear on drop
    ///   while the destination retains original record bytes.
    /// State: [talkbank-transform-atomic-file-state]
    /// Concurrency: [talkbank-transform-atomic-file-isolation]
    #[test]
    fn abandoning_prepared_bytes_preserves_destination_and_cleans_owned_sibling() -> io::Result<()>
    {
        let directory = tempfile::tempdir()?;
        let destination = directory.path().join("record.toml");
        fs::write(&destination, b"original record")?;
        let prepared = PreparedFile::prepare(&destination, b"replacement record")?;
        let temporary = prepared.temporary.path().to_owned();
        assert_eq!(fs::read(&temporary)?, b"replacement record");
        drop(prepared);
        assert!(!temporary.try_exists()?);
        assert_eq!(fs::read(destination)?, b"original record");
        Ok(())
    }

    /// Guards: A publication refusal preserves unrelated data and removes its owned sibling.
    /// Kind: contract
    /// Not a type: PreparedFile privately owns fully written/flushed temporary bytes and consumes
    ///   its state before FileReplacement publication. Dropping the state discards only its owned
    ///   sibling. The actual destination-directory obstruction must retain its child evidence and
    ///   remove the prepared temporary file on refusal.
    /// State: [talkbank-transform-atomic-file-state]
    /// Concurrency: [talkbank-transform-atomic-file-isolation]
    #[test]
    fn refused_publication_keeps_destination_and_cleans_owned_sibling() -> io::Result<()> {
        let directory = tempfile::tempdir()?;
        let destination = directory.path().join("record.toml");
        fs::create_dir(&destination)?;
        let retained = destination.join("retained.txt");
        fs::write(&retained, b"original evidence")?;
        let prepared = PreparedFile::prepare(&destination, b"replacement record")?;
        let temporary = prepared.temporary.path().to_owned();
        assert!(prepared.publish().is_err());
        assert!(!temporary.try_exists()?);
        assert_eq!(fs::read(retained)?, b"original evidence");
        Ok(())
    }
}
