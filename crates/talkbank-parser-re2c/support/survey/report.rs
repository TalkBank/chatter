//! Prepare the closed survey wire form before opening the destination stage.

use std::io::Write;
use std::path::Path;

use super::Divergence;

pub(super) struct PreparedReport(Vec<u8>);

impl PreparedReport {
    pub(super) fn serialize(divergences: &[Divergence]) -> serde_json::Result<Self> {
        serde_json::to_vec_pretty(divergences).map(Self)
    }

    pub(super) fn publish(self, path: &Path) -> std::io::Result<()> {
        let parent = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let mut stage = tempfile::NamedTempFile::new_in(parent)?;
        stage.write_all(&self.0)?;
        stage.flush()?;
        stage.persist(path).map_err(|failure| failure.error)?;
        Ok(())
    }
}
