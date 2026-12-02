//! Prepare the closed survey wire form before opening the destination stage.

use std::path::Path;

use talkbank_transform::file_replacement::{FileReplacement, Overwrite};

use super::Divergence;

pub(super) struct PreparedReport(Vec<u8>);

impl PreparedReport {
    pub(super) fn serialize(divergences: &[Divergence]) -> serde_json::Result<Self> {
        serde_json::to_vec_pretty(divergences).map(Self)
    }

    /// Replace whatever `path` holds with the complete report.
    pub(super) fn publish(self, path: &Path) -> std::io::Result<()> {
        FileReplacement::with_contents(Overwrite::new(path.to_owned()), &self.0)?.publish()?;
        Ok(())
    }
}
